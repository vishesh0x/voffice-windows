//! One line of a layout: its letters from left to right, and the questions about them.

use crate::attrs::{Look, Underline};
use crate::fonts::{Face, FontMetrics};
use crate::layout::letters;
use crate::shape::{Kind, Piece};
use crate::{pts, units, FontDescription};
use cairo::{Glyph, GlyphRun};
use std::cell::OnceCell;
use std::rc::Rc;

/// A piece with its left edge from the left of the line.
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub x: f64,
    pub width: f64,
    pub piece: Piece,
}

impl Run {
    /// The clusters from left to right, with their left edges from the left of the line.
    fn clusters(&self) -> impl Iterator<Item = (f64, &crate::shape::Cluster)> {
        let n = self.piece.clusters.len();
        let rtl = self.piece.rtl();
        let mut x = self.x;
        (0..n).map(move |i| {
            let c = &self.piece.clusters[if rtl { n - 1 - i } else { i }];
            let at = x;
            x += c.width;
            (at, c)
        })
    }
}

#[derive(Debug)]
pub(crate) struct Data {
    pub start: usize,
    pub len: usize,
    /// It is the first line of its paragraph, or the last one.
    pub first: bool,
    pub last: bool,
    pub rtl: bool,
    /// From left to right.
    pub runs: Vec<Run>,
    pub width: f64,
    pub ascent: f64,
    pub descent: f64,
    /// The height with the gaps of the fonts.
    pub full: f64,
    pub text: Rc<str>,
}

impl Data {
    #[allow(clippy::too_many_arguments)]
    pub fn new(text: Rc<str>, start: usize, len: usize, first: bool, last: bool, rtl: bool, runs: Vec<Piece>, _levels: &[u8], _para: usize) -> Data {
        let mut d = Data { start, len, first, last, rtl, runs: Vec::new(), width: 0.0, ascent: 0.0, descent: 0.0, full: 0.0, text };
        d.order(runs);
        d
    }

    pub fn height(&self) -> f64 {
        self.ascent + self.descent
    }

    /// Puts pieces, given in the order of the text, from left to right by their levels.
    pub fn order(&mut self, mut p: Vec<Piece>) {
        self.ascent = p.iter().map(|r| r.ascent).fold(f64::MIN, f64::max);
        self.descent = p.iter().map(|r| r.descent).fold(f64::MIN, f64::max);
        self.full = p.iter().map(|r| r.height).fold(0.0, f64::max);
        if p.is_empty() {
            (self.ascent, self.descent) = (0.0, 0.0);
        }
        // From the highest level down to the least odd one, turn round each stretch of at least that level.
        let top = p.iter().map(|r| r.level).max().unwrap_or(0);
        let least = p.iter().map(|r| r.level).filter(|l| l % 2 == 1).min();
        if let Some(least) = least {
            for l in (least..=top).rev() {
                let mut i = 0;
                while i < p.len() {
                    let n = p[i..].iter().take_while(|r| r.level >= l).count();
                    p[i..i + n].reverse();
                    i += n.max(1);
                }
            }
        }
        let mut x = 0.0;
        self.runs = p
            .into_iter()
            .map(|piece| {
                let width = piece.clusters.iter().map(|c| c.width).sum();
                let r = Run { x, width, piece };
                x += width;
                r
            })
            .collect();
        self.width = x;
    }

