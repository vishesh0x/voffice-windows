use crate::{ImageSurface, Matrix, Stop};
use std::cell::RefCell;
use std::ops::Deref;
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Extend {
    None,
    Pad,
    Repeat,
    Reflect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Filter {
    Good,
    Nearest,
}

pub(crate) enum Kind {
    Solid([f32; 4]),
    Linear((f64, f64), (f64, f64)),
    Radial((f64, f64, f64), (f64, f64, f64)),
    Image(ImageSurface),
}

pub(crate) struct Data {
    pub kind: Kind,
    pub stops: Vec<Stop>,
    pub matrix: Matrix,
    pub extend: Extend,
    pub filter: Filter,
}

/// A source of colour. Its clones are the same source, as in Cairo.
#[derive(Clone)]
pub struct Pattern(pub(crate) Rc<RefCell<Data>>);

impl Pattern {
    fn of(kind: Kind, extend: Extend) -> Pattern {
        Pattern(Rc::new(RefCell::new(Data { kind, stops: Vec::new(), matrix: Matrix::identity(), extend, filter: Filter::Good })))
    }
    pub(crate) fn solid(r: f64, g: f64, b: f64, a: f64) -> Pattern {
        Pattern::of(Kind::Solid([r, g, b, a].map(|v| v.clamp(0.0, 1.0) as f32)), Extend::Pad)
    }
    pub fn set_matrix(&self, m: Matrix) {
        self.0.borrow_mut().matrix = m;
    }
    pub fn set_extend(&self, e: Extend) {
        self.0.borrow_mut().extend = e;
    }
    pub fn set_filter(&self, f: Filter) {
        self.0.borrow_mut().filter = f;
    }
}

impl AsRef<Pattern> for Pattern {
    fn as_ref(&self) -> &Pattern {
        self
    }
}

#[derive(Clone)]
pub struct Gradient(Pattern);

impl Gradient {
    pub fn add_color_stop_rgba(&self, at: f64, r: f64, g: f64, b: f64, a: f64) {
        let s = Stop { at: at.clamp(0.0, 1.0) as f32, color: [r, g, b, a].map(|v| v.clamp(0.0, 1.0) as f32) };
        let mut d = self.0 .0.borrow_mut();
        // The stops stay in order; equal ones in the order of the calls.
        let i = d.stops.partition_point(|q| q.at <= s.at);
        d.stops.insert(i, s);
    }
}

macro_rules! kind {
    ($name:ident, $inner:ty) => {
        #[derive(Clone)]
        pub struct $name($inner);
        impl Deref for $name {
            type Target = $inner;
            fn deref(&self) -> &$inner {
                &self.0
            }
        }
        impl AsRef<Pattern> for $name {
            fn as_ref(&self) -> &Pattern {
                self.0.as_ref()
            }
        }
    };
}

impl Deref for Gradient {
    type Target = Pattern;
    fn deref(&self) -> &Pattern {
        &self.0
    }
}
impl AsRef<Pattern> for Gradient {
    fn as_ref(&self) -> &Pattern {
        &self.0
    }
}

kind!(LinearGradient, Gradient);
kind!(RadialGradient, Gradient);
kind!(SurfacePattern, Pattern);

impl LinearGradient {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> LinearGradient {
        LinearGradient(Gradient(Pattern::of(Kind::Linear((x0, y0), (x1, y1)), Extend::Pad)))
    }
}

impl RadialGradient {
    pub fn new(x0: f64, y0: f64, r0: f64, x1: f64, y1: f64, r1: f64) -> RadialGradient {
        RadialGradient(Gradient(Pattern::of(Kind::Radial((x0, y0, r0), (x1, y1, r1)), Extend::Pad)))
    }
}

impl SurfacePattern {
    pub fn create(s: impl AsRef<ImageSurface>) -> SurfacePattern {
        SurfacePattern(Pattern::of(Kind::Image(s.as_ref().clone()), Extend::None))
    }
}
