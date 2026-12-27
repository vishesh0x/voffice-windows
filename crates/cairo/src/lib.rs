//! The part of the interface of Cairo that Voffice draws with, for Windows. The calls record a [`Scene`]: plain data that
//! Direct2D shows on the screen, that [`raster`] turns into pixels, and that [`pdf`] writes to a file. The names and the
//! meaning are those of cairo-rs, so that the drawing code of Voffice is the same on Linux and on Windows.

pub mod color;
mod matrix;
mod pattern;
pub mod pdf;
pub mod raster;
mod scene;
mod surface;

pub use matrix::Matrix;
pub use pattern::{Extend, Filter, Gradient, LinearGradient, Pattern, RadialGradient, SurfacePattern};
pub use pdf::{PdfMetadata, PdfSurface};
pub use scene::{Font, Glyph, GlyphRun, Op, Paint, Path, Pen, Scene, Seg, Stop};
pub use surface::{Format, ImageSurface, ImageSurfaceData};

use pattern::Kind;
use std::cell::RefCell;
use std::rc::Rc;

/// What can go wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidSize,
    InvalidMatrix,
    WriteError,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::InvalidSize => "a size is not valid",
            Error::InvalidMatrix => "a place is not valid",
            Error::WriteError => "the file cannot be written",
        })
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FillRule {
    #[default]
    Winding,
    EvenOdd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintStyle {
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintMetrics {
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Antialias {
    Gray,
}

/// Text always has no hinting and grey edges here, so these options only keep the interface.
#[derive(Debug, Clone, Copy)]
pub struct FontOptions;

impl FontOptions {
    pub fn new() -> Result<FontOptions, Error> {
        Ok(FontOptions)
    }
    pub fn set_hint_style(&mut self, _: HintStyle) {}
    pub fn set_hint_metrics(&mut self, _: HintMetrics) {}
    pub fn set_antialias(&mut self, _: Antialias) {}
}

/// Where a context records its scene.
pub trait Target {
    fn scene(&self) -> Rc<RefCell<Scene>>;
}

#[derive(Clone)]
struct State {
    ctm: Matrix,
    source: Pattern,
    /// The matrix when the source was set: the source keeps its place when the matrix changes later.
    source_ctm: Matrix,
    width: f64,
    dash: Vec<f64>,
    dash_at: f64,
    cap: LineCap,
    join: LineJoin,
    miter: f64,
    rule: FillRule,
    /// Clips that this state added.
    clips: usize,
}

struct Inner {
    scene: Rc<RefCell<Scene>>,
    state: State,
    stack: Vec<State>,
    /// The path, in the space of the scene.
    path: Path,
    start: Option<(f64, f64)>,
    now: Option<(f64, f64)>,
    failed: Option<Error>,
    /// The open groups, and the one that ended last: the places of their starts.
    groups: Vec<usize>,
    group: Option<usize>,
}

/// Records drawing calls.
#[derive(Clone)]
pub struct Context(Rc<RefCell<Inner>>);

impl Context {
    pub fn new(target: &impl Target) -> Result<Context, Error> {
        Ok(Context::on(target.scene()))
    }

    /// A context whose scene the caller takes with [`Context::take`].
    pub fn recording() -> Context {
        Context::on(Rc::default())
    }

    fn on(scene: Rc<RefCell<Scene>>) -> Context {
        let state = State {
            ctm: Matrix::identity(),
            source: Pattern::solid(0.0, 0.0, 0.0, 1.0),
            source_ctm: Matrix::identity(),
            width: 2.0,
            dash: Vec::new(),
            dash_at: 0.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter: 10.0,
            rule: FillRule::Winding,
            clips: 0,
        };
        Context(Rc::new(RefCell::new(Inner { scene, state, stack: Vec::new(), path: Path::default(), start: None, now: None, failed: None, groups: Vec::new(), group: None })))
    }

    /// The scene until now. The context goes on with an empty one.
    pub fn take(&self) -> Scene {
        let i = self.0.borrow();
        let s = std::mem::take(&mut *i.scene.borrow_mut());
        s
    }

    /// The scene until now, for a caller that puts something between it and the rest. The context goes on with the same clips.
    pub fn cut(&self) -> Scene {
        let i = self.0.borrow();
        let mut s = i.scene.borrow_mut();
        let mut open: Vec<Op> = Vec::new();
        for o in &s.ops {
            match o {
                Op::Clip { .. } => open.push(o.clone()),
                Op::Unclip(n) => open.truncate(open.len().saturating_sub(*n)),
                _ => {}
            }
        }
        let n = open.len();
        let mut out = std::mem::replace(&mut *s, Scene { ops: open });
        if n > 0 {
            out.ops.push(Op::Unclip(n));
        }
        out
    }

    pub fn status(&self) -> Result<(), Error> {
        self.0.borrow().failed.map_or(Ok(()), Err)
    }

    fn op(&self, op: Op) {
        self.0.borrow().scene.borrow_mut().ops.push(op);
    }

    // ---------------------------------------------------------------- state

    pub fn save(&self) -> Result<(), Error> {
        let mut i = self.0.borrow_mut();
        let mut kept = i.state.clone();
        std::mem::swap(&mut kept, &mut i.state);
        i.state.clips = 0;
        i.stack.push(kept);
        Ok(())
    }

    pub fn restore(&self) -> Result<(), Error> {
        let n = {
            let mut i = self.0.borrow_mut();
            let Some(s) = i.stack.pop() else { return Ok(()) };
            std::mem::replace(&mut i.state, s).clips
        };
        if n > 0 {
            self.op(Op::Unclip(n));
        }
        Ok(())
    }

    pub fn matrix(&self) -> Matrix {
        self.0.borrow().state.ctm
    }

    pub fn set_matrix(&self, m: Matrix) {
        self.0.borrow_mut().state.ctm = m;
    }

    /// Puts a change of space before the present one.
    pub fn transform(&self, m: Matrix) {
        let mut i = self.0.borrow_mut();
        i.state.ctm = Matrix::multiply(&m, &i.state.ctm);
    }

    pub fn translate(&self, x: f64, y: f64) {
        self.transform(Matrix::new(1.0, 0.0, 0.0, 1.0, x, y));
    }

    pub fn scale(&self, x: f64, y: f64) {
        self.transform(Matrix::new(x, 0.0, 0.0, y, 0.0, 0.0));
    }

    pub fn rotate(&self, a: f64) {
        let (s, c) = a.sin_cos();
        self.transform(Matrix::new(c, s, -s, c, 0.0, 0.0));
    }

    pub fn set_line_width(&self, w: f64) {
        self.0.borrow_mut().state.width = w;
    }

    pub fn set_line_cap(&self, c: LineCap) {
        self.0.borrow_mut().state.cap = c;
    }

    pub fn set_line_join(&self, j: LineJoin) {
        self.0.borrow_mut().state.join = j;
    }

    pub fn set_dash(&self, d: &[f64], at: f64) {
        let mut i = self.0.borrow_mut();
        i.state.dash = if d.iter().sum::<f64>() > 0.0 && d.iter().all(|v| *v >= 0.0) { d.to_vec() } else { Vec::new() };
        i.state.dash_at = at;
    }

    pub fn set_fill_rule(&self, r: FillRule) {
        self.0.borrow_mut().state.rule = r;
    }

    // ---------------------------------------------------------------- source

    pub fn set_source_rgb(&self, r: f64, g: f64, b: f64) {
        self.set_source_rgba(r, g, b, 1.0);
    }

    pub fn set_source_rgba(&self, r: f64, g: f64, b: f64, a: f64) {
        let mut i = self.0.borrow_mut();
        i.state.source = Pattern::solid(r, g, b, a);
        i.state.source_ctm = i.state.ctm;
    }

    pub fn set_source(&self, p: impl AsRef<Pattern>) -> Result<(), Error> {
        let mut i = self.0.borrow_mut();
        i.state.source = p.as_ref().clone();
        i.state.source_ctm = i.state.ctm;
        Ok(())
    }

    pub fn set_source_surface(&self, s: impl AsRef<ImageSurface>, x: f64, y: f64) -> Result<(), Error> {
        let p = SurfacePattern::create(s.as_ref());
        p.set_matrix(Matrix::new(1.0, 0.0, 0.0, 1.0, -x, -y));
        self.set_source(&p)
    }

    pub fn source(&self) -> Pattern {
        self.0.borrow().state.source.clone()
    }

    fn paint_of(&self) -> Option<Paint> {
        let i = self.0.borrow();
        let p = i.state.source.0.borrow();
        // The matrix of a pattern goes from the user's space to the space of the pattern.
        let place = || p.matrix.inverted().map(|m| Matrix::multiply(&m, &i.state.source_ctm));
        Some(match &p.kind {
            Kind::Solid(c) => Paint::Solid(*c),
            Kind::Linear(a, b) => Paint::Linear { from: *a, to: *b, stops: p.stops.clone(), extend: p.extend, m: place()? },
            Kind::Radial(a, b) => Paint::Radial { from: *a, to: *b, stops: p.stops.clone(), extend: p.extend, m: place()? },
            Kind::Image(s) => Paint::Image { image: s.clone(), extend: p.extend, filter: p.filter, m: place()? },
        })
    }

    // ---------------------------------------------------------------- path

    pub fn new_path(&self) {
        let mut i = self.0.borrow_mut();
        i.path = Path::default();
        (i.start, i.now) = (None, None);
    }

    pub fn new_sub_path(&self) {
        let mut i = self.0.borrow_mut();
        (i.start, i.now) = (None, None);
    }

    pub fn current_point(&self) -> Option<(f64, f64)> {
        self.0.borrow().now
    }

    pub fn move_to(&self, x: f64, y: f64) {
        let mut i = self.0.borrow_mut();
        let p = i.state.ctm.point(x, y);
        // Of two moves in a row only the last one counts.
        if matches!(i.path.0.last(), Some(Seg::Move(..))) {
            i.path.0.pop();
        }
        i.path.0.push(Seg::Move(p.0, p.1));
        (i.start, i.now) = (Some((x, y)), Some((x, y)));
    }

    pub fn line_to(&self, x: f64, y: f64) {
        if self.current_point().is_none() {
            return self.move_to(x, y);
        }
        let mut i = self.0.borrow_mut();
        let p = i.state.ctm.point(x, y);
        i.path.0.push(Seg::Line(p.0, p.1));
        i.now = Some((x, y));
    }

    pub fn curve_to(&self, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64) {
        if self.current_point().is_none() {
            self.move_to(x1, y1);
        }
        let mut i = self.0.borrow_mut();
        let m = i.state.ctm;
        let (a, b, p) = (m.point(x1, y1), m.point(x2, y2), m.point(x, y));
        i.path.0.push(Seg::Curve(a.0, a.1, b.0, b.1, p.0, p.1));
        i.now = Some((x, y));
    }

    pub fn close_path(&self) {
        let mut i = self.0.borrow_mut();
        if i.now.is_none() {
            return;
        }
        i.path.0.push(Seg::Close);
        // The next line starts where the closed part started.
        i.now = i.start;
        if let Some((x, y)) = i.start {
            let p = i.state.ctm.point(x, y);
            i.path.0.push(Seg::Move(p.0, p.1));
        }
    }

    pub fn rectangle(&self, x: f64, y: f64, w: f64, h: f64) {
        self.move_to(x, y);
        self.line_to(x + w, y);
        self.line_to(x + w, y + h);
        self.line_to(x, y + h);
        self.close_path();
    }

    fn arc_part(&self, x: f64, y: f64, r: f64, a: f64, b: f64) {
        if self.current_point().is_some() {
            self.line_to(x + r * a.cos(), y + r * a.sin());
        } else {
            self.move_to(x + r * a.cos(), y + r * a.sin());
        }
        let n = ((b - a).abs() / (std::f64::consts::FRAC_PI_4)).ceil().clamp(1.0, 4096.0) as usize;
        let step = (b - a) / n as f64;
        let k = 4.0 / 3.0 * (step / 4.0).tan();
        for i in 0..n {
            let (p, q) = (a + step * i as f64, a + step * (i + 1) as f64);
            let ((ps, pc), (qs, qc)) = (p.sin_cos(), q.sin_cos());
            self.curve_to(x + r * (pc - k * ps), y + r * (ps + k * pc), x + r * (qc + k * qs), y + r * (qs - k * qc), x + r * qc, y + r * qs);
        }
    }

    pub fn arc(&self, x: f64, y: f64, r: f64, a: f64, mut b: f64) {
        if ![x, y, r, a, b].iter().all(|v| v.is_finite()) {
            return;
        }
        while b < a {
            b += 2.0 * std::f64::consts::PI;
        }
        self.arc_part(x, y, r, a, b);
    }

    pub fn arc_negative(&self, x: f64, y: f64, r: f64, a: f64, mut b: f64) {
        if ![x, y, r, a, b].iter().all(|v| v.is_finite()) {
            return;
        }
        while b > a {
            b -= 2.0 * std::f64::consts::PI;
        }
        self.arc_part(x, y, r, a, b);
    }

    /// The box around the path in the user's space: x0, y0, x1, y1.
    pub fn fill_extents(&self) -> Result<(f64, f64, f64, f64), Error> {
        let i = self.0.borrow();
        let back = i.state.ctm.inverted().ok_or(Error::InvalidMatrix)?;
        Ok(i.path.moved(&back).bounds().unwrap_or_default())
    }

    // ---------------------------------------------------------------- drawing

    pub fn fill_preserve(&self) -> Result<(), Error> {
        let Some(paint) = self.paint_of() else { return Ok(()) };
        let (path, even_odd) = {
            let i = self.0.borrow();
            (i.path.clone(), i.state.rule == FillRule::EvenOdd)
        };
        if path.has_area() {
            self.op(Op::Fill { path, even_odd, paint, alpha: 1.0 });
        }
        Ok(())
    }

    pub fn fill(&self) -> Result<(), Error> {
        self.fill_preserve()?;
        self.new_path();
        Ok(())
    }

    pub fn stroke_preserve(&self) -> Result<(), Error> {
        let Some(paint) = self.paint_of() else { return Ok(()) };
        let op = {
            let i = self.0.borrow();
            let s = &i.state;
            // The pen has the shape of the present space, so the path goes back to it.
            let Some(back) = s.ctm.inverted() else { return Ok(()) };
            let pen = Pen { width: s.width, dash: s.dash.clone(), dash_at: s.dash_at, cap: s.cap, join: s.join, miter: s.miter };
            Op::Stroke { path: i.path.moved(&back), m: s.ctm, pen, paint }
        };
        self.op(op);
        Ok(())
    }

    pub fn stroke(&self) -> Result<(), Error> {
        self.stroke_preserve()?;
        self.new_path();
        Ok(())
    }

    pub fn paint(&self) -> Result<(), Error> {
        self.paint_with_alpha(1.0)
    }

    pub fn begin_layer(&self, alpha: f64) {
        self.op(Op::Layer(alpha));
    }
    pub fn end_layer(&self) {
        self.op(Op::EndLayer);
    }
    /// The start of a group. The paint after its end says how much of it shows.
    pub fn push_group(&self) {
        let _ = self.save();
        let at = self.0.borrow().scene.borrow().ops.len();
        self.0.borrow_mut().groups.push(at);
        self.op(Op::Layer(1.0));
    }
    pub fn pop_group_to_source(&self) -> Result<(), Error> {
        self.op(Op::EndLayer);
        self.restore()?;
        let mut i = self.0.borrow_mut();
        i.group = i.groups.pop();
        Ok(())
    }
    pub fn paint_with_alpha(&self, alpha: f64) -> Result<(), Error> {
        let group = self.0.borrow_mut().group.take();
        if let Some(at) = group {
            if let Some(Op::Layer(a)) = self.0.borrow().scene.borrow_mut().ops.get_mut(at) {
                *a = alpha;
            }
            return Ok(());
        }
        if let Some(paint) = self.paint_of() {
            self.op(Op::Paint { paint, alpha });
        }
        Ok(())
    }

    pub fn clip_preserve(&self) {
        let (path, even_odd) = {
            let mut i = self.0.borrow_mut();
            i.state.clips += 1;
            (i.path.clone(), i.state.rule == FillRule::EvenOdd)
        };
        self.op(Op::Clip { path, even_odd });
    }

    pub fn clip(&self) {
        self.clip_preserve();
        self.new_path();
    }

    /// Shows letters. Their places are in the user's space.
    pub fn show_run(&self, run: Rc<GlyphRun>, x: f64, y: f64) {
        if let Some(paint) = self.paint_of() {
            let m = Matrix::multiply(&Matrix::new(1.0, 0.0, 0.0, 1.0, x, y), &self.matrix());
            self.op(Op::Glyphs { run, m, paint });
        }
    }

    /// Adds a whole scene, moved as the present matrix says.
    pub fn show_scene(&self, s: &Scene) {
        let m = self.matrix();
        for op in &s.ops {
            self.op(op.moved(&m));
        }
    }

    /// Only a PDF has pages.
    pub fn show_page(&self) -> Result<(), Error> {
        self.op(Op::EndPage);
        Ok(())
    }
}
