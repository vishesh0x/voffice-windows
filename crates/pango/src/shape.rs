//! Letters to glyphs: a paragraph is cut into pieces of one font, one script and one direction, and each piece is shaped.

use crate::attrs::{BaselineShift, FontScale, Look};
use crate::fonts::{is_emoji, set_of, Face, FontSet};
use crate::pts;
use harfrust::{Buffer, Direction, Feature, Script, ShapeOptions, ShapePlan, ShaperFont, Tag};
use icu_properties::props::{GeneralCategory, Script as IcuScript};
use icu_properties::{CodePointMapData, PropertyNamesShort};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

/// A glyph with its place from the left edge of its cluster, in points; y goes up.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Mark {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub advance: f64,
}

/// The least part of a text that has glyphs of its own.
#[derive(Debug, Clone)]
pub(crate) struct Cluster {
    pub from: usize,
    pub to: usize,
    pub marks: Range<usize>,
    pub width: f64,
    /// White space: it takes no room at the end of a line.
    pub space: bool,
    /// A line can start here without shaping the letters again.
    pub safe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Text,
    Tab,
    /// An object with its own height over and depth under the line.
    Object,
}

/// How a piece is shaped, so that a part of it can be shaped again.
#[derive(Debug, Clone)]
pub(crate) struct How {
    pub face: Rc<Face>,
    pub size: f64,
    pub script: [u8; 4],
    pub upper: bool,
    pub features: Vec<Feature>,
    pub letters: f64,
}

/// Letters of one font, script and direction.
#[derive(Debug, Clone)]
pub(crate) struct Piece {
    pub from: usize,
    pub to: usize,
    pub level: u8,
    pub kind: Kind,
    pub how: How,
    /// How far the letters are over the line.
    pub rise: f64,
    /// Over and under the baseline, with the rise in it.
    pub ascent: f64,
    pub descent: f64,
    /// The height with the gap of the font to the next line.
    pub height: f64,
    pub clusters: Vec<Cluster>,
    pub marks: Rc<Vec<Mark>>,
}

impl Piece {
    pub fn rtl(&self) -> bool {
        self.level % 2 == 1
    }

    /// The part of it between two bytes that are edges of clusters.
    pub fn part(&self, text: &str, from: usize, to: usize) -> Piece {
        if from <= self.from && to >= self.to {
            return self.clone();
        }
        let (from, to) = (from.max(self.from), to.min(self.to));
        let edge = |at: usize| at == self.from || at == self.to || self.clusters.iter().find(|c| c.from == at).is_some_and(|c| c.safe);
        if self.kind == Kind::Text && !(edge(from) && edge(to)) {
            let (clusters, marks) = shape(text, from..to, &self.how, self.rtl());
            return Piece { from, to, clusters, marks, how: self.how.clone(), ..*self };
        }
        let clusters = self.clusters.iter().filter(|c| c.from >= from && c.to <= to).cloned().collect();
        Piece { from, to, clusters, marks: self.marks.clone(), how: self.how.clone(), ..*self }
    }
}

fn script_of(c: char) -> IcuScript {
    CodePointMapData::<IcuScript>::new().get(c)
}

fn is_mark(c: char) -> bool {
    matches!(CodePointMapData::<GeneralCategory>::new().get(c), GeneralCategory::NonspacingMark | GeneralCategory::EnclosingMark | GeneralCategory::SpacingMark)
}

/// Signs that change their neighbours and have no picture.
fn joins(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}')
}

fn unseen(c: char) -> bool {
    c.is_control() || matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{AD}' | '\u{61C}')
}

pub(crate) fn is_space(c: char) -> bool {
    // A space that must not break is a letter here.
    c.is_whitespace() && !matches!(c, '\u{A0}' | '\u{202F}' | '\u{2007}')
}

