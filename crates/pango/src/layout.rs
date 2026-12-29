//! A text in lines.

use crate::attrs::{looks, Look};
use crate::fonts::set_of;
use crate::line::{Data, LayoutLine};
use crate::shape::{heights, pieces, Cluster, Kind, Piece};
use crate::{pts, units, Alignment, AttrList, Context, Direction, EllipsizeMode, FontDescription, Rectangle, TabAlign, TabArray, WrapMode};
use icu_segmenter::options::LineBreakOptions;
use icu_segmenter::{GraphemeClusterSegmenter, LineSegmenter};
use std::cell::{RefCell};
use std::ops::Range;
use std::rc::Rc;
use unicode_bidi::{BidiInfo, Level};

#[derive(Clone)]
struct Inner {
    context: Context,
    desc: Option<FontDescription>,
    text: Rc<str>,
    attrs: Option<AttrList>,
    /// Units, or less than 0 for no limit.
    width: i32,
    /// With an ellipsis: how many lines a paragraph has at most (less than 0), or how high the text is (more than 0).
    height: i32,
    wrap: WrapMode,
    align: Alignment,
    justify: bool,
    indent: i32,
    tabs: Option<TabArray>,
    auto_dir: bool,
    single: bool,
    ellipsize: EllipsizeMode,
    spacing: f32,
    done: Option<Rc<Done>>,
}

/// The lines and where they are.
pub(crate) struct Done {
    lines: Vec<LayoutLine>,
    /// The left edge, the top and the baseline of each line, in points.
    at: Vec<(f64, f64, f64)>,
    /// The left edge of all, and their width and height.
    x: f64,
    w: f64,
    h: f64,
}

/// A text to lay out. Its clones are the same layout, as in Pango.
#[derive(Clone)]
pub struct Layout(Rc<RefCell<Inner>>);

impl std::fmt::Debug for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Layout {:?}", self.0.borrow().text)
    }
}

macro_rules! setters {
    ($($name:ident $field:ident $t:ty;)*) => {$(
        pub fn $name(&self, v: $t) {
            let mut i = self.0.borrow_mut();
            i.$field = v;
            i.done = None;
        }
    )*};
}

impl Layout {
    pub fn new(c: &Context) -> Layout {
        Layout(Rc::new(RefCell::new(Inner {
            context: c.clone(),
            desc: None,
            text: "".into(),
            attrs: None,
            width: -1,
            height: -1,
            wrap: WrapMode::Word,
            align: Alignment::Left,
            justify: false,
            indent: 0,
            tabs: None,
            auto_dir: true,
            single: false,
            ellipsize: EllipsizeMode::None,
            spacing: 0.0,
            done: None,
        })))
    }

    setters! {
        set_width width i32;
        set_height height i32;
        set_wrap wrap WrapMode;
        set_alignment align Alignment;
        set_justify justify bool;
        set_indent indent i32;
        set_auto_dir auto_dir bool;
        set_single_paragraph_mode single bool;
        set_ellipsize ellipsize EllipsizeMode;
        set_line_spacing spacing f32;
    }

    pub fn set_text(&self, t: &str) {
        let mut i = self.0.borrow_mut();
        i.text = t.into();
        i.done = None;
    }
    pub fn set_font_description(&self, d: Option<&FontDescription>) {
        let mut i = self.0.borrow_mut();
        i.desc = d.cloned();
        i.done = None;
    }
    /// Later changes of the list do not count until it is set again.
    pub fn set_attributes(&self, a: Option<&AttrList>) {
        let mut i = self.0.borrow_mut();
        i.attrs = a.cloned();
        i.done = None;
    }
    pub fn set_tabs(&self, t: Option<&TabArray>) {
        let mut i = self.0.borrow_mut();
        i.tabs = t.cloned();
        i.done = None;
    }

