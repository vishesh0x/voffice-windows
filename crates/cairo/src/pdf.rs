//! Scenes as the pages of a PDF file, with krilla. Lines stay lines and text stays text.

use crate::scene::{BOLDER, LEAN};
use crate::{Error, Extend, Font, GlyphRun, ImageSurface, LineCap, LineJoin, Matrix, Op, Paint, Path, Pen, Scene, Seg, Stop, Target};
use krilla::color::rgb;
use krilla::geom::{self, Point, Size, Transform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::paint::{self, Fill, SpreadMethod, Stroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font as PdfFont, GlyphId, KrillaGlyph, Tag};
use krilla::{metadata::Metadata, page::PageSettings, Document};
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PdfMetadata {
    Title,
    Creator,
}

/// A PDF file in the making. The size counts from the next page on.
pub struct PdfSurface {
    scene: Rc<RefCell<Scene>>,
    size: RefCell<(f64, f64)>,
    pages: RefCell<Vec<(f64, f64, Scene)>>,
    title: RefCell<String>,
    creator: RefCell<String>,
}

/// Why a file could not be finished.
#[derive(Debug)]
pub struct StreamWithError {
    pub error: Error,
}

impl Target for PdfSurface {
    fn scene(&self) -> Rc<RefCell<Scene>> {
        self.scene.clone()
    }
}

impl PdfSurface {
    /// The file comes back from [`PdfSurface::finish_output_stream`] as a `Vec<u8>`.
    pub fn for_stream(w: f64, h: f64, _: Vec<u8>) -> Result<PdfSurface, Error> {
        Ok(PdfSurface { scene: Rc::default(), size: RefCell::new((w, h)), pages: RefCell::default(), title: RefCell::default(), creator: RefCell::default() })
    }

    pub fn set_metadata(&self, what: PdfMetadata, text: &str) -> Result<(), Error> {
        match what {
            PdfMetadata::Title => &self.title,
            PdfMetadata::Creator => &self.creator,
        }
        .replace(text.to_string());
        Ok(())
    }

    /// The size of the pages from now on. Drawing until now belongs to the pages before.
    pub fn set_size(&self, w: f64, h: f64) -> Result<(), Error> {
        self.cut();
        self.size.replace((w, h));
        Ok(())
    }

    /// Takes the pages that are ready out of the scene.
    fn cut(&self) {
        let mut s = self.scene.borrow_mut();
        let size = *self.size.borrow();
        let mut ops = Vec::new();
        for op in s.ops.drain(..) {
            if matches!(op, Op::EndPage) {
                self.pages.borrow_mut().push((size.0, size.1, Scene { ops: std::mem::take(&mut ops) }));
            } else {
                ops.push(op);
            }
        }
        s.ops = ops;
    }

    pub fn finish_output_stream(&self) -> Result<Box<dyn Any>, StreamWithError> {
        self.cut();
        let bytes = write(&self.pages.borrow(), &self.title.borrow(), &self.creator.borrow()).ok_or(StreamWithError { error: Error::WriteError })?;
        Ok(Box::new(bytes))
    }
}

/// Pages with their sizes in points as a PDF file.
pub fn write(pages: &[(f64, f64, Scene)], title: &str, creator: &str) -> Option<Vec<u8>> {
    let mut doc = Document::new();
    let mut meta = Metadata::new().creator(creator.to_string());
    if !title.is_empty() {
        meta = meta.title(title.to_string());
    }
    doc.set_metadata(meta);
    let mut kept = Kept::default();
    for (w, h, scene) in pages {
        let mut page = doc.start_page_with(PageSettings::from_wh((*w as f32).max(3.0), (*h as f32).max(3.0))?);
        let mut s = page.surface();
        let mut out = Out { s: &mut s, kept: &mut kept, clips: 0, size: (*w, *h) };
        for op in &scene.ops {
            out.op(op);
        }
        for _ in 0..out.clips {
            out.s.pop();
        }
        s.finish();
        page.finish();
    }
    doc.finish().ok()
}

#[derive(Default)]
struct Kept {
    fonts: HashMap<u64, Option<PdfFont>>,
    images: HashMap<u64, Option<Image>>,
}

struct Out<'a, 'b> {
    s: &'a mut Surface<'b>,
    kept: &'a mut Kept,
    clips: usize,
    size: (f64, f64),
}

fn ts(m: &Matrix) -> Transform {
    Transform::from_row(m.xx as f32, m.yx as f32, m.xy as f32, m.yy as f32, m.x0 as f32, m.y0 as f32)
}

fn part(v: f64) -> NormalizedF32 {
    NormalizedF32::new(v.clamp(0.0, 1.0) as f32).unwrap_or(NormalizedF32::ONE)
}

fn path(p: &Path) -> Option<geom::Path> {
    let mut b = geom::PathBuilder::new();
    let f = |v: f64| if v.is_finite() { v.clamp(-1e6, 1e6) as f32 } else { 0.0 };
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

fn color(c: [f32; 4]) -> rgb::Color {
    let [r, g, b, _] = c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8);
    rgb::Color::new(r, g, b)
}

fn spread(e: Extend) -> SpreadMethod {
    match e {
        Extend::Repeat => SpreadMethod::Repeat,
        Extend::Reflect => SpreadMethod::Reflect,
        _ => SpreadMethod::Pad,
    }
}

fn stops(l: &[Stop]) -> Vec<paint::Stop> {
    l.iter().map(|s| paint::Stop { offset: part(s.at.into()), color: color(s.color).into(), opacity: part(s.color[3].into()) }).collect()
}

/// The paint and how clear it is. None for a picture, which is not a paint here.
fn paint_of(p: &Paint) -> Option<(paint::Paint, f64)> {
    Some(match p {
        Paint::Solid(c) => (color(*c).into(), c[3].into()),
        Paint::Linear { from, to, stops: s, extend, m } => {
            let g = paint::LinearGradient {
                x1: from.0 as f32, y1: from.1 as f32, x2: to.0 as f32, y2: to.1 as f32,
                transform: ts(m), spread_method: spread(*extend), stops: stops(s), anti_alias: false,
            };
            (g.into(), 1.0)
        }
        Paint::Radial { from, to, stops: s, extend, m } => {
            let g = paint::RadialGradient {
                fx: from.0 as f32, fy: from.1 as f32, fr: from.2 as f32, cx: to.0 as f32, cy: to.1 as f32, cr: to.2 as f32,
                transform: ts(m), spread_method: spread(*extend), stops: stops(s), anti_alias: false,
            };
            (g.into(), 1.0)
        }
        Paint::Image { .. } => return None,
    })
}

impl Out<'_, '_> {
    fn op(&mut self, op: &Op) {
        match op {
            Op::Fill { path: p, even_odd, paint, alpha } => {
                let Some(q) = path(p) else { return };
                self.fill(&q, *even_odd, paint, *alpha, p.bounds());
            }
            Op::Paint { paint, alpha } => {
                let (w, h) = self.size;
                let Some(r) = geom::Rect::from_xywh(0.0, 0.0, w as f32, h as f32) else { return };
                let mut b = geom::PathBuilder::new();
                b.push_rect(r);
                if let Some(q) = b.finish() {
                    self.fill(&q, false, paint, *alpha, Some((0.0, 0.0, w, h)));
                }
            }
            Op::Stroke { path: p, m, pen, paint } => {
                let Some(q) = path(p) else { return };
                self.s.push_transform(&ts(m));
                self.line(&q, pen, paint, m);
                self.s.pop();
            }
            Op::Clip { path: p, even_odd } => {
                // A path without an area lets nothing through.
                let q = path(p).or_else(|| {
                    let mut b = geom::PathBuilder::new();
                    b.push_rect(geom::Rect::from_xywh(-10.0, -10.0, 0.001, 0.001)?);
                    b.finish()
                });
                if let Some(q) = q {
                    self.s.push_clip_path(&q, &rule(*even_odd));
                    self.clips += 1;
                }
            }
            Op::Unclip(n) => {
                for _ in 0..(*n).min(self.clips) {
                    self.s.pop();
                    self.clips -= 1;
                }
            }
            Op::Glyphs { run, m, paint } => self.glyphs(run, m, paint),
            Op::EndPage => {}
            Op::Layer(a) => self.s.push_opacity(part(*a)),
            Op::EndLayer => self.s.pop(),
        }
    }

    fn fill(&mut self, q: &geom::Path, even_odd: bool, paint: &Paint, alpha: f64, bounds: Option<(f64, f64, f64, f64)>) {
        if let Some((p, a)) = paint_of(paint) {
            if a * alpha > 0.0 {
                self.s.set_stroke(None);
                self.s.set_fill(Some(Fill { paint: p, opacity: part(a * alpha), rule: rule(even_odd) }));
                self.s.draw_path(q);
            }
            return;
        }
        let Paint::Image { image, extend, m, .. } = paint else { return };
        let (Some(im), Some(b), Some(back)) = (self.image(image), bounds, m.inverted()) else { return };
        let (iw, ih) = (f64::from(image.width()), f64::from(image.height()));
        let Some(size) = Size::from_wh(iw as f32, ih as f32) else { return };
        self.s.push_clip_path(q, &rule(even_odd));
        if alpha < 1.0 {
            self.s.push_opacity(part(alpha));
        }
        self.s.push_transform(&ts(m));
        if matches!(extend, Extend::Repeat | Extend::Reflect) {
            // The copies of the picture that touch the box.
            let c = [(b.0, b.1), (b.2, b.1), (b.0, b.3), (b.2, b.3)].map(|(x, y)| back.point(x, y));
            let lo = |f: fn(&(f64, f64)) -> f64, d: f64| (c.iter().map(f).fold(f64::MAX, f64::min) / d).floor() as i64;
            let hi = |f: fn(&(f64, f64)) -> f64, d: f64| (c.iter().map(f).fold(f64::MIN, f64::max) / d).ceil() as i64;
            let (x0, x1, y0, y1) = (lo(|p| p.0, iw), hi(|p| p.0, iw), lo(|p| p.1, ih), hi(|p| p.1, ih));
            let many = (x1 - x0).saturating_mul(y1 - y0);
            if (1..=40_000).contains(&many) {
                for y in y0..y1 {
                    for x in x0..x1 {
                        let turn = |i: i64, d: f64| if *extend == Extend::Reflect && i.rem_euclid(2) == 1 { (-1.0, (i + 1) as f64 * d) } else { (1.0, i as f64 * d) };
                        let ((sx, dx), (sy, dy)) = (turn(x, iw), turn(y, ih));
                        self.s.push_transform(&Transform::from_row(sx, 0.0, 0.0, sy, dx as f32, dy as f32));
                        self.s.draw_image(im.clone(), size);
                        self.s.pop();
                    }
                }
            }
        } else {
            self.s.draw_image(im, size);
        }
        self.s.pop();
        if alpha < 1.0 {
            self.s.pop();
        }
        self.s.pop();
    }

    fn line(&mut self, q: &geom::Path, pen: &Pen, paint: &Paint, m: &Matrix) {
        // The space is the one of the pen here, so a paint with a place goes there too.
        let Some((p, a)) = m.inverted().and_then(|back| paint_of(&match paint {
            Paint::Linear { from, to, stops, extend, m } => Paint::Linear { from: *from, to: *to, stops: stops.clone(), extend: *extend, m: Matrix::multiply(m, &back) },
            Paint::Radial { from, to, stops, extend, m } => Paint::Radial { from: *from, to: *to, stops: stops.clone(), extend: *extend, m: Matrix::multiply(m, &back) },
            p => p.clone(),
        })) else { return };
        let mut dash: Vec<f32> = pen.dash.iter().map(|v| *v as f32).collect();
        if dash.len() % 2 == 1 {
            dash.extend_from_within(..);
        }
        self.s.set_fill(None);
        self.s.set_stroke(Some(Stroke {
            paint: p,
            width: pen.width.max(0.0) as f32,
            miter_limit: pen.miter as f32,
            line_cap: match pen.cap { LineCap::Butt => paint::LineCap::Butt, LineCap::Round => paint::LineCap::Round, LineCap::Square => paint::LineCap::Square },
            line_join: match pen.join { LineJoin::Miter => paint::LineJoin::Miter, LineJoin::Round => paint::LineJoin::Round, LineJoin::Bevel => paint::LineJoin::Bevel },
            opacity: part(a),
            dash: (!dash.is_empty()).then_some(StrokeDash { array: dash, offset: pen.dash_at as f32 }),
        }));
        self.s.draw_path(q);
        self.s.set_stroke(None);
    }

    fn glyphs(&mut self, run: &GlyphRun, m: &Matrix, paint: &Paint) {
        let (Some(font), Some(back)) = (self.font(&run.font), m.inverted()) else { return };
        let Some((p, a)) = paint_of(&match paint {
            Paint::Linear { from, to, stops, extend, m } => Paint::Linear { from: *from, to: *to, stops: stops.clone(), extend: *extend, m: Matrix::multiply(m, &back) },
            Paint::Radial { from, to, stops, extend, m } => Paint::Radial { from: *from, to: *to, stops: stops.clone(), extend: *extend, m: Matrix::multiply(m, &back) },
            p => p.clone(),
        }) else { return };
        // Text that nobody sees stays out, so that a search in the PDF does not find it.
        if a <= 0.0 || run.size <= 0.0 {
            return;
        }
        let place = if run.font.lean { Matrix::multiply(&Matrix::new(1.0, 0.0, -LEAN, 1.0, 0.0, 0.0), m) } else { *m };
        self.s.push_transform(&ts(&place));
        self.s.set_stroke(run.font.embolden.then(|| Stroke { paint: p.clone(), width: run.size * BOLDER as f32, opacity: part(a), ..Default::default() }));
        self.s.set_fill(Some(Fill { paint: p, opacity: part(a), rule: Default::default() }));
        let k = run.size;
        let mut pen = 0.0f32;
        let first = run.glyphs.first().map_or(0.0, |g| g.x);
        let glyphs: Vec<KrillaGlyph> = run
            .glyphs
            .iter()
            .map(|g| {
                // The run says places, and the PDF wants steps.
                let off = g.x - first - pen;
                pen += g.advance;
                KrillaGlyph::new(GlyphId::new(g.id), g.advance / k, off / k, -g.y / k, 0.0, g.from as usize..g.to as usize, None)
            })
            .collect();
        if glyphs.iter().all(|g| run.text.get(g.text_range.clone()).is_some()) {
            self.s.draw_glyphs(Point::from_xy(first, 0.0), &glyphs, font, &run.text, k, false);
        }
        self.s.set_stroke(None);
        self.s.pop();
    }

    fn font(&mut self, f: &Font) -> Option<PdfFont> {
        self.kept
            .fonts
            .entry(f.id)
            .or_insert_with(|| {
                let axes: Vec<(Tag, f32)> = f.axes.iter().map(|(t, v)| (Tag::new(t), *v)).collect();
                PdfFont::new_variable((f.data.clone() as Arc<dyn AsRef<[u8]> + Send + Sync>).into(), f.index, &axes)
            })
            .clone()
    }

    fn image(&mut self, s: &ImageSurface) -> Option<Image> {
        self.kept
            .images
            .entry(s.id())
            .or_insert_with(|| {
                let jpeg = s.jpeg().and_then(|j| Image::from_jpeg(j.to_vec().into(), true).ok()).filter(|i| i.size() == (s.width() as u32, s.height() as u32));
                jpeg.or_else(|| (s.width() > 0 && s.height() > 0).then(|| Image::from_rgba8(crate::raster::rgba(s), s.width() as u32, s.height() as u32)))
            })
            .clone()
    }
}

fn rule(even_odd: bool) -> paint::FillRule {
    if even_odd { paint::FillRule::EvenOdd } else { paint::FillRule::NonZero }
}
