//! Font descriptions, and the looks of parts of a text.

use crate::{units, Rectangle, SCALE};
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Weight {
    Light,
    #[default]
    Normal,
    Bold,
}

impl Weight {
    pub fn number(self) -> f32 {
        match self {
            Weight::Light => 300.0,
            Weight::Normal => 400.0,
            Weight::Bold => 700.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Style {
    #[default]
    Normal,
    Italic,
}

/// Which font: a list of families, the size, and how heavy and how lean.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct FontDescription {
    pub(crate) family: Rc<str>,
    pub(crate) size: i32,
    pub(crate) weight: Weight,
    pub(crate) style: Style,
}

impl FontDescription {
    pub fn new() -> FontDescription {
        FontDescription::default()
    }
    /// "Paper Mono 600 19": a family, a weight and a size in points.
    pub fn from_string(t: &str) -> FontDescription {
        let mut w: Vec<&str> = t.split_whitespace().collect();
        let mut d = FontDescription::new();
        if let Some(s) = w.last().and_then(|s| s.parse::<f64>().ok()) {
            d.set_size(units(s));
            w.pop();
        }
        match w.last().and_then(|s| s.parse::<u32>().ok()) {
            Some(n) => {
                d.set_weight(if n >= 600 { Weight::Bold } else { Weight::Normal });
                w.pop();
            }
            None if w.last() == Some(&"Bold") => {
                d.set_weight(Weight::Bold);
                w.pop();
            }
            None => {}
        }
        d.set_family(&w.join(" "));
        d
    }
    pub fn set_family(&mut self, f: &str) {
        self.family = f.into();
    }
    pub fn family(&self) -> Option<&str> {
        (!self.family.is_empty()).then_some(&*self.family)
    }
    pub fn set_size(&mut self, s: i32) {
        self.size = s;
    }
    /// A point is a dot here, so this is the same as [`FontDescription::set_size`].
    pub fn set_absolute_size(&mut self, s: f64) {
        self.size = units(s / f64::from(SCALE));
    }
    pub fn size(&self) -> i32 {
        self.size
    }
    pub fn set_weight(&mut self, w: Weight) {
        self.weight = w;
    }
    pub fn set_style(&mut self, s: Style) {
        self.style = s;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Underline {
    #[default]
    None,
    Single,
    Double,
    Low,
    Error,
    SingleLine,
    DoubleLine,
    ErrorLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Normal,
    SmallCaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransform {
    None,
    Uppercase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontScale {
    Superscript,
    Subscript,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaselineShift {
    Superscript,
    Subscript,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum What {
    Font(FontDescription),
    Fore([u16; 3]),
    Back([u16; 3]),
    Alpha(u16),
    Underline(Underline),
    Strike(bool),
    Rise(i32),
    Letters(i32),
    Caps(Variant),
    Transform(TextTransform),
    Scale(FontScale),
    Shift(BaselineShift),
    LineHeight(i32),
    Hyphens,
    Breaks(bool),
    Features(Rc<str>),
    Shape(Rectangle),
    /// Only for the labels of the screens.
    Grow(f64),
    Family(Rc<str>),
    Weight(Weight),
    Slant(Style),
}

/// The look of a part of a text. Places are bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) what: What,
}

impl Attribute {
    fn all(what: What) -> Attribute {
        Attribute { from: 0, to: u32::MAX, what }
    }
    pub fn set_start_index(&mut self, i: u32) {
        self.from = i;
    }
    pub fn set_end_index(&mut self, i: u32) {
        self.to = i;
    }
    pub fn start_index(&self) -> u32 {
        self.from
    }
    pub fn end_index(&self) -> u32 {
        self.to
    }
}

macro_rules! kinds {
    ($($name:ident)*) => {$(
        #[derive(Debug, Clone)]
        pub struct $name(Attribute);
        impl From<$name> for Attribute {
            fn from(a: $name) -> Attribute {
                a.0
            }
        }
        impl std::ops::Deref for $name {
            type Target = Attribute;
            fn deref(&self) -> &Attribute {
                &self.0
            }
        }
        impl std::ops::DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Attribute {
                &mut self.0
            }
        }
    )*};
}
kinds!(AttrInt AttrColor AttrFontDesc AttrShape AttrFontFeatures AttrFloat AttrString);

impl AttrInt {
    fn of(w: What) -> AttrInt {
        AttrInt(Attribute::all(w))
    }
    pub fn new_weight(w: Weight) -> AttrInt {
        AttrInt::of(What::Weight(w))
    }
    pub fn new_style(s: Style) -> AttrInt {
        AttrInt::of(What::Slant(s))
    }
    pub fn new_underline(u: Underline) -> AttrInt {
        AttrInt::of(What::Underline(u))
    }
    pub fn new_strikethrough(on: bool) -> AttrInt {
        AttrInt::of(What::Strike(on))
    }
    pub fn new_rise(r: i32) -> AttrInt {
        AttrInt::of(What::Rise(r))
    }
    pub fn new_letter_spacing(s: i32) -> AttrInt {
        AttrInt::of(What::Letters(s))
    }
    pub fn new_variant(v: Variant) -> AttrInt {
        AttrInt::of(What::Caps(v))
    }
    pub fn new_text_transform(t: TextTransform) -> AttrInt {
        AttrInt::of(What::Transform(t))
    }
    pub fn new_font_scale(s: FontScale) -> AttrInt {
        AttrInt::of(What::Scale(s))
    }
    pub fn new_baseline_shift(s: BaselineShift) -> AttrInt {
        AttrInt::of(What::Shift(s))
    }
    pub fn new_line_height_absolute(h: i32) -> AttrInt {
        AttrInt::of(What::LineHeight(h))
    }
    pub fn new_insert_hyphens(_: bool) -> AttrInt {
        AttrInt::of(What::Hyphens)
    }
    pub fn new_allow_breaks(on: bool) -> AttrInt {
        AttrInt::of(What::Breaks(on))
    }
    pub fn new_foreground_alpha(a: u16) -> AttrInt {
        AttrInt::of(What::Alpha(a))
    }
}

impl AttrColor {
    pub fn new_foreground(r: u16, g: u16, b: u16) -> AttrColor {
        AttrColor(Attribute::all(What::Fore([r, g, b])))
    }
    pub fn new_background(r: u16, g: u16, b: u16) -> AttrColor {
        AttrColor(Attribute::all(What::Back([r, g, b])))
    }
}

impl AttrFontDesc {
    pub fn new(d: &FontDescription) -> AttrFontDesc {
        AttrFontDesc(Attribute::all(What::Font(d.clone())))
    }
}

impl AttrShape {
    pub fn new(_ink: &Rectangle, logical: &Rectangle) -> AttrShape {
        AttrShape(Attribute::all(What::Shape(*logical)))
    }
}

impl AttrFloat {
    pub fn new_scale(k: f64) -> AttrFloat {
        AttrFloat(Attribute::all(What::Grow(k)))
    }
}

impl AttrString {
    pub fn new_family(n: &str) -> AttrString {
        AttrString(Attribute::all(What::Family(n.into())))
    }
}

impl AttrFontFeatures {
    pub fn new(f: &str) -> AttrFontFeatures {
        AttrFontFeatures(Attribute::all(What::Features(f.into())))
    }
}

/// Attributes in the order of their starts. Its clones are the same list, as in Pango.
#[derive(Debug, Clone, Default)]
pub struct AttrList(pub(crate) Rc<RefCell<Vec<Attribute>>>);

impl AttrList {
    pub fn new() -> AttrList {
        AttrList::default()
    }
    /// Of two attributes of one kind, the one that starts later counts; with the same start, the one that came later.
    pub fn insert(&self, a: impl Into<Attribute>) {
        let a = a.into();
        let mut l = self.0.borrow_mut();
        let i = l.partition_point(|q| q.from <= a.from);
        l.insert(i, a);
    }
    /// Whether the whole text is bold and slanted, and its colour, for a label.
    pub fn letters(&self) -> (bool, bool, Option<[u16; 3]>) {
        let l = self.0.borrow();
        let ink = l.iter().find_map(|a| if let What::Fore(c) = a.what { Some(c) } else { None });
        (l.iter().any(|a| a.what == What::Weight(Weight::Bold)), l.iter().any(|a| a.what == What::Slant(Style::Italic)), ink)
    }
    /// The scale and the family that the whole text has, for a label.
    pub fn whole(&self) -> (Option<f64>, Option<String>) {
        let l = self.0.borrow();
        let scale = l.iter().find_map(|a| if let What::Grow(k) = a.what { Some(k) } else { None });
        let family = l.iter().find_map(|a| if let What::Family(n) = &a.what { Some(n.to_string()) } else { None });
        (scale, family)
    }
    pub fn attributes(&self) -> Vec<Attribute> {
        self.0.borrow().clone()
    }
}

/// All attributes of one stretch together.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub desc: FontDescription,
    pub fore: Option<[u16; 3]>,
    pub back: Option<[u16; 3]>,
    pub alpha: Option<u16>,
    pub under: Underline,
    pub strike: bool,
    pub rise: i32,
    pub letters: i32,
    pub small_caps: bool,
    pub upper: bool,
    pub scale: Option<FontScale>,
    pub shift: Option<BaselineShift>,
    pub line_height: Option<i32>,
    pub breaks: bool,
    pub features: Option<Rc<str>>,
    pub shape: Option<Rectangle>,
}

impl Look {
    pub fn plain(desc: &FontDescription) -> Look {
        Look {
            desc: desc.clone(),
            fore: None,
            back: None,
            alpha: None,
            under: Underline::None,
            strike: false,
            rise: 0,
            letters: 0,
            small_caps: false,
            upper: false,
            scale: None,
            shift: None,
            line_height: None,
            breaks: true,
            features: None,
            shape: None,
        }
    }

    fn put(&mut self, w: &What) {
        match w {
            What::Font(d) => self.desc = d.clone(),
            What::Weight(w) => self.desc.set_weight(*w),
            What::Slant(s) => self.desc.set_style(*s),
            What::Fore(c) => self.fore = Some(*c),
            What::Back(c) => self.back = Some(*c),
            What::Alpha(a) => self.alpha = Some(*a),
            What::Underline(u) => self.under = *u,
            What::Strike(s) => self.strike = *s,
            What::Rise(r) => self.rise = *r,
            What::Letters(l) => self.letters = *l,
            What::Caps(v) => self.small_caps = *v == Variant::SmallCaps,
            What::Transform(t) => self.upper = *t == TextTransform::Uppercase,
            What::Scale(s) => self.scale = Some(*s),
            What::Shift(s) => self.shift = Some(*s),
            What::LineHeight(h) => self.line_height = Some(*h),
            What::Hyphens | What::Grow(_) | What::Family(_) => {}
            What::Breaks(b) => self.breaks = *b,
            What::Features(f) => self.features = Some(f.clone()),
            What::Shape(r) => self.shape = Some(*r),
        }
    }

    /// Whether letters with these two looks can be shaped together.
    pub fn shapes_like(&self, o: &Look) -> bool {
        self.desc == o.desc
            && self.rise == o.rise
            && self.letters == o.letters
            && self.small_caps == o.small_caps
            && self.upper == o.upper
            && self.scale == o.scale
            && self.shift == o.shift
            && self.line_height == o.line_height
            && self.features == o.features
            && self.shape.is_none()
            && o.shape.is_none()
    }
}

/// The looks of a text of `len` bytes, each with its first byte. There is always at least one.
pub(crate) fn looks(base: &FontDescription, attrs: Option<&AttrList>, len: usize) -> Vec<(usize, Look)> {
    let Some(list) = attrs else { return vec![(0, Look::plain(base))] };
    let list = list.0.borrow();
    let mut cuts: Vec<usize> = vec![0];
    for a in list.iter().filter(|a| a.from < a.to) {
        cuts.extend([a.from as usize, a.to as usize].into_iter().filter(|c| *c < len));
    }
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<(usize, Look)> = Vec::with_capacity(cuts.len());
    for c in cuts {
        let mut l = Look::plain(base);
        list.iter().filter(|a| a.from as usize <= c && c < a.to as usize).for_each(|a| l.put(&a.what));
        // An object is one of its own, even beside one of the same size.
        if out.last().is_none_or(|(_, q)| *q != l || l.shape.is_some()) {
            out.push((c, l));
        }
    }
    out
}