    pub fn text(&self) -> String {
        self.0.borrow().text.to_string()
    }
    pub fn width(&self) -> i32 {
        self.0.borrow().width
    }
    pub fn indent(&self) -> i32 {
        self.0.borrow().indent
    }
    pub fn alignment(&self) -> Alignment {
        self.0.borrow().align
    }
    pub fn font_description(&self) -> Option<FontDescription> {
        self.0.borrow().desc.clone()
    }
    pub fn attributes(&self) -> Option<AttrList> {
        self.0.borrow().attrs.clone()
    }

    pub(crate) fn done(&self) -> Rc<Done> {
        if let Some(d) = &self.0.borrow().done {
            return d.clone();
        }
        let d = Rc::new(self.0.borrow().run());
        self.0.borrow_mut().done = Some(d.clone());
        d
    }

    /// The width and the height in units.
    pub fn size(&self) -> (i32, i32) {
        let r = self.extents().1;
        (r.width(), r.height())
    }

    /// The width and the height in pixels.
    pub fn pixel_size(&self) -> (i32, i32) {
        let (w, h) = self.size();
        ((w + crate::SCALE - 1) / crate::SCALE, (h + crate::SCALE - 1) / crate::SCALE)
    }

    /// The direction of the text at a byte.
    pub fn direction(&self, at: i32) -> Direction {
        let me = self.0.borrow();
        let at = usize::try_from(at).unwrap_or(0).min(me.text.len());
        let (para, _) = paragraphs(&me.text, me.single).into_iter().find(|p| at <= p.1).unwrap_or((0..me.text.len(), me.text.len()));
        let (rtl, levels) = me.levels(&me.text[para.clone()]);
        if levels.get(at.saturating_sub(para.start)).map_or(rtl, |l| l % 2 == 1) {
            Direction::Rtl
        } else {
            Direction::Ltr
        }
    }

    /// The box of the ink (here the same as the other one) and the box of the text.
    pub fn extents(&self) -> (Rectangle, Rectangle) {
        let d = self.done();
        let r = Rectangle::new(units(d.x), 0, units(d.w), units(d.h));
        (r, r)
    }

    /// The baseline of the first line.
    pub fn baseline(&self) -> i32 {
        self.done().at.first().map_or(0, |a| units(a.2))
    }
    pub fn line_count(&self) -> i32 {
        self.done().lines.len() as i32
    }
    pub fn line_readonly(&self, i: i32) -> Option<LayoutLine> {
        self.done().lines.get(usize::try_from(i).ok()?).cloned()
    }
    pub fn iter(&self) -> LayoutIter {
        LayoutIter { done: self.done(), at: 0 }
    }

    fn line_of(&self, d: &Done, index: usize) -> usize {
        // A place between two lines belongs to the second one.
        d.lines.iter().rposition(|l| l.0.start <= index).unwrap_or(0)
    }

    /// The line with a byte of the text, and the place of the letter in that line.
    pub fn index_to_line_x(&self, index: i32, trailing: bool) -> (i32, i32) {
        let d = self.done();
        let n = self.line_of(&d, index.max(0) as usize);
        (n as i32, d.lines.get(n).map_or(0, |l| l.index_to_x(index, trailing)))
    }

    /// The box of a letter. Its width is less than 0 for a letter that runs to the left.
    pub fn index_to_pos(&self, index: i32) -> Rectangle {
        let d = self.done();
        let n = self.line_of(&d, index.max(0) as usize);
        let (Some(l), Some(at)) = (d.lines.get(n), d.at.get(n)) else { return Rectangle::default() };
        let (a, b) = (l.index_to_x(index, false), l.index_to_x(index, true));
        Rectangle::new(units(at.0) + a, units(at.1), b - a, units(l.0.height()))
    }

    /// The boxes of the caret: for the direction of the line, and for the other one.
    pub fn cursor_pos(&self, index: i32) -> (Rectangle, Rectangle) {
        let d = self.done();
        let n = self.line_of(&d, index.max(0) as usize);
        let (Some(l), Some(at)) = (d.lines.get(n), d.at.get(n)) else { return Default::default() };
        let r = Rectangle::new(units(at.0) + l.index_to_x(index, false), units(at.1), 0, units(l.0.height()));
        (r, r)
    }

