//! Letters that are pictures: the emoji of a font, as a scene of one unit in size on the baseline, with y down.

use crate::raster::outline;
use crate::{Context, Extend, Filter, FillRule, Font, Format, ImageSurface, LinearGradient, Matrix, RadialGradient, Scene, SurfacePattern};
use skrifa::bitmap::{BitmapData, Origin};
use skrifa::color::{Brush, ColorPainter, ColorPalettes, ColorStop, CompositeMode, Transform};
use skrifa::metrics::BoundingBox;
use skrifa::prelude::Size;
use skrifa::{FontRef, GlyphId, MetadataProvider};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

type Kept = HashMap<(u64, u32), Option<Rc<Scene>>>;

/// The picture of a letter, when the font has one.
pub fn glyph(f: &Font, id: u32) -> Option<Rc<Scene>> {
    thread_local! {
        static KEPT: RefCell<Kept> = RefCell::default();
        static NONE: RefCell<HashMap<u64, bool>> = RefCell::default();
    }
    let has = NONE.with(|n| *n.borrow_mut().entry(f.id).or_insert_with(|| {
        use skrifa::raw::TableProvider;
        FontRef::from_index((*f.data).as_ref(), f.index).is_ok_and(|r| r.colr().is_ok() || r.cbdt().is_ok() || r.sbix().is_ok())
    }));
    if !has {
        return None;
    }
    if let Some(s) = KEPT.with(|k| k.borrow().get(&(f.id, id)).cloned()) {
        return s;
    }
    let made = make(f, id).map(Rc::new);
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        if k.len() > 2000 {
            k.clear();
        }
        k.insert((f.id, id), made.clone());
    });
    made
}

fn make(f: &Font, id: u32) -> Option<Scene> {
    let font = FontRef::from_index((*f.data).as_ref(), f.index).ok()?;
    let g = GlyphId::new(id);
    let cr = Context::recording();
    if let Some(c) = font.color_glyphs().get(g) {
        let upem = f64::from(font.metrics(Size::unscaled(), f.location(&font).coords()).units_per_em.max(1));
        cr.scale(1.0 / upem, -1.0 / upem);
        let palettes = ColorPalettes::new(&font);
        let colors = palettes.get(0).map(|p| p.colors().iter().map(|c| [c.red, c.green, c.blue, c.alpha]).collect()).unwrap_or_default();
        let mut p = Painter { cr: cr.clone(), font: f, upem, colors };
        c.paint(&f.location(&font), &mut p).ok()?;
        return Some(cr.take());
    }
    let b = font.bitmap_strikes().glyph_for_size(Size::new(128.0), g)?;
    let img = match b.data {
        BitmapData::Png(d) => from_png(d)?,
        BitmapData::Bgra(d) => {
            let mut s = ImageSurface::create(Format::ARgb32, b.width as i32, b.height as i32).ok()?;
            let mut to = s.data().ok()?;
            (to.len() == d.len()).then(|| to.copy_from_slice(d))?;
            drop(to);
            s
        }
        BitmapData::Mask(_) => return None,
    };
    let upem = f64::from(font.metrics(Size::unscaled(), f.location(&font).coords()).units_per_em.max(1));
    let (px, py) = (f64::from(b.ppem_x.max(1.0)), f64::from(b.ppem_y.max(1.0)));
    let x = f64::from(b.bearing_x) / upem + f64::from(b.inner_bearing_x) / px;
    let y = f64::from(b.bearing_y) / upem + f64::from(b.inner_bearing_y) / py;
    let top = if b.placement_origin == Origin::TopLeft { -y } else { -y - f64::from(b.height) / py };
    cr.translate(x, top);
    cr.scale(1.0 / px, 1.0 / py);
    let p = SurfacePattern::create(&img);
    p.set_filter(Filter::Good);
    cr.set_source(&p).ok()?;
    cr.paint().ok()?;
    Some(cr.take())
}

fn from_png(d: &[u8]) -> Option<ImageSurface> {
    let p = tiny_skia::Pixmap::decode_png(d).ok()?;
    let mut s = ImageSurface::create(Format::ARgb32, p.width() as i32, p.height() as i32).ok()?;
    {
        let mut to = s.data().ok()?;
        for (t, f) in to.as_chunks_mut::<4>().0.iter_mut().zip(p.data().as_chunks::<4>().0) {
            let [r, g, b, a] = *f;
            *t = u32::from_be_bytes([a, r, g, b]).to_ne_bytes();
        }
    }
    Some(s)
}

struct Painter<'a> {
    cr: Context,
    font: &'a Font,
    upem: f64,
    colors: Vec<[u8; 4]>,
}