/// The script of each character of a text that has one; signs that all scripts share have the one of their neighbour.
fn scripts(text: &str) -> Vec<[u8; 4]> {
    let names = PropertyNamesShort::<IcuScript>::new();
    let tag = |s: IcuScript| names.get(s).and_then(|n| <[u8; 4]>::try_from(n.as_bytes()).ok()).unwrap_or(*b"Zyyy");
    let mut out: Vec<Option<[u8; 4]>> = Vec::with_capacity(text.len());
    let mut last = None;
    for c in text.chars() {
        // Most text is plain.
        let s = if c.is_ascii() {
            c.is_ascii_alphabetic().then_some(*b"Latn")
        } else {
            match script_of(c) {
                IcuScript::Common | IcuScript::Inherited | IcuScript::Unknown => None,
                s => Some(tag(s)),
            }
        };
        if let Some(s) = s {
            if last.is_none() {
                out.iter_mut().for_each(|q| *q = Some(s));
            }
            last = Some(s);
        }
        out.push(s.or(last));
    }
    out.into_iter().map(|s| s.unwrap_or(*b"Zyyy")).collect()
}

/// The size and the rise that raised or lowered letters have: a share of the size of the text.
fn scaled(look: &Look, face: &Face) -> (f64, f64) {
    use skrifa::raw::TableProvider;
    let os2 = || skrifa::FontRef::from_index((*face.font.data).as_ref(), face.font.index).ok()?.os2().ok();
    let up = face.upem;
    let size = match look.scale {
        None => 1.0,
        Some(s) => {
            let own = os2().map(|t| f64::from(if s == FontScale::Superscript { t.y_superscript_y_size() } else { t.y_subscript_y_size() }) / up);
            own.filter(|v| *v > 0.05).unwrap_or(1.0 / 1.2)
        }
    };
    let rise = match look.shift {
        None => 0.0,
        Some(BaselineShift::Superscript) => os2().map(|t| f64::from(t.y_superscript_y_offset()) / up).filter(|v| *v > 0.0).unwrap_or(0.33),
        Some(BaselineShift::Subscript) => -os2().map(|t| f64::from(t.y_subscript_y_offset()) / up).filter(|v| *v > 0.0).unwrap_or(0.14),
    };
    (size, rise)
}

fn has_small_caps(f: &Face) -> bool {
    *f.small_caps.get_or_init(|| {
        use skrifa::raw::TableProvider;
        let Ok(font) = skrifa::FontRef::from_index((*f.font.data).as_ref(), f.font.index) else { return false };
        font.gsub().ok().and_then(|t| t.feature_list().ok()).is_some_and(|l| l.feature_records().iter().any(|r| r.feature_tag() == Tag::new(b"smcp")))
    })
}

fn features(look: &Look, smcp: bool) -> Vec<Feature> {
    let mut out = Vec::new();
    for f in look.features.as_deref().unwrap_or("").split(',').map(str::trim).filter(|f| !f.is_empty()) {
        let (n, v) = f.split_once('=').unwrap_or((f, "1"));
        if let (Ok(t), Ok(v)) = (<[u8; 4]>::try_from(n.trim().as_bytes()), v.trim().parse()) {
            out.push(Feature::new(Tag::new(&t), v, ..));
        }
    }
    if smcp {
        out.push(Feature::new(Tag::new(b"smcp"), 1, ..));
    }
    // Letters that stand apart are not joined.
    if look.letters != 0 {
        out.extend([b"liga", b"clig", b"dlig"].map(|t| Feature::new(Tag::new(t), 0, ..)));
    }
    out
}

/// The size of small capitals beside the capitals.
const SMALL: f64 = 0.8;