    /// The letter at a point: whether the point is on the text, the byte of the letter, and how many letters more the nearest
    /// edge is.
    pub fn xy_to_index(&self, x: i32, y: i32) -> (bool, i32, i32) {
        let d = self.done();
        let (x, y) = (pts(x), pts(y));
        let n = d.at.iter().zip(&d.lines).position(|(a, l)| y < a.1 + l.0.height()).unwrap_or(d.lines.len().saturating_sub(1));
        let (Some(l), Some(at)) = (d.lines.get(n), d.at.get(n)) else { return (false, 0, 0) };
        let hit = l.x_to_index(units(x - at.0));
        (hit.is_inside() && y >= 0.0 && y < d.h, hit.index(), hit.trailing())
    }

    /// The lines with their left edge and their baseline, in points.
    pub fn placed(&self) -> Vec<(LayoutLine, f64, f64)> {
        let d = self.done();
        d.lines.iter().cloned().zip(&d.at).map(|(l, a)| (l, a.0, a.2)).collect()
    }
}

/// Goes over the lines of a layout.
pub struct LayoutIter {
    done: Rc<Done>,
    at: usize,
}

impl LayoutIter {
    pub fn line_readonly(&self) -> Option<LayoutLine> {
        self.done.lines.get(self.at).cloned()
    }
    /// The boxes of the ink and of the text of the line, from the corner of the layout.
    pub fn line_extents(&self) -> (Rectangle, Rectangle) {
        let (Some(l), Some(a)) = (self.done.lines.get(self.at), self.done.at.get(self.at)) else { return Default::default() };
        let r = Rectangle::new(units(a.0), units(a.1), units(l.0.width), units(l.0.height()));
        (r, r)
    }
    pub fn baseline(&self) -> i32 {
        self.done.at.get(self.at).map_or(0, |a| units(a.2))
    }
    pub fn next_line(&mut self) -> bool {
        let more = self.at + 1 < self.done.lines.len();
        self.at += usize::from(more);
        more
    }
}

/// The paragraphs of a text: their bytes without the break, and the start of the next one.
fn paragraphs(text: &str, single: bool) -> Vec<(Range<usize>, usize)> {
    if single {
        return vec![(0..text.len(), text.len())];
    }
    let (mut out, mut from) = (Vec::new(), 0);
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\u{2029}' | '\u{2028}') {
            if c == '\r' && it.peek().is_some_and(|n| n.1 == '\n') {
                it.next();
            }
            let next = it.peek().map_or(text.len(), |n| n.0);
            out.push((from..i, next));
            from = next;
        }
    }
    out.push((from..text.len(), text.len()));
    out
}

/// Where a line may end: the bytes before which a new line can start.
fn breaks(text: &str) -> Vec<usize> {
    let _t = crate::spent::Spent::on(5);
    if text.is_ascii() && !text.contains(|c: char| c.is_ascii_punctuation()) {
        // Plain words: after each group of spaces.
        let b = text.as_bytes();
        return (1..b.len()).filter(|i| matches!(b[i - 1], b' ' | b'\t') && !matches!(b[*i], b' ' | b'\t')).collect();
    }
    LineSegmenter::new_auto(LineBreakOptions::default()).segment_str(text).filter(|i| *i > 0 && *i < text.len()).collect()
}

struct Tab {
    /// The piece that is the tab, and its cluster.
    piece: usize,
    /// Where the line was at the tab, and where the stop is.
    from: f64,
    stop: f64,
    align: TabAlign,
    point: char,
    /// The width of the text after it, and of its part before the decimal point.
    after: f64,
    whole: f64,
    /// The decimal point came.
    split: bool,
}

impl Tab {
    fn width(&self) -> f64 {
        let back = match self.align {
            TabAlign::Left => 0.0,
            TabAlign::Right => self.after,
            TabAlign::Center => self.after / 2.0,
            TabAlign::Decimal => if self.split { self.whole } else { self.after },
        };
        (self.stop - self.from - back).max(0.0)
    }
}

