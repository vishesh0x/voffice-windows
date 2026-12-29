//! A scene as pixels, with tiny-skia: for pictures that are drawn into other pictures, for small pictures of files, and for
//! the tests, which need no graphics card.

use crate::scene::{BOLDER, LEAN};
use crate::{Extend, Filter, Font, ImageSurface, LineCap, LineJoin, Matrix, Op, Paint, Path, Pen, Scene, Seg, Stop};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use tiny_skia as sk;

/// Draws the scene over pixels: four bytes each (blue, green, red, alpha), with the colours multiplied by the alpha.
pub(crate) fn onto(scene: &Scene, data: &mut [u8], w: u32, h: u32) {
    let Some(mut p) = sk::Pixmap::new(w, h) else { return };
    for (to, from) in p.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(data.as_chunks::<4>().0) {
        let [a, r, g, b] = u32::from_ne_bytes(*from).to_be_bytes();
        *to = [r.min(a), g.min(a), b.min(a), a];
    }
    draw(scene, &mut p, &Matrix::identity());
    for (to, from) in data.as_chunks_mut::<4>().0.iter_mut().zip(p.data().as_chunks::<4>().0) {
        let [r, g, b, a] = *from;
        *to = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
    }
}

/// The scene at `scale` pixels a unit, over a colour (alpha, red, green, blue), as a surface.
pub fn surface(scene: &Scene, w: u32, h: u32, scale: f64, back: u32) -> Option<ImageSurface> {
    let s = ImageSurface::create(crate::Format::ARgb32, i32::try_from(w).ok()?, i32::try_from(h).ok()?).ok()?;
    let cr = crate::Context::new(&s).ok()?;
    if back >> 24 != 0 {
        let c = |k: u32| f64::from(back >> k & 255) / 255.0;
        cr.set_source_rgba(c(16), c(8), c(0), c(24));
        let _ = cr.paint();
    }
    cr.scale(scale, scale);
    cr.show_scene(scene);
    s.flush();
    Some(s)
}

/// The pixels as red, green, blue and alpha, with the colours as they look.
pub fn rgba(s: &ImageSurface) -> Vec<u8> {
    let mut out = s.pixels().clone();
    for p in out.as_chunks_mut::<4>().0 {
        let [a, r, g, b] = u32::from_ne_bytes(*p).to_be_bytes();
        let c = |v: u8| (u32::from(v) * 255 + u32::from(a) / 2).checked_div(a.into()).unwrap_or(0).min(255) as u8;
        *p = [c(r), c(g), c(b), a];
    }
    out
}

fn ts(m: &Matrix) -> sk::Transform {
    sk::Transform::from_row(m.xx as f32, m.yx as f32, m.xy as f32, m.yy as f32, m.x0 as f32, m.y0 as f32)
}

fn path(p: &Path) -> Option<sk::Path> {
    let mut b = sk::PathBuilder::new();
    let f = |v: f64| if v.is_finite() { v.clamp(-1e7, 1e7) as f32 } else { 0.0 };
    for s in &p.0 {
        match *s {
            Seg::Move(x, y) => b.move_to(f(x), f(y)),
            Seg::Line(x, y) => b.line_to(f(x), f(y)),
            Seg::Curve(a, c, d, e, x, y) => b.cubic_to(f(a), f(c), f(d), f(e), f(x), f(y)),
            Seg::Close => b.close(),
        }
    }
    b.finish()
}

fn rule(even_odd: bool) -> sk::FillRule {
    if even_odd { sk::FillRule::EvenOdd } else { sk::FillRule::Winding }
}

fn stops(l: &[Stop], alpha: f32) -> Vec<sk::GradientStop> {
    l.iter()
        .filter_map(|s| {
            let [r, g, b, a] = s.color;
            Some(sk::GradientStop::new(s.at, sk::Color::from_rgba(r, g, b, (a * alpha).clamp(0.0, 1.0))?))
        })
        .collect()
}

fn spread(e: Extend) -> sk::SpreadMode {
    match e {
        Extend::Repeat => sk::SpreadMode::Repeat,
        Extend::Reflect => sk::SpreadMode::Reflect,
        _ => sk::SpreadMode::Pad,
    }
}