/// Cuts a paragraph into pieces and shapes them. `levels` are the directions of its bytes, `looks` the looks of the whole text.
pub(crate) fn pieces(text: &str, para: Range<usize>, looks: &[(usize, Look)], levels: &[u8]) -> Vec<Piece> {
    let part = &text[para.clone()];
    let scripts = scripts(part);
    let mut out: Vec<Piece> = Vec::new();
    let mut k = looks.partition_point(|l| l.0 <= para.start).saturating_sub(1);
    // The run that grows: its first byte and what it is.
    struct Open {
        from: usize,
        level: u8,
        script: [u8; 4],
        face: Rc<Face>,
        small: bool,
        look: usize,
    }
    let mut open: Option<Open> = None;
    let mut set: Option<(usize, Rc<FontSet>)> = None;
    let close = |out: &mut Vec<Piece>, o: Option<Open>, to: usize| {
        let Some(o) = o.filter(|o| o.from < to) else { return };
        let look = &looks[o.look].1;
        let (scale, up) = scaled(look, &o.face);
        let base = pts(look.desc.size());
        let real = look.small_caps && has_small_caps(&o.face);
        let small = o.small && !real;
        let size = base * scale * if small { SMALL } else { 1.0 };
        let rise = pts(look.rise) + up * base;
        let how = How { face: o.face, size, script: o.script, upper: look.upper || small, features: features(look, real), letters: pts(look.letters) };
        let (clusters, marks) = shape(text, o.from..to, &how, o.level % 2 == 1);
        // Small capitals keep the line as high as capitals do.
        let (ascent, descent, height) = heights(&how.face, if small { base * scale } else { size }, look.line_height);
        out.push(Piece { from: o.from, to, level: o.level, kind: Kind::Text, how, rise, ascent: ascent + rise, descent: descent - rise, height, clusters, marks });
    };
    for ((i, c), script) in part.char_indices().zip(&scripts) {
        let at = para.start + i;
        let end = at + c.len_utf8();
        while looks.get(k + 1).is_some_and(|l| l.0 <= at) {
            k += 1;
        }
        let look = &looks[k].1;
        let level = levels.get(i).copied().unwrap_or(0);
        if set.as_ref().is_none_or(|s| s.0 != k) {
            set = Some((k, set_of(&look.desc)));
        }
        let Some((_, fonts)) = &set else { continue };
        if look.shape.is_some() || c == '\t' {
            close(&mut out, open.take(), at);
            let Some(face) = fonts.first() else { continue };
            let size = pts(look.desc.size());
            let (ascent, descent, height) = match look.shape {
                Some(r) => (pts(-r.y()), pts(r.y() + r.height()), pts(r.height())),
                None => heights(&face, size, look.line_height),
            };
            let rise = pts(look.rise);
            let how = How { face, size, script: *b"Zyyy", upper: false, features: Vec::new(), letters: 0.0 };
            let cluster = Cluster { from: at, to: end, marks: 0..0, width: look.shape.map_or(0.0, |r| pts(r.width())), space: false, safe: true };
            let kind = if look.shape.is_some() { Kind::Object } else { Kind::Tab };
            out.push(Piece { from: at, to: end, level, kind, how, rise, ascent: ascent + rise, descent: descent - rise, height, clusters: vec![cluster], marks: Rc::default() });
            continue;
        }
        let small = look.small_caps && c.is_lowercase();
        let goes_on = open.as_ref().is_some_and(|o| o.level == level && (o.look == k || looks[o.look].1.shapes_like(look)));
        // Spaces, marks and unseen signs stay in the font of the letters before them.
        let follows = goes_on && (is_mark(c) || joins(c) || unseen(c) || is_space(c));
        let face = match &open {
            Some(o) if follows && (o.face.has(c) || !is_mark(c)) => Some(o.face.clone()),
            _ => {
                let picture = part[i + c.len_utf8()..].starts_with('\u{FE0F}') || matches!(c, '\u{1F1E6}'..='\u{1F1FF}' | '\u{1F300}'..='\u{1FAFF}');
                let shown = if look.upper || small { c.to_uppercase().next().unwrap_or(c) } else { c };
                let own = if picture && is_emoji(c) { fonts.emoji(c) } else { None };
                if unseen(c) || is_space(c) { fonts.first() } else { own.or_else(|| fonts.face_for(shown, Some(*script))) }
            }
        };
        let Some(face) = face else { continue };
        let same = goes_on
            && open.as_ref().is_some_and(|o| Rc::ptr_eq(&o.face, &face) && (o.script == *script || follows) && (o.small == small || !look.small_caps || follows));
        if !same {
            close(&mut out, open.take(), at);
            open = Some(Open { from: at, level, script: *script, face, small, look: k });
        }
    }
    close(&mut out, open.take(), para.end);
    out
}