impl Inner {
    fn base(&self) -> FontDescription {
        self.desc.clone().unwrap_or_default()
    }

    fn run(&self) -> Done {
        let text = &self.text;
        let looks = Rc::new(looks(&self.base(), self.attrs.as_ref(), text.len()));
        let mut lines: Vec<Data> = Vec::new();
        for (para, next) in paragraphs(text, self.single) {
            self.paragraph(para, next, &looks, &mut lines);
        }
        self.place(lines, looks)
    }

    /// The direction of a paragraph and of each of its bytes.
    fn levels(&self, part: &str) -> (bool, Vec<u8>) {
        let own = self.context.dir.get() == Direction::Rtl;
        if part.is_ascii() && !own {
            return (false, Vec::new());
        }
        let level = if own { Level::rtl() } else { Level::ltr() };
        let level = if self.auto_dir {
            match unicode_bidi::get_base_direction(part) {
                unicode_bidi::Direction::Ltr => Level::ltr(),
                unicode_bidi::Direction::Rtl => Level::rtl(),
                unicode_bidi::Direction::Mixed => level,
            }
        } else {
            level
        };
        let info = BidiInfo::new(part, Some(level));
        (level.is_rtl(), info.levels.iter().map(|l| l.number()).collect())
    }

    fn paragraph(&self, para: Range<usize>, next: usize, looks: &[(usize, Look)], out: &mut Vec<Data>) {
        let text = &self.text;
        let part = &text[para.clone()];
        let (rtl, levels) = self.levels(part);
        let look_at = |at: usize| &looks[looks.partition_point(|l| l.0 <= at).saturating_sub(1)].1;
        let empty = |start: usize, first: bool| {
            let l = look_at(start.min(text.len().saturating_sub(1)));
            let size = pts(l.desc.size());
            let (a, d, h) = set_of(&l.desc).first().map_or((size * 0.8, size * 0.2, size), |f| heights(&f, size, l.line_height));
            Data { start, len: 0, first, last: true, rtl, runs: Vec::new(), width: 0.0, ascent: a, descent: d, full: h, text: text.clone() }
        };
        if para.is_empty() {
            out.push(empty(para.start, true));
            return;
        }
        let all = pieces(text, para.clone(), looks, &levels);
        if all.is_empty() {
            let mut l = empty(para.start, true);
            l.len = para.len();
            out.push(l);
            return;
        }
        let words: Vec<usize> = if self.width < 0 || (self.ellipsize == EllipsizeMode::End && self.height == -1) { Vec::new() } else { breaks(part).into_iter().map(|b| b + para.start).filter(|b| look_at(*b).breaks || look_at(b - 1) != look_at(*b)).collect() };
        // The clusters of all pieces in the order of the text: (piece, cluster).
        let flat: Vec<(usize, usize)> = all.iter().enumerate().flat_map(|(p, q)| (0..q.clusters.len()).map(move |c| (p, c))).collect();
        let cl = |i: usize| -> &Cluster { &all[flat[i].0].clusters[flat[i].1] };
        let (mut at, mut first) = (0, true);
        let ends = self.ellipsize == EllipsizeMode::End && self.width >= 0;
        let had = out.len();
        while at < flat.len() {
            // Whether this line is the last one that shows, with all the rest of the paragraph in it.
            let closes = ends && if self.height <= 0 {
                (out.len() - had + 1) as i32 >= -self.height.min(-1)
            } else {
                let used: f64 = out.iter().map(Data::height).sum();
                let next = all[flat[at].0].ascent + all[flat[at].0].descent;
                used + next * 2.0 > pts(self.height)
            };
            let indent = pts(self.indent);
            let inset = if first && indent > 0.0 { indent } else if !first && indent < 0.0 { -indent } else { 0.0 };
            let room = if self.width < 0 { f64::MAX } else { (pts(self.width) - inset).max(0.0) };
            let (end, tabs) = if closes { (flat.len(), self.tabs_in(&all, &flat, at..flat.len(), inset).1) } else { self.fit(&all, &flat, at, room, inset, &words) };
            let (from, to) = (cl(at).from, if end < flat.len() { cl(end).from } else { para.end });
            let last = end >= flat.len();
            let mut runs: Vec<Piece> = all.iter().enumerate().skip(flat[at].0).take_while(|(_, p)| p.from < to).map(|(i, p)| {
                let mut q = p.part(text, from, to);
                if let Some(w) = tabs.iter().find(|t| t.0 == i) {
                    if let Some(c) = q.clusters.first_mut() {
                        c.width = w.1;
                    }
                }
                q
            }).collect();
            if !last {
                hang(&mut runs);
            }
            trim_letters(&mut runs);
            let mut line = Data::new(text.clone(), from, to - from, first, last, rtl, runs, &levels, para.start);
            if closes && line.width > room {
                self.cut(&mut line, room, looks);
            } else if self.justify && !last && self.width >= 0 {
                line.stretch(room - line.width);
            }
            out.push(line);
            at = end;
            first = false;
        }
        let _ = next;
    }