    /// Makes the spaces wider, so that the line is `more` wider.
    pub fn stretch(&mut self, more: f64) {
        if more <= 0.0 {
            return;
        }
        // Only what comes after the last tab moves.
        let from = self.runs.iter().filter(|r| r.piece.kind == Kind::Tab).map(|r| r.piece.to).max().unwrap_or(0);
        let open = |c: &crate::shape::Cluster| c.space && c.width > 0.0 && c.from >= from;
        let n = self.runs.iter().flat_map(|r| &r.piece.clusters).filter(|c| open(c)).count();
        if n > 0 {
            let step = more / n as f64;
            self.runs.iter_mut().flat_map(|r| &mut r.piece.clusters).filter(|c| open(c)).for_each(|c| c.width += step);
        } else {
            // A line without spaces grows between its letters.
            let last = self.runs.iter().flat_map(|r| &r.piece.clusters).filter(|c| c.width > 0.0).map(|c| c.from).max();
            let inner = |c: &crate::shape::Cluster| c.width > 0.0 && Some(c.from) != last && c.from >= from;
            let n = self.runs.iter().flat_map(|r| &r.piece.clusters).filter(|c| inner(c)).count();
            if n == 0 {
                return;
            }
            let step = more / n as f64;
            self.runs.iter_mut().flat_map(|r| &mut r.piece.clusters).filter(|c| inner(c)).for_each(|c| c.width += step);
        }
        let mut x = 0.0;
        for r in &mut self.runs {
            r.x = x;
            r.width = r.piece.clusters.iter().map(|c| c.width).sum();
            x += r.width;
        }
        self.width = x;
    }
}

/// What a line shows, in the order of drawing. Places are points from the left of the line on its baseline; y goes down. A
/// colour is None where the text has the colour of the context.
#[derive(Debug, Clone)]
pub enum Part {
    Area { x: f64, y: f64, w: f64, h: f64, color: Option<[f64; 4]> },
    Letters { run: Rc<GlyphRun>, x: f64, y: f64, color: Option<[f64; 4]>, alpha: f64 },
    /// The wavy line of an error, `h` high.
    Wave { x: f64, y: f64, w: f64, h: f64, color: Option<[f64; 4]> },
}

/// One line of a layout.
#[derive(Clone)]
pub struct LayoutLine(pub(crate) Rc<Data>, pub(crate) Rc<Vec<(usize, Look)>>, pub(crate) Rc<OnceCell<Vec<Part>>>);

impl std::fmt::Debug for LayoutLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LayoutLine {}+{}", self.0.start, self.0.len)
    }
}

/// The answer to "which letter is here".
#[derive(Debug, Clone, Copy)]
pub struct XToIndex {
    inside: bool,
    index: i32,
    trailing: i32,
}

impl XToIndex {
    pub fn is_inside(&self) -> bool {
        self.inside
    }
    pub fn index(&self) -> i32 {
        self.index
    }
    pub fn trailing(&self) -> i32 {
        self.trailing
    }
}

/// A run of letters of one font, for its sizes.
#[derive(Debug, Clone)]
pub struct GlyphItem(Item);
#[derive(Debug, Clone)]
pub struct Item(Analysis);
#[derive(Debug, Clone)]
pub struct Analysis(FontOf);
/// A font at a size.
#[derive(Debug, Clone)]
pub struct FontOf(FontMetrics, Rc<Face>);

impl GlyphItem {
    pub fn item(&self) -> &Item {
        &self.0
    }
}
impl Item {
    pub fn analysis(&self) -> &Analysis {
        &self.0
    }
}
impl Analysis {
    pub fn font(&self) -> &FontOf {
        &self.0
    }
}

pub trait FontExt {
    fn metrics(&self, language: Option<&str>) -> FontMetrics;
    /// The font that is really used, which can be another one than the text asks for.
    fn describe(&self) -> FontDescription;
}
impl FontExt for FontOf {
    fn metrics(&self, _: Option<&str>) -> FontMetrics {
        self.0
    }
    fn describe(&self) -> FontDescription {
        let mut d = FontDescription::new();
        d.set_family(&self.1.family());
        d
    }
}

impl LayoutLine {
    pub fn start_index(&self) -> i32 {
        self.0.start as i32
    }
    pub fn length(&self) -> i32 {
        self.0.len as i32
    }

    /// The runs with letters.
    pub fn runs(&self) -> Vec<GlyphItem> {
        self.0
            .runs
            .iter()
            .map(|r| {
                let (f, k) = (&r.piece.how.face.sizes, r.piece.how.size);
                let m = FontMetrics { ascent: units(f.ascent * k), descent: units(f.descent * k), height: units((f.ascent + f.descent + f.gap) * k) };
                GlyphItem(Item(Analysis(FontOf(m, r.piece.how.face.clone()))))
            })
            .collect()
    }