impl Painter<'_> {
    fn color(&self, index: u16, alpha: f32) -> [f64; 4] {
        // 0xFFFF is the colour of the text; a picture has black there.
        let c = self.colors.get(usize::from(index)).copied().unwrap_or([0, 0, 0, 255]);
        let f = |v: u8| f64::from(v) / 255.0;
        [f(c[0]), f(c[1]), f(c[2]), f(c[3]) * f64::from(alpha)]
    }

    fn outline(&self, g: GlyphId) {
        self.cr.new_path();
        let Some(p) = outline(self.font, g.to_u32()) else { return };
        let (k, cr) = (self.upem, &self.cr);
        let v = |p: tiny_skia::Point| (f64::from(p.x) * k, f64::from(p.y) * k);
        let mut now = (0.0, 0.0);
        for s in p.segments() {
            use tiny_skia::PathSegment as S;
            match s {
                S::MoveTo(a) => {
                    now = v(a);
                    cr.move_to(now.0, now.1);
                }
                S::LineTo(a) => {
                    now = v(a);
                    cr.line_to(now.0, now.1);
                }
                S::QuadTo(a, b) => {
                    let (a, b) = (v(a), v(b));
                    let mid = |p: (f64, f64)| (p.0 + (a.0 - p.0) * 2.0 / 3.0, p.1 + (a.1 - p.1) * 2.0 / 3.0);
                    let (c, d) = (mid(now), mid(b));
                    cr.curve_to(c.0, c.1, d.0, d.1, b.0, b.1);
                    now = b;
                }
                S::CubicTo(a, b, c) => {
                    let (a, b, c) = (v(a), v(b), v(c));
                    cr.curve_to(a.0, a.1, b.0, b.1, c.0, c.1);
                    now = c;
                }
                S::Close => cr.close_path(),
            }
        }
    }
}

impl ColorPainter for Painter<'_> {
    fn push_transform(&mut self, t: Transform) {
        let _ = self.cr.save();
        self.cr.transform(Matrix::new(t.xx.into(), t.yx.into(), t.xy.into(), t.yy.into(), t.dx.into(), t.dy.into()));
    }

    fn pop_transform(&mut self) {
        let _ = self.cr.restore();
    }

    fn push_clip_glyph(&mut self, g: GlyphId) {
        let _ = self.cr.save();
        self.outline(g);
        self.cr.set_fill_rule(FillRule::Winding);
        self.cr.clip();
    }

    fn push_clip_box(&mut self, b: BoundingBox) {
        let _ = self.cr.save();
        self.cr.rectangle(b.x_min.into(), b.y_min.into(), (b.x_max - b.x_min).into(), (b.y_max - b.y_min).into());
        self.cr.clip();
    }

    fn pop_clip(&mut self) {
        let _ = self.cr.restore();
    }

    fn fill(&mut self, brush: Brush<'_>) {
        use skrifa::color::Extend as E;
        let cr = self.cr.clone();
        let extend = |e: E| match e {
            E::Repeat => Extend::Repeat,
            E::Reflect => Extend::Reflect,
            _ => Extend::Pad,
        };
        let stops = |l: &[ColorStop], add: &dyn Fn(f64, [f64; 4])| l.iter().for_each(|s| add(s.offset.into(), self.color(s.palette_index, s.alpha)));
        match brush {
            Brush::Solid { palette_index, alpha } => {
                let c = self.color(palette_index, alpha);
                cr.set_source_rgba(c[0], c[1], c[2], c[3]);
            }
            Brush::LinearGradient { p0, p1, color_stops, extend: e } => {
                let g = LinearGradient::new(p0.x.into(), p0.y.into(), p1.x.into(), p1.y.into());
                stops(color_stops, &|at, c| g.add_color_stop_rgba(at, c[0], c[1], c[2], c[3]));
                g.set_extend(extend(e));
                let _ = cr.set_source(&g);
            }
            Brush::RadialGradient { c0, r0, c1, r1, color_stops, extend: e } => {
                let g = RadialGradient::new(c0.x.into(), c0.y.into(), r0.max(0.0).into(), c1.x.into(), c1.y.into(), r1.max(0.0).into());
                stops(color_stops, &|at, c| g.add_color_stop_rgba(at, c[0], c[1], c[2], c[3]));
                g.set_extend(extend(e));
                let _ = cr.set_source(&g);
            }
            // The colour in the middle stands for one that goes round.
            Brush::SweepGradient { color_stops, .. } => {
                let c = color_stops.get(color_stops.len() / 2).map_or([0.0; 4], |s| self.color(s.palette_index, s.alpha));
                cr.set_source_rgba(c[0], c[1], c[2], c[3]);
            }
        }
        let _ = cr.paint();
    }

    fn push_layer(&mut self, _: CompositeMode) {}
}