    /// The clusters that go on a line from `at`: the first one of the next line, and the widths of the tabs (piece, width).
    fn fit(&self, all: &[Piece], flat: &[(usize, usize)], at: usize, room: f64, inset: f64, words: &[usize]) -> (usize, Vec<(usize, f64)>) {
        let (mut x, mut tab, mut tabs, mut count) = (0.0f64, None::<Tab>, Vec::new(), 0usize);
        // The width of the spaces at the end until now: they do not count.
        let mut spaces = 0.0;
        let mut word = None;
        let slack = 0.002;
        for i in at..flat.len() {
            let (p, c) = flat[i];
            let (piece, cluster) = (&all[p], &all[p].clusters[c]);
            let can = i > at && words.binary_search(&cluster.from).is_ok();
            if can {
                word = Some(i);
            }
            if piece.kind == Kind::Tab {
                if let Some(t) = tab.take() {
                    tabs.push((t.piece, t.width()));
                }
                let t = self.next_tab(x, inset, &mut count, p);
                x += t.width();
                spaces = 0.0;
                tab = Some(t);
                continue;
            }
            let before = tab.as_ref().map_or(0.0, Tab::width);
            if let Some(t) = &mut tab {
                self.add_to_tab(t, piece, cluster);
            }
            x += cluster.width + tab.as_ref().map_or(0.0, Tab::width) - before;
            if cluster.space {
                spaces += cluster.width;
                continue;
            }
            spaces = 0.0;
            // The space beside the last letter is not on the line.
            if x - piece.how.letters / 2.0 <= room + slack {
                continue;
            }
            let cut = match (word, self.wrap) {
                (Some(w), WrapMode::Word | WrapMode::WordChar) => w,
                (None, WrapMode::Word) => continue,
                // The letter itself goes to the next line, but a line has at least one.
                _ if i > at => {
                    let mut j = i;
                    // An object and its unseen letters stay together, and so do the letters of a stretch without breaks.
                    while j > at && all[flat[j].0].clusters[flat[j].1].width == 0.0 {
                        j -= 1;
                    }
                    if j > at { j } else { continue }
                }
                _ => continue,
            };
            let (_, tabs) = self.tabs_in(all, flat, at..cut, inset);
            return (cut, tabs);
        }
        let _ = spaces;
        tabs.extend(tab.map(|t| (t.piece, t.width())));
        (flat.len(), tabs)
    }

    fn add_to_tab(&self, t: &mut Tab, piece: &Piece, cluster: &Cluster) {
        if !t.split && t.align == TabAlign::Decimal && self.text[cluster.from..cluster.to].starts_with(t.point) {
            t.split = true;
            t.whole = t.after;
        }
        t.after += cluster.width;
        let _ = piece;
    }