    /// The place of a letter: its left edge for text that runs to the right, or its other edge.
    pub fn index_to_x(&self, index: i32, trailing: bool) -> i32 {
        let d = &self.0;
        let at = (index.max(0) as usize).clamp(d.start, d.start + d.len);
        for r in d.runs.iter().filter(|r| r.piece.from <= at && at < r.piece.to) {
            if let Some((x, c)) = r.clusters().filter(|(_, c)| c.from <= at && at < c.to).next() {
                let t = &d.text[c.from..c.to];
                let edges = letters(t);
                let n = (edges.len() + 1) as f64;
                let mut k = edges.iter().filter(|e| **e <= at - c.from).count() as f64;
                if trailing {
                    k += 1.0;
                }
                let part = c.width * k / n;
                return units(if r.piece.rtl() { x + c.width - part } else { x + part });
            }
        }
        // After the last letter: the end of the line in its direction.
        if at >= d.start + d.len && d.len > 0 {
            if let Some(r) = d.runs.iter().max_by_key(|r| r.piece.to) {
                return units(if d.rtl {
                    if r.piece.rtl() { r.x } else { 0.0 }
                } else if r.piece.rtl() {
                    d.width
                } else {
                    r.x + r.width
                });
            }
        }
        units(if d.rtl { d.width } else { 0.0 })
    }

    /// The letter at a place, from the left of the line.
    pub fn x_to_index(&self, x: i32) -> XToIndex {
        let d = &self.0;
        let x = pts(x);
        let inside = x >= 0.0 && x < d.width;
        let none = XToIndex { inside: false, index: d.start as i32, trailing: 0 };
        let (Some(a), Some(b)) = (d.runs.first(), d.runs.last()) else { return none };
        let chars = |c: &crate::shape::Cluster, from: usize, to: usize| d.text[c.from + from..c.from + to].chars().count() as i32;
        let hit = |c: &crate::shape::Cluster, rtl: bool, part: f64| {
            // `part` is how far the point is in the cluster, in the direction of reading.
            let len = c.to - c.from;
            let mut edges = letters(&d.text[c.from..c.to]);
            edges.insert(0, 0);
            edges.push(len);
            let n = edges.len() - 1;
            let p = (if rtl { 1.0 - part } else { part }).clamp(0.0, 1.0) * n as f64;
            let i = (p as usize).min(n - 1);
            let late = p - i as f64 >= 0.5;
            let mut trailing = if late { chars(c, edges[i], edges[i + 1]) } else { 0 };
            // The place after the last letter of a line that goes on is the first one of the next line.
            if late && !d.last && c.from + edges[i + 1] >= d.start + d.len {
                trailing = 0;
            }
            XToIndex { inside, index: (c.from + edges[i]) as i32, trailing }
        };
        if x < 0.0 {
            return a.clusters().next().map_or(none, |(_, c)| hit(c, a.piece.rtl(), 0.0));
        }
        let mut last = None;
        for r in &d.runs {
            for (at, c) in r.clusters() {
                if x < at + c.width {
                    return hit(c, r.piece.rtl(), (x - at) / c.width.max(1e-9));
                }
                last = Some((c.clone(), r.piece.rtl()));
            }
        }
        let _ = b;
        last.map_or(none, |(c, rtl)| hit(&c, rtl, 1.0))
    }

    /// The stretches of the line that a part of the text covers: pairs of left and right edges, from the left of the layout's
    /// line.
    pub fn x_ranges(&self, from: i32, to: i32) -> Vec<i32> {
        let (from, to) = (from.max(0) as usize, to.max(0) as usize);
        let mut out: Vec<i32> = Vec::new();
        for r in &self.0.runs {
            let (a, b) = (from.max(r.piece.from), to.min(r.piece.to));
            if a >= b {
                continue;
            }
            let edge = |i: usize| {
                if i >= r.piece.to {
                    units(if r.piece.rtl() { r.x } else { r.x + r.width })
                } else {
                    self.index_to_x(i as i32, false)
                }
            };
            let (p, q) = (edge(a), edge(b));
            let (p, q) = (p.min(q), p.max(q));
            match out.last_mut() {
                Some(l) if (*l - p).abs() <= 1 => *l = q,
                _ => out.extend([p, q]),
            }
        }
        out
    }