/// The picture at half its size, for a picture that is drawn much smaller than it is.
fn half(p: &sk::Pixmap) -> Option<sk::Pixmap> {
    let (w, h) = (p.width().div_ceil(2), p.height().div_ceil(2));
    let mut out = sk::Pixmap::new(w, h)?;
    let (from, fw, fh) = (p.data(), p.width(), p.height());
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = (((y * 2 + dy).min(fh - 1) * fw + (x * 2 + dx).min(fw - 1)) * 4) as usize;
                (0..4).for_each(|k| sum[k] += u32::from(from[at + k]));
            }
            let at = ((y * w + x) * 4) as usize;
            out.data_mut()[at..at + 4].copy_from_slice(&sum.map(|v| ((v + 2) / 4) as u8));
        }
    }
    Some(out)
}

struct Canvas<'a> {
    out: &'a mut sk::Pixmap,
    clip: Vec<sk::Mask>,
    /// How many clips each entry of the stack stands for is always one; an empty clip hides all.
    base: Matrix,
    /// The pictures under the open layers, and how much of each layer shows.
    under: Vec<(sk::Pixmap, f32)>,
}

fn draw(scene: &Scene, out: &mut sk::Pixmap, base: &Matrix) {
    let mut c = Canvas { out, clip: Vec::new(), base: *base, under: Vec::new() };
    for op in &scene.ops {
        c.op(op);
    }
}

/// The largest emoji, in pixels, that is drawn once and then copied.
const SMALL: f64 = 300.0;
/// The box of an emoji around its place on the baseline, in parts of its size: left, top, width and height.
const BOX: (f64, f64, f64, f64) = (-0.4, -1.4, 2.4, 2.0);