    /// The widths of the tabs of some clusters of one line, and the width of the line.
    fn tabs_in(&self, all: &[Piece], flat: &[(usize, usize)], range: Range<usize>, inset: f64) -> (f64, Vec<(usize, f64)>) {
        let (mut x, mut tab, mut out, mut count) = (0.0, None::<Tab>, Vec::new(), 0usize);
        for &(p, c) in &flat[range] {
            let (piece, cluster) = (&all[p], &all[p].clusters[c]);
            if piece.kind == Kind::Tab {
                if let Some(t) = tab.take() {
                    out.push((t.piece, t.width()));
                }
                let t = self.next_tab(x, inset, &mut count, p);
                x += t.width();
                tab = Some(t);
                continue;
            }
            let before = tab.as_ref().map_or(0.0, Tab::width);
            if let Some(t) = &mut tab {
                self.add_to_tab(t, piece, cluster);
            }
            x += cluster.width + tab.as_ref().map_or(0.0, Tab::width) - before;
        }
        out.extend(tab.map(|t| (t.piece, t.width())));
        (x, out)
    }

    /// The stop after `x`. `count` is the first stop that the line did not use.
    fn next_tab(&self, x: f64, inset: f64, count: &mut usize, piece: usize) -> Tab {
        let offset = if self.align == Alignment::Center { 0.0 } else { inset };
        let stops = self.tabs.as_ref().map(|t| &t.stops[..]).filter(|s| !s.is_empty());
        loop {
            let i = *count;
            *count += 1;
            let (align, at, point, least) = match stops {
                Some(s) => match s.get(i) {
                    Some(t) => (t.0, pts(t.1), t.2.unwrap_or('.'), 0.001),
                    None => {
                        // After the last stop the last gap goes on.
                        let last = pts(s[s.len() - 1].1);
                        let gap = last - if s.len() > 1 { pts(s[s.len() - 2].1) } else { 0.0 };
                        let gap = if gap > 0.0 { gap } else { self.tab_width() };
                        (s[s.len() - 1].0, last + gap * (i + 1 - s.len()) as f64, '.', 0.001)
                    }
                },
                None => {
                    let w = self.tab_width();
                    (TabAlign::Left, w * i as f64, '.', w / 8.0)
                }
            };
            let stop = at - offset;
            if stop >= x + least || i > 100_000 {
                return Tab { piece, from: x, stop, align, point, after: 0.0, whole: 0.0, split: false };
            }
        }
    }

    /// Eight spaces of the font.
    fn tab_width(&self) -> f64 {
        let d = self.base();
        let w = pieces("        ", 0..8, &looks(&d, None, 8), &[]).iter().flat_map(|p| &p.clusters).map(|c| c.width).sum::<f64>();
        if w > 0.0 { w } else { pts(d.size()) * 4.0 }
    }