    fn color(c: Option<[u16; 3]>, alpha: Option<u16>) -> Option<[f64; 4]> {
        let f = |v: u16| f64::from(v) / 65535.0;
        c.map(|c| [f(c[0]), f(c[1]), f(c[2]), alpha.map_or(1.0, f)])
    }

    /// What to draw.
    pub fn parts(&self) -> &[Part] {
        self.2.get_or_init(|| {
            let (mut areas, mut texts, mut lines) = (Vec::new(), Vec::new(), Vec::new());
            let looks = &self.1;
            let look_of = |at: usize| looks.partition_point(|l| l.0 <= at).saturating_sub(1);
            for r in &self.0.runs {
                let p = &r.piece;
                // The clusters from left to right, in groups of one look.
                let cl: Vec<(f64, &crate::shape::Cluster)> = r.clusters().collect();
                let mut i = 0;
                while i < cl.len() {
                    let k = look_of(cl[i].1.from);
                    let n = cl[i..].iter().take_while(|c| look_of(c.1.from) == k).count();
                    let group = &cl[i..i + n];
                    i += n;
                    let look = &looks[k].1;
                    let x0 = group[0].0;
                    let w: f64 = group.iter().map(|c| c.1.width).sum();
                    let color = LayoutLine::color(look.fore, look.alpha);
                    if let Some(c) = LayoutLine::color(look.back, None) {
                        areas.push(Part::Area { x: x0, y: -self.0.ascent, w, h: self.0.height(), color: Some(c) });
                    }
                    if p.kind == Kind::Text {
                        let mut glyphs = Vec::new();
                        let (lo, hi) = (group.iter().map(|c| c.1.from).min().unwrap_or(0), group.iter().map(|c| c.1.to).max().unwrap_or(0));
                        for (x, c) in group {
                            for (j, m) in p.marks[c.marks.clone()].iter().enumerate() {
                                // The text of a cluster belongs to its first glyph.
                                let (from, to) = if j == 0 { (c.from - lo, c.to - lo) } else { (c.to - lo, c.to - lo) };
                                glyphs.push(Glyph { id: m.id, x: (x - x0 + m.x) as f32, y: -m.y as f32, advance: m.advance as f32, from: from as u32, to: to as u32 });
                            }
                        }
                        // A line break at the end shows nothing.
                        if !glyphs.is_empty() && !group.iter().all(|c| c.1.space) {
                            let run = GlyphRun { font: p.how.face.font.clone(), size: p.how.size as f32, glyphs, text: self.0.text[lo..hi].into() };
                            texts.push(Part::Letters { run: Rc::new(run), x: x0, y: -p.rise, color, alpha: if look.fore.is_none() { look.alpha.map_or(1.0, |a| f64::from(a) / 65535.0) } else { 1.0 } });
                        }
                    }
                    let s = &p.how.face.sizes;
                    let size = p.how.size;
                    let base = -p.rise;
                    let thick = s.under_thick * size;
                    let y = base - s.under_at * size;
                    match look.under {
                        Underline::None => {}
                        Underline::Single | Underline::SingleLine => lines.push(Part::Area { x: x0, y, w, h: thick, color }),
                        Underline::Low => lines.push(Part::Area { x: x0, y: base + p.descent, w, h: thick, color }),
                        Underline::Double | Underline::DoubleLine => {
                            lines.push(Part::Area { x: x0, y, w, h: thick, color });
                            lines.push(Part::Area { x: x0, y: y + 2.0 * thick, w, h: thick, color });
                        }
                        Underline::Error | Underline::ErrorLine => lines.push(Part::Wave { x: x0, y, w, h: 3.0 * thick, color }),
                    }
                    if look.strike {
                        lines.push(Part::Area { x: x0, y: base - s.strike_at * size, w, h: s.strike_thick * size, color });
                    }
                }
            }
            areas.into_iter().chain(texts).chain(lines).collect()
        })
    }
}
