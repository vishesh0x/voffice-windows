//! What a drawing is made of, as plain data. All places are in the space of the scene unless a name says something else.

use crate::{Extend, Filter, ImageSurface, LineCap, LineJoin, Matrix};
use std::rc::Rc;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Curve(f64, f64, f64, f64, f64, f64),
    Close,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Path(pub Vec<Seg>);

impl Path {
    pub fn moved(&self, m: &Matrix) -> Path {
        let p = |x, y| m.point(x, y);
        Path(
            self.0
                .iter()
                .map(|s| match *s {
                    Seg::Move(x, y) => {
                        let q = p(x, y);
                        Seg::Move(q.0, q.1)
                    }
                    Seg::Line(x, y) => {
                        let q = p(x, y);
                        Seg::Line(q.0, q.1)
                    }
                    Seg::Curve(a, b, c, d, x, y) => {
                        let (q, r, s) = (p(a, b), p(c, d), p(x, y));
                        Seg::Curve(q.0, q.1, r.0, r.1, s.0, s.1)
                    }
                    Seg::Close => Seg::Close,
                })
                .collect(),
        )
    }

    /// The box around the path: x0, y0, x1, y1. A move at the end counts for nothing.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let mut b: Option<(f64, f64, f64, f64)> = None;
        let mut add = |x: f64, y: f64| b = Some(b.map_or((x, y, x, y), |b| (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y))));
        let mut from = None;
        for s in &self.0 {
            match *s {
                Seg::Move(x, y) => from = Some((x, y)),
                Seg::Line(x, y) => {
                    from.take().iter().for_each(|q| add(q.0, q.1));
                    add(x, y);
                }
                Seg::Curve(a, c, d, e, x, y) => {
                    from.take().iter().for_each(|q| add(q.0, q.1));
                    add(a, c);
                    add(d, e);
                    add(x, y);
                }
                Seg::Close => {}
            }
        }
        b
    }

    pub fn has_area(&self) -> bool {
        self.0.iter().any(|s| matches!(s, Seg::Line(..) | Seg::Curve(..)))
    }

    /// The rectangle that this path is, when it is one with straight sides: x0, y0, x1, y1.
    pub fn as_rect(&self) -> Option<(f64, f64, f64, f64)> {
        let mut s = &self.0[..];
        if let [rest @ .., Seg::Move(..)] = s {
            s = rest;
        }
        let [Seg::Move(ax, ay), Seg::Line(bx, by), Seg::Line(cx, cy), Seg::Line(dx, dy), Seg::Close] = *s else { return None };
        let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let flat = near(ay, by) && near(bx, cx) && near(cy, dy) && near(dx, ax);
        let up = near(ax, bx) && near(by, cy) && near(cx, dx) && near(dy, ay);
        (flat || up).then(|| (ax.min(cx), ay.min(cy), ax.max(cx), ay.max(cy)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub at: f32,
    /// Red, green, blue, alpha.
    pub color: [f32; 4],
}

#[derive(Debug, Clone)]
pub enum Paint {
    Solid([f32; 4]),
    /// `m` goes from the space of the gradient or the picture to the space of the scene.
    Linear { from: (f64, f64), to: (f64, f64), stops: Vec<Stop>, extend: Extend, m: Matrix },
    /// Two circles: x, y, radius.
    Radial { from: (f64, f64, f64), to: (f64, f64, f64), stops: Vec<Stop>, extend: Extend, m: Matrix },
    Image { image: ImageSurface, extend: Extend, filter: Filter, m: Matrix },
}

impl Paint {
    fn moved(&self, by: &Matrix) -> Paint {
        let mut p = self.clone();
        match &mut p {
            Paint::Solid(_) => {}
            Paint::Linear { m, .. } | Paint::Radial { m, .. } | Paint::Image { m, .. } => *m = Matrix::multiply(m, by),
        }
        p
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pen {
    pub width: f64,
    pub dash: Vec<f64>,
    pub dash_at: f64,
    pub cap: LineCap,
    pub join: LineJoin,
    pub miter: f64,
}

/// A font file and how to use it.
#[derive(Clone)]
pub struct Font {
    /// The same number means the same font with the same settings.
    pub id: u64,
    pub data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    /// Which font of a collection file.
    pub index: u32,
    /// The settings of a variable font.
    pub axes: Vec<([u8; 4], f32)>,
    /// Make the letters thicker, because the family has no bold font.
    pub embolden: bool,
    /// Lean the letters, because the family has no italic font.
    pub lean: bool,
}

impl Font {
    pub(crate) fn location(&self, f: &skrifa::FontRef<'_>) -> skrifa::instance::Location {
        use skrifa::MetadataProvider;
        f.axes().location(self.axes.iter().map(|(t, v)| (skrifa::Tag::new(t), *v)))
    }
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Font {}", self.id)
    }
}

/// How far a letter leans: x for each y. The value that Cairo and DirectWrite use is about this one.
pub const LEAN: f64 = 0.2;
/// How much thicker a letter gets, as a share of its size.
pub const BOLDER: f64 = 1.0 / 32.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    pub id: u32,
    /// The place of its origin, from the start of the run on the baseline; y goes down.
    pub x: f32,
    pub y: f32,
    pub advance: f32,
    /// The bytes of the text of the run that it shows.
    pub from: u32,
    pub to: u32,
}

/// Letters of one font and one size.
#[derive(Debug, Clone)]
pub struct GlyphRun {
    pub font: Rc<Font>,
    pub size: f32,
    pub glyphs: Vec<Glyph>,
    pub text: Rc<str>,
}

#[derive(Debug, Clone)]
pub enum Op {
    Fill { path: Path, even_odd: bool, paint: Paint, alpha: f64 },
    /// The path is in the space of the pen; `m` goes from there to the space of the scene.
    Stroke { path: Path, m: Matrix, pen: Pen, paint: Paint },
    /// Paints all that the clip lets through.
    Paint { paint: Paint, alpha: f64 },
    Clip { path: Path, even_odd: bool },
    Unclip(usize),
    /// `m` goes from the space of the run to the space of the scene.
    Glyphs { run: Rc<GlyphRun>, m: Matrix, paint: Paint },
    EndPage,
    /// What comes until the end of the layer is one picture that shows through.
    Layer(f64),
    EndLayer,
}

impl Op {
    pub fn moved(&self, by: &Matrix) -> Op {
        match self {
            Op::Fill { path, even_odd, paint, alpha } => Op::Fill { path: path.moved(by), even_odd: *even_odd, paint: paint.moved(by), alpha: *alpha },
            Op::Stroke { path, m, pen, paint } => Op::Stroke { path: path.clone(), m: Matrix::multiply(m, by), pen: pen.clone(), paint: paint.moved(by) },
            Op::Paint { paint, alpha } => Op::Paint { paint: paint.moved(by), alpha: *alpha },
            Op::Clip { path, even_odd } => Op::Clip { path: path.moved(by), even_odd: *even_odd },
            Op::Unclip(n) => Op::Unclip(*n),
            Op::Glyphs { run, m, paint } => Op::Glyphs { run: run.clone(), m: Matrix::multiply(m, by), paint: paint.moved(by) },
            Op::EndPage => Op::EndPage,
            Op::Layer(a) => Op::Layer(*a),
            Op::EndLayer => Op::EndLayer,
        }
    }
}

/// A drawing.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub ops: Vec<Op>,
}