impl Canvas<'_> {
    /// Copies an emoji. One has up to a hundred parts with a clip and a gradient for each, and each part costs time for all
    /// pixels of the page. So it is drawn once, alone, at two times its size.
    fn stamp(&mut self, font: &Font, id: u32, scene: &Scene, size: f64, place: &Matrix) {
        type Kept = HashMap<(u64, u32, u32), Option<ImageSurface>>;
        thread_local!(static KEPT: RefCell<Kept> = RefCell::default());
        let px = (size * 2.0).ceil().max(4.0);
        let made = KEPT.with(|k| {
            let mut k = k.borrow_mut();
            if k.len() > 600 {
                k.clear();
            }
            k.entry((font.id, id, px as u32))
                .or_insert_with(|| {
                    let mut p = sk::Pixmap::new((BOX.2 * px).ceil() as u32, (BOX.3 * px).ceil() as u32)?;
                    draw(scene, &mut p, &Matrix::new(px, 0.0, 0.0, px, -BOX.0 * px, -BOX.1 * px));
                    ImageSurface::of_skia(p)
                })
                .clone()
        });
        let Some(image) = made else { return };
        let m = Matrix::multiply(&Matrix::new(1.0 / px, 0.0, 0.0, 1.0 / px, BOX.0, BOX.1), place);
        let Some(quad) = sk::Rect::from_ltrb(0.0, 0.0, image.width() as f32, image.height() as f32).and_then(|r| sk::PathBuilder::from_rect(r).transform(ts(&m))) else { return };
        let base = ts(&self.base);
        let paint = Paint::Image { image, extend: Extend::None, filter: Filter::Good, m };
        self.with_paint(&paint, 1.0, &mut |c, q| c.out.fill_path(&quad, q, sk::FillRule::Winding, base, c.clip.last()));
    }

    fn op(&mut self, op: &Op) {
        match op {
            Op::Fill { path: p, even_odd, paint, alpha } => {
                if let Some(p) = path(p) {
                    self.fill(&p, sk::Transform::identity(), rule(*even_odd), paint, *alpha as f32);
                }
            }
            Op::Paint { paint, alpha } => {
                let (w, h) = (self.out.width() as f32, self.out.height() as f32);
                if let Some(r) = sk::Rect::from_ltrb(0.0, 0.0, w, h) {
                    let p = sk::PathBuilder::from_rect(r);
                    // The page is in the space of the pixels, so it goes back first.
                    if let Some(t) = self.base.inverted() {
                        self.fill(&p, ts(&t), sk::FillRule::Winding, paint, *alpha as f32);
                    }
                }
            }
            Op::Stroke { path: p, m, pen, paint } => {
                if let Some(p) = path(p) {
                    self.stroke(&p, m, pen, paint);
                }
            }
            Op::Clip { path: p, even_odd } => {
                let (w, h) = (self.out.width(), self.out.height());
                let next = match (path(p), self.clip.last()) {
                    (Some(p), Some(m)) => {
                        let mut m = m.clone();
                        m.intersect_path(&p, rule(*even_odd), true, ts(&self.base));
                        Some(m)
                    }
                    (Some(p), None) => sk::Mask::new(w, h).map(|mut m| {
                        m.fill_path(&p, rule(*even_odd), true, ts(&self.base));
                        m
                    }),
                    (None, _) => sk::Mask::new(w, h),
                };
                self.clip.extend(next);
            }
            Op::Unclip(n) => {
                let left = self.clip.len().saturating_sub(*n);
                self.clip.truncate(left);
            }
            Op::Glyphs { run, m, paint } => {
                let k = f64::from(run.size);
                for g in &run.glyphs {
                    if let Some(c) = crate::color::glyph(&run.font, g.id) {
                        let place = Matrix::multiply(&Matrix::new(k, 0.0, 0.0, k, f64::from(g.x), f64::from(g.y)), m);
                        let all = Matrix::multiply(&place, &self.base);
                        let size = all.det().abs().sqrt();
                        if size <= SMALL {
                            self.stamp(&run.font, g.id, &c, size, &place);
                        } else {
                            c.ops.iter().for_each(|o| self.op(&o.moved(&place)));
                        }
                        continue;
                    }
                    let Some(o) = outline(&run.font, g.id) else { continue };
                    let lean = if run.font.lean { LEAN } else { 0.0 };
                    let place = Matrix::multiply(&Matrix::new(k, 0.0, lean * k, -k, f64::from(g.x), f64::from(g.y)), m);
                    self.fill(&o, ts(&place), sk::FillRule::Winding, paint, 1.0);
                    if run.font.embolden {
                        let pen = Pen { width: BOLDER, dash: Vec::new(), dash_at: 0.0, cap: LineCap::Butt, join: LineJoin::Miter, miter: 4.0 };
                        self.stroke(&o, &place, &pen, paint);
                    }
                }
            }
            Op::EndPage => {}
            Op::Layer(a) => {
                if let Some(new) = sk::Pixmap::new(self.out.width(), self.out.height()) {
                    self.under.push((std::mem::replace(self.out, new), *a as f32));
                }
            }
            Op::EndLayer => {
                if let Some((under, alpha)) = self.under.pop() {
                    let top = std::mem::replace(self.out, under);
                    let p = sk::PixmapPaint { opacity: alpha.clamp(0.0, 1.0), ..Default::default() };
                    self.out.draw_pixmap(0, 0, top.as_ref(), &p, sk::Transform::identity(), None);
                }
            }
        }
    }

    fn with_paint(&mut self, paint: &Paint, alpha: f32, f: &mut dyn FnMut(&mut Self, &sk::Paint)) {
        let shader = match paint {
            Paint::Solid([r, g, b, a]) => sk::Color::from_rgba(*r, *g, *b, (a * alpha).clamp(0.0, 1.0)).map(sk::Shader::SolidColor),
            Paint::Linear { from, to, stops: s, extend, m } => {
                let p = |q: &(f64, f64)| sk::Point::from_xy(q.0 as f32, q.1 as f32);
                sk::LinearGradient::new(p(from), p(to), stops(s, alpha), spread(*extend), ts(m))
            }
            Paint::Radial { from, to, stops: s, extend, m } => {
                let p = |q: &(f64, f64, f64)| sk::Point::from_xy(q.0 as f32, q.1 as f32);
                sk::RadialGradient::new(p(from), from.2 as f32, p(to), to.2 as f32, stops(s, alpha), spread(*extend), ts(m))
            }
            Paint::Image { image, extend, filter, m } => {
                let Some(mut pix) = image.skia() else { return };
                let mut m = *m;
                let all = Matrix::multiply(&m, &self.base);
                let (mut sx, mut sy) = (all.xx.hypot(all.yx), all.xy.hypot(all.yy));
                while *filter == Filter::Good && sx < 0.6 && sy < 0.6 && pix.width() > 2 && pix.height() > 2 {
                    let Some(h) = half(&pix) else { break };
                    m = Matrix::multiply(&Matrix::new(f64::from(pix.width()) / f64::from(h.width()), 0.0, 0.0, f64::from(pix.height()) / f64::from(h.height()), 0.0, 0.0), &m);
                    pix = Rc::new(h);
                    (sx, sy) = (sx * 2.0, sy * 2.0);
                }
                let q = if *filter == Filter::Nearest { sk::FilterQuality::Nearest } else { sk::FilterQuality::Bilinear };
                let shader = sk::Pattern::new(pix.as_ref().as_ref(), spread(*extend), q, alpha.clamp(0.0, 1.0), ts(&m));
                f(self, &sk::Paint { shader, anti_alias: true, ..Default::default() });
                return;
            }
        };
        if let Some(shader) = shader {
            f(self, &sk::Paint { shader, anti_alias: true, ..Default::default() });
        }
    }

    fn fill(&mut self, p: &sk::Path, t: sk::Transform, r: sk::FillRule, paint: &Paint, alpha: f32) {
        // A picture that does not go on after its edges covers only its own box.
        if let Paint::Image { image, extend: Extend::None, m, .. } = paint {
            let Some(b) = sk::Rect::from_ltrb(0.0, 0.0, image.width() as f32, image.height() as f32) else { return };
            let whole = t.is_identity() && p.len() > 0;
            let quad = sk::PathBuilder::from_rect(b);
            let base = ts(&self.base);
            let had = self.clip.len();
            if whole || !t.is_identity() {
                let mut mask = match self.clip.last() {
                    Some(m) => m.clone(),
                    None => {
                        let Some(mut m) = sk::Mask::new(self.out.width(), self.out.height()) else { return };
                        m.data_mut().fill(255);
                        m
                    }
                };
                mask.intersect_path(p, r, true, base.pre_concat(t));
                self.clip.push(mask);
            }
            let place = ts(m);
            self.with_paint(paint, alpha, &mut |c, q| {
                // The paint has its own place, so the box goes to the scene first.
                if let Some(quad) = quad.clone().transform(place) {
                    c.out.fill_path(&quad, q, sk::FillRule::Winding, base, c.clip.last());
                }
            });
            self.clip.truncate(had);
            return;
        }
        let base = ts(&self.base);
        let moved = if t.is_identity() { None } else { p.clone().transform(t) };
        let p = if t.is_identity() { Some(p) } else { moved.as_ref() };
        let Some(p) = p else { return };
        self.with_paint(paint, alpha, &mut |c, q| c.out.fill_path(p, q, r, base, c.clip.last()));
    }

    fn stroke(&mut self, p: &sk::Path, m: &Matrix, pen: &Pen, paint: &Paint) {
        // The paint is in the space of the scene and the pen in its own, so the line becomes an area first.
        let all = Matrix::multiply(m, &self.base);
        let k = (all.det().abs().sqrt() as f32).max(1e-4);
        let s = sk::Stroke {
            width: (pen.width as f32).max(0.05 / k),
            miter_limit: pen.miter as f32,
            line_cap: match pen.cap { LineCap::Butt => sk::LineCap::Butt, LineCap::Round => sk::LineCap::Round, LineCap::Square => sk::LineCap::Square },
            line_join: match pen.join { LineJoin::Miter => sk::LineJoin::Miter, LineJoin::Round => sk::LineJoin::Round, LineJoin::Bevel => sk::LineJoin::Bevel },
            dash: None,
        };
        let dashed;
        let mut p = p;
        if !pen.dash.is_empty() {
            let mut d: Vec<f32> = pen.dash.iter().map(|v| *v as f32).collect();
            if d.len() % 2 == 1 {
                d.extend_from_within(..);
            }
            let Some(q) = sk::StrokeDash::new(d, pen.dash_at as f32).and_then(|d| p.dash(&d, k)) else { return };
            dashed = q;
            p = &dashed;
        }
        if let Some(area) = p.stroke(&s, k).and_then(|a| a.transform(ts(m))) {
            self.fill(&area, sk::Transform::identity(), sk::FillRule::Winding, paint, 1.0);
        }
    }
}

struct Trace(sk::PathBuilder);

impl OutlinePen for Trace {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, b, x, y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, b, c, d, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

type Outlines = HashMap<(u64, u32), Option<Rc<sk::Path>>>;

/// The outline of a letter at the size of one unit; y goes up.
pub(crate) fn outline(f: &Font, id: u32) -> Option<Rc<sk::Path>> {
    thread_local!(static KEPT: RefCell<Outlines> = RefCell::default());
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if k.len() > 20_000 {
            k.clear();
        }
        k.entry((f.id, id))
            .or_insert_with(|| {
                let font = FontRef::from_index((*f.data).as_ref(), f.index).ok()?;
                let at = f.location(&font);
                let g = font.outline_glyphs().get(GlyphId::new(id))?;
                let mut t = Trace(sk::PathBuilder::new());
                g.draw(DrawSettings::unhinted(Size::new(1.0), LocationRef::from(&at)), &mut t).ok()?;
                t.0.finish().map(Rc::new)
            })
            .clone()
    })
}