    /// Cuts a line that is too long and puts "…" at its end.
    fn cut(&self, line: &mut Data, room: f64, looks: &[(usize, Look)]) {
        let look = |at: usize| looks[looks.partition_point(|l| l.0 <= at).saturating_sub(1)].1.clone();
        let dots = |at: usize| {
            let l = Look { shape: None, ..look(at) };
            pieces("…", 0.."…".len(), &[(0, l)], &[])
        };
        let mut order: Vec<Piece> = line.runs.drain(..).map(|r| r.piece).collect();
        order.sort_by_key(|p| p.from);
        let mut kept: Vec<Piece> = Vec::new();
        let (mut x, mut at) = (0.0, line.start);
        let need = |at: usize| dots(at).iter().flat_map(|p| &p.clusters).map(|c| c.width).sum::<f64>();
        let mut w = need(at);
        'all: for p in &order {
            let mut n = 0;
            if let Some(c) = p.clusters.first() {
                w = need(c.from);
            }
            for c in &p.clusters {
                if x + c.width + w > room {
                    if n > 0 {
                        kept.push(p.part(&self.text, p.from, c.from));
                    }
                    at = c.from;
                    break 'all;
                }
                x += c.width;
                n += 1;
            }
            kept.push(p.clone());
            at = p.to;
        }
        for mut d in dots(at) {
            // The dots stand for the letters that are not shown.
            let to = line.start + line.len;
            (d.from, d.to) = (at, to);
            d.level = u8::from(line.rtl);
            d.clusters.iter_mut().for_each(|c| (c.from, c.to) = (at, to));
            kept.push(d);
        }
        line.order(kept);
    }

    /// Puts the lines under each other.
    fn place(&self, lines: Vec<Data>, looks: Rc<Vec<(usize, Look)>>) -> Done {
        let widest = lines.iter().map(|l| l.width).fold(0.0, f64::max);
        let full = if self.width < 0 { widest } else { pts(self.width) };
        let base_rtl = self.context.dir.get() == Direction::Rtl;
        let indent = pts(self.indent);
        let mut at = Vec::with_capacity(lines.len());
        let mut top = 0.0;
        let mut base = 0.0;
        for (i, l) in lines.iter().enumerate() {
            let turned = self.auto_dir && l.rtl != base_rtl;
            let align = match self.align {
                Alignment::Left if turned => Alignment::Right,
                Alignment::Right if turned => Alignment::Left,
                a => a,
            };
            let mut x = match align {
                Alignment::Left => 0.0,
                Alignment::Right => full - l.width,
                Alignment::Center => (full - l.width) / 2.0,
            };
            let inset = if l.first { indent.max(0.0) } else { (-indent).max(0.0) };
            match align {
                Alignment::Left => x += inset,
                Alignment::Right => x -= inset,
                Alignment::Center => {}
            }
            base = if i == 0 || self.spacing == 0.0 { top + l.ascent } else { base + f64::from(self.spacing) * l.full };
            let y = base - l.ascent;
            at.push((x, y, base));
            top = y + l.height();
        }
        let x0 = at.iter().map(|a| a.0).fold(f64::MAX, f64::min);
        let x1 = at.iter().zip(&lines).map(|(a, l)| a.0 + l.width).fold(f64::MIN, f64::max);
        let (x, w) = if self.width < 0 && self.indent == 0 { (0.0, widest) } else { (x0, (x1 - x0).max(0.0)) };
        Done { lines: lines.into_iter().map(|l| LayoutLine(Rc::new(l), looks.clone(), Rc::default())).collect(), at, x, w, h: top }
    }
}

/// Spaces at the end of a line that goes on take no room.
fn hang(runs: &mut [Piece]) {
    for p in runs.iter_mut().rev() {
        for c in p.clusters.iter_mut().rev() {
            if !c.space || p.kind != Kind::Text {
                return;
            }
            c.width = 0.0;
        }
    }
}

/// The space between letters is between them: none before the first letter of a line and after the last one.
fn trim_letters(runs: &mut [Piece]) {
    if runs.iter().all(|r| r.how.letters == 0.0) {
        return;
    }
    if let Some(p) = runs.first_mut().filter(|p| p.how.letters != 0.0) {
        let half = p.how.letters / 2.0;
        let rtl = p.rtl();
        if let Some(c) = p.clusters.first_mut().filter(|c| c.width != 0.0) {
            c.width -= half;
            if !rtl {
                Rc::make_mut(&mut p.marks)[c.marks.clone()].iter_mut().for_each(|m| m.x -= half);
            }
        }
    }
    if let Some(p) = runs.last_mut().filter(|p| p.how.letters != 0.0) {
        let half = p.how.letters / 2.0;
        let rtl = p.rtl();
        if let Some(c) = p.clusters.last_mut().filter(|c| c.width != 0.0) {
            c.width -= half;
            if rtl {
                Rc::make_mut(&mut p.marks)[c.marks.clone()].iter_mut().for_each(|m| m.x -= half);
            }
        }
    }
}

/// The edges of the letters as a reader sees them in a part of a text, without its start.
pub(crate) fn letters(t: &str) -> Vec<usize> {
    if t.is_ascii() {
        return (1..t.len()).collect();
    }
    GraphemeClusterSegmenter::new().segment_str(t).filter(|i| *i > 0 && *i < t.len()).collect()
}