/// Over the baseline, under it, and from line to line.
pub(crate) fn heights(f: &Face, size: f64, line: Option<i32>) -> (f64, f64, f64) {
    let (a, d) = (f.sizes.ascent * size, f.sizes.descent * size);
    match line {
        Some(h) => {
            let more = pts(h) - (a + d);
            (a + more / 2.0, d + more / 2.0, pts(h))
        }
        None => (a, d, a + d + f.sizes.gap * size),
    }
}

/// Shapes some letters. Gives the clusters in the order of the text, and their glyphs.
fn shape(text: &str, range: Range<usize>, how: &How, rtl: bool) -> (Vec<Cluster>, Rc<Vec<Mark>>) {
    let _t = crate::spent::Spent::on(4);
    thread_local!(static BUFFER: RefCell<Buffer> = RefCell::new(Buffer::new()));
    let part = &text[range.clone()];
    BUFFER.with(|b| {
        let mut b = b.borrow_mut();
        b.clear();
        for (i, c) in part.char_indices() {
            let at = (range.start + i) as u32;
            match c {
                // A line break has no picture.
                '\n' | '\r' | '\u{2028}' | '\u{2029}' => b.push(0x200B, at),
                c if how.upper => c.to_uppercase().for_each(|c| b.push(c.into(), at)),
                c => b.push(c.into(), at),
            }
        }
        let near = |s: &str, back: bool| -> String {
            let line = |c: &char| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}');
            if back {
                let v: Vec<char> = s.chars().rev().take(5).take_while(line).collect();
                v.into_iter().rev().collect()
            } else {
                s.chars().take(5).take_while(line).collect()
            }
        };
        b.set_pre_context(&near(&text[..range.start], true));
        b.set_post_context(&near(&text[range.end..], false));
        let dir = if rtl { Direction::RightToLeft } else { Direction::LeftToRight };
        b.set_direction(dir);
        let script = Script::from_iso15924_tag(Tag::new(&how.script));
        b.set_script(script);
        let plan = {
            let mut plans = how.face.plans.borrow_mut();
            let key = (rtl, how.script, how.features.clone());
            match plans.iter().find(|p| p.0 == key) {
                Some(p) => p.1.clone(),
                None => {
                    let p = Rc::new(ShapePlan::new(&how.face.shaper, dir, script, None, &how.features));
                    plans.push((key, p.clone()));
                    p
                }
            }
        };
        let font = ShaperFont::new(&how.face.shaper);
        let done = harfrust::shape(&font, &mut b, ShapeOptions::new().plan(Some(&plan)).features(&how.features));
        let k = how.size / how.face.upem;
        let mut clusters: Vec<Cluster> = Vec::new();
        let mut marks: Vec<Mark> = Vec::new();
        if done.is_ok() {
            // The glyphs come from left to right.
            for (g, p) in b.glyph_infos().iter().zip(b.glyph_positions()) {
                let at = g.cluster as usize;
                if clusters.last().is_none_or(|c| c.from != at) {
                    clusters.push(Cluster { from: at, to: at, marks: marks.len()..marks.len(), width: 0.0, space: false, safe: true });
                }
                let Some(c) = clusters.last_mut() else { continue };
                c.safe &= !g.unsafe_to_break();
                marks.push(Mark { id: g.glyph_id, x: c.width + f64::from(p.x_offset) * k, y: f64::from(p.y_offset) * k, advance: f64::from(p.x_advance) * k });
                c.width += f64::from(p.x_advance) * k;
                c.marks.end = marks.len();
            }
            if rtl {
                clusters.reverse();
            }
        } else {
            // A broken font: the letters keep a place.
            clusters = part.char_indices().map(|(i, _)| Cluster { from: range.start + i, to: 0, marks: 0..0, width: how.size * 0.5, space: false, safe: true }).collect();
        }
        let mut end = range.end;
        for c in clusters.iter_mut().rev() {
            c.to = end;
            end = c.from;
            c.space = text[c.from..c.to].chars().all(is_space);
            if how.letters != 0.0 {
                c.width += how.letters;
                marks[c.marks.clone()].iter_mut().for_each(|m| m.x += how.letters / 2.0);
            }
        }
        (clusters, Rc::new(marks))
    })
}
