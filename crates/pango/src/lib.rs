//! The part of the interface of Pango that Voffice lays out text with, for Windows, in plain Rust. HarfRust (the port of
//! HarfBuzz) shapes the letters, Fontique finds the fonts, and the lines break as Pango breaks them. The names and the
//! meaning are those of the Rust binding of Pango, so that the layout code of Voffice is the same on Linux and on Windows.
//!
//! Lengths are in units of 1/1024 point, as in Pango at 72 dots an inch.

mod attrs;
mod fonts;
pub mod glib;
mod layout;
mod line;
mod shape;
mod spent;
#[cfg(windows)]
mod system;

pub use attrs::*;
pub use spent::spent;
pub use fonts::{add_font_data, add_font_file, families, font_with, has_family, Face, FontMetrics};
pub use layout::{Layout, LayoutIter};
pub use line::{Analysis, FontOf, GlyphItem, Item, LayoutLine, Part, XToIndex};

/// Units in a point.
pub const SCALE: i32 = 1024;

/// Traits of the Pango binding that the drawing code names.
pub mod prelude {
    pub use crate::line::FontExt;
}

/// Points to units.
pub(crate) fn units(v: f64) -> i32 {
    (v * f64::from(SCALE)).round().clamp(-2.0e9, 2.0e9) as i32
}
/// Units to points.
pub(crate) fn pts(v: i32) -> f64 {
    f64::from(v) / f64::from(SCALE)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WrapMode {
    #[default]
    Word,
    Char,
    WordChar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EllipsizeMode {
    #[default]
    None,
    /// Only for the labels of the screens; a layout cuts at the end.
    Middle,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    #[default]
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabAlign {
    #[default]
    Left,
    Right,
    Center,
    Decimal,
}

/// A box: x, y, width and height in units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rectangle {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

impl Rectangle {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Rectangle {
        Rectangle { x, y, width, height }
    }
    pub fn x(&self) -> i32 {
        self.x
    }
    pub fn y(&self) -> i32 {
        self.y
    }
    pub fn width(&self) -> i32 {
        self.width
    }
    pub fn height(&self) -> i32 {
        self.height
    }
}

/// Tab stops.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TabArray {
    pub(crate) stops: Vec<(TabAlign, i32, Option<char>)>,
}

impl TabArray {
    pub fn new(n: i32, _in_pixels: bool) -> TabArray {
        TabArray { stops: vec![(TabAlign::Left, 0, None); n.max(0) as usize] }
    }
    fn grow(&mut self, i: i32) -> Option<&mut (TabAlign, i32, Option<char>)> {
        let i = usize::try_from(i).ok()?;
        if self.stops.len() <= i {
            self.stops.resize(i + 1, (TabAlign::Left, 0, None));
        }
        self.stops.get_mut(i)
    }
    pub fn set_tab(&mut self, i: i32, align: TabAlign, at: i32) {
        if let Some(s) = self.grow(i) {
            (s.0, s.1) = (align, at);
        }
    }
    pub fn set_decimal_point(&mut self, i: i32, c: char) {
        if let Some(s) = self.grow(i) {
            s.2 = Some(c);
        }
    }
}

/// What all layouts share: here only the side where lines start.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub(crate) dir: std::rc::Rc<std::cell::Cell<Direction>>,
}

impl Context {
    pub fn set_base_dir(&self, d: Direction) {
        self.dir.set(d);
    }
    pub fn list_families(&self) -> Vec<FontFamily> {
        fonts::families().into_iter().map(FontFamily).collect()
    }
    /// The places of letters are never rounded here.
    pub fn set_round_glyph_positions(&self, _: bool) {}
}

pub struct FontFamily(String);
impl FontFamily {
    pub fn name(&self) -> &str {
        &self.0
    }
}
