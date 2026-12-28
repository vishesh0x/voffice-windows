//! Draws the operations of a scene with Direct2D.

use crate::device::{Gpu, Kept};
use cairo::{Extend, Filter, GlyphRun, ImageSurface, LineCap, LineJoin, Matrix, Op, Paint, Path, Pen, Scene, Seg, Stop};
use std::mem::ManuallyDrop;
use windows::core::{Interface, Result};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows_numerics::{Matrix3x2, Vector2};

fn m3(m: &Matrix) -> Matrix3x2 {
    Matrix3x2 { M11: m.xx as f32, M12: m.yx as f32, M21: m.xy as f32, M22: m.yy as f32, M31: m.x0 as f32, M32: m.y0 as f32 }
}

fn f(v: f64) -> f32 {
    if v.is_finite() { v.clamp(-1e6, 1e6) as f32 } else { 0.0 }
}

fn v2(x: f64, y: f64) -> Vector2 {
    Vector2 { X: f(x), Y: f(y) }
}

/// What a clip put on the context, so that it can be taken off.
enum Mask {
    Rect,
    Layer,
}

struct Show<'a> {
    gpu: &'a mut Gpu,
    dc: ID2D1DeviceContext,
    base: Matrix,
    size: (f64, f64),
    masks: Vec<Mask>,
}

impl Gpu {
    /// Draws between a begin and an end that the caller does. `size` is the size of the target in pixels.
    pub(crate) fn scene(&mut self, dc: &ID2D1DeviceContext, s: &Scene, base: Matrix, size: (f64, f64)) {
        let mut show = Show { dc: dc.clone(), gpu: self, base, size, masks: Vec::new() };
        for op in &s.ops {
            // A part that cannot be drawn leaves the others as they are.
            let mut slow = crate::Slow::new();
            let _ = show.op(op);
            slow.say(|| format!("{:.300}", format!("{op:?}")));
        }
        let n = show.masks.len();
        show.unmask(n);
    }

    fn image(&mut self, s: &ImageSurface) -> Result<ID2D1Bitmap1> {
        let turn = self.turn;
        if let Some(k) = self.images.get_mut(&s.id()) {
            k.used = turn;
            return Ok(k.what.clone());
        }
        let p = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            colorContext: ManuallyDrop::new(None),
        };
        let px = s.pixels();
        // SAFETY: `px` has `stride * height` bytes, and the call copies them.
        let b = unsafe { self.dc.CreateBitmap(D2D_SIZE_U { width: s.width() as u32, height: s.height() as u32 }, Some(px.as_ptr().cast()), s.stride() as u32, &p)? };
        self.images.insert(s.id(), Kept { what: b.clone(), used: turn, bytes: px.len() });
        Ok(b)
    }
}

fn extend(e: Extend) -> D2D1_EXTEND_MODE {
    match e {
        Extend::Repeat => D2D1_EXTEND_MODE_WRAP,
        Extend::Reflect => D2D1_EXTEND_MODE_MIRROR,
        _ => D2D1_EXTEND_MODE_CLAMP,
    }
}

impl Show<'_> {
    fn space(&self, m: &Matrix) {
        // SAFETY: the matrix lives through the call.
        unsafe { self.dc.SetTransform(&m3(&Matrix::multiply(m, &self.base))) };
    }

    fn unmask(&mut self, n: usize) {
        for _ in 0..n {
            // SAFETY: each entry stands for one push.
            match self.masks.pop() {
                Some(Mask::Rect) => unsafe { self.dc.PopAxisAlignedClip() },
                Some(Mask::Layer) => unsafe { self.dc.PopLayer() },
                None => {}
            }
        }
    }

    fn path(&self, p: &Path, even_odd: bool, filled: bool) -> Result<ID2D1PathGeometry1> {
        // SAFETY: a sink gets its figures in order: each begin has its end, and the close comes last.
        unsafe {
            let g = self.gpu.factory.CreatePathGeometry()?;
            let s = g.Open()?;
            s.SetFillMode(if even_odd { D2D1_FILL_MODE_ALTERNATE } else { D2D1_FILL_MODE_WINDING });
            let begin = if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
            let mut open = false;
            for (i, seg) in p.0.iter().enumerate() {
                match *seg {
                    Seg::Move(x, y) => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                            open = false;
                        }
                        // A move that nothing follows draws nothing.
                        if matches!(p.0.get(i + 1), Some(Seg::Line(..) | Seg::Curve(..) | Seg::Close)) {
                            s.BeginFigure(v2(x, y), begin);
                            open = true;
                        }
                    }
                    Seg::Line(x, y) if open => s.AddLine(v2(x, y)),
                    Seg::Curve(a, b, c, d, x, y) if open => s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(a, b), point2: v2(c, d), point3: v2(x, y) }),
                    Seg::Close if open => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                    _ => {}
                }
            }
            if open {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close()?;
            Ok(g)
        }
    }

    fn stops(&self, l: &[Stop], e: Extend) -> Result<ID2D1GradientStopCollection> {
        let v: Vec<D2D1_GRADIENT_STOP> = l.iter().map(|s| D2D1_GRADIENT_STOP { position: s.at, color: D2D1_COLOR_F { r: s.color[0], g: s.color[1], b: s.color[2], a: s.color[3] } }).collect();
        let rt: ID2D1RenderTarget = self.dc.cast()?;
        // SAFETY: the stops live through the call.
        unsafe { rt.CreateGradientStopCollection(&v, D2D1_GAMMA_2_2, extend(e)) }
    }

    /// The brush of a paint. `pen` is the space that the shape is in, where it is not the space of the scene.
    fn brush(&mut self, p: &Paint, alpha: f64, pen: Option<&Matrix>) -> Result<ID2D1Brush> {
        let place = |m: &Matrix| match pen.and_then(Matrix::inverted) {
            Some(back) => m3(&Matrix::multiply(m, &back)),
            None => m3(m),
        };
        let props = |t: Matrix3x2| D2D1_BRUSH_PROPERTIES { opacity: alpha as f32, transform: t };
        // SAFETY: the properties live through the calls.
        unsafe {
            match p {
                Paint::Solid(c) => self.dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }, Some(&props(Matrix3x2::identity())))?.cast(),
                Paint::Linear { from, to, stops, extend, m } => {
                    let s = self.stops(stops, *extend)?;
                    let g = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(from.0, from.1), endPoint: v2(to.0, to.1) };
                    self.dc.CreateLinearGradientBrush(&g, Some(&props(place(m))), &s)?.cast()
                }
                Paint::Radial { from, to, stops, extend, m } => {
                    let s = self.stops(stops, *extend)?;
                    // The first circle is always a point in Voffice.
                    let g = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v2(to.0, to.1), gradientOriginOffset: v2(from.0 - to.0, from.1 - to.1), radiusX: f(to.2.max(1e-3)), radiusY: f(to.2.max(1e-3)) };
                    self.dc.CreateRadialGradientBrush(&g, Some(&props(place(m))), &s)?.cast()
                }
                Paint::Image { image, extend: e, filter, m } => {
                    let b = self.gpu.image(image)?;
                    let q = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                        extendModeX: extend(*e),
                        extendModeY: extend(*e),
                        interpolationMode: if *filter == Filter::Nearest { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_LINEAR },
                    };
                    self.dc.CreateBitmapBrush(&b, Some(&q), Some(&props(place(m))))?.cast()
                }
            }
        }
    }

    fn mask(&mut self, p: &Path, even_odd: bool) -> Result<()> {
        self.space(&Matrix::identity());
        let straight = self.base.xy == 0.0 && self.base.yx == 0.0;
        if let Some(r) = p.as_rect().filter(|_| straight) {
            let r = D2D_RECT_F { left: f(r.0), top: f(r.1), right: f(r.2), bottom: f(r.3) };
            // SAFETY: the mask list keeps the count for the pop.
            unsafe { self.dc.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) };
            self.masks.push(Mask::Rect);
            return Ok(());
        }
        let none = !p.has_area();
        let g = if none { None } else { Some(self.path(p, even_odd, true)?) };
        match g {
            None => {
                // SAFETY: as above. An empty box lets nothing through.
                unsafe { self.dc.PushAxisAlignedClip(&D2D_RECT_F::default(), D2D1_ANTIALIAS_MODE_ALIASED) };
                self.masks.push(Mask::Rect);
            }
            Some(g) => {
                let far = f32::MAX;
                let mut l = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: D2D_RECT_F { left: -far, top: -far, right: far, bottom: far },
                    geometricMask: ManuallyDrop::new(Some(g.cast()?)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: 1.0,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                // SAFETY: the parameters live through the call, and the context keeps its own hold of the shape.
                unsafe {
                    self.dc.PushLayer(&l, None);
                    ManuallyDrop::drop(&mut l.geometricMask);
                }
                self.masks.push(Mask::Layer);
            }
        }
        Ok(())
    }

    /// A picture that covers only its own box.
    fn picture(&mut self, p: &Paint, alpha: f64) -> Result<()> {
        let Paint::Image { image, filter, m, .. } = p else { return Ok(()) };
        if image.width() == 0 || image.height() == 0 {
            return Ok(());
        }
        let b = self.gpu.image(image)?;
        self.space(m);
        let to = D2D_RECT_F { left: 0.0, top: 0.0, right: image.width() as f32, bottom: image.height() as f32 };
        let how = if *filter == Filter::Nearest { D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
        // SAFETY: the box lives through the call.
        unsafe { self.dc.DrawBitmap(&b, Some(&to), alpha as f32, how, None, None) };
        Ok(())
    }

    fn op(&mut self, op: &Op) -> Result<()> {
        match op {
            Op::Fill { path: p, even_odd, paint, alpha } => {
                if let Paint::Image { extend: Extend::None, .. } = paint {
                    self.mask(p, *even_odd)?;
                    let r = self.picture(paint, *alpha);
                    self.unmask(1);
                    return r;
                }
                let b = self.brush(paint, *alpha, None)?;
                self.space(&Matrix::identity());
                if let Some(r) = p.as_rect() {
                    let r = D2D_RECT_F { left: f(r.0), top: f(r.1), right: f(r.2), bottom: f(r.3) };
                    // SAFETY: the box lives through the call.
                    unsafe { self.dc.FillRectangle(&r, &b) };
                } else {
                    let g = self.path(p, *even_odd, true)?;
                    // SAFETY: live objects.
                    unsafe { self.dc.FillGeometry(&g, &b, None) };
                }
            }
            Op::Paint { paint, alpha } => {
                if let Paint::Image { extend: Extend::None, .. } = paint {
                    return self.picture(paint, *alpha);
                }
                let Some(back) = self.base.inverted() else { return Ok(()) };
                let b = self.brush(paint, *alpha, Some(&back))?;
                self.space(&back);
                let r = D2D_RECT_F { left: 0.0, top: 0.0, right: self.size.0 as f32, bottom: self.size.1 as f32 };
                // SAFETY: the box lives through the call.
                unsafe { self.dc.FillRectangle(&r, &b) };
            }
            Op::Stroke { path: p, m, pen, paint } => {
                let b = self.brush(paint, 1.0, Some(m))?;
                let g = self.path(p, false, false)?;
                let s = self.style(pen)?;
                self.space(m);
                // SAFETY: live objects.
                unsafe { self.dc.DrawGeometry(&g, &b, pen.width.max(0.0) as f32, s.as_ref()) };
            }
            Op::Clip { path: p, even_odd } => self.mask(p, *even_odd)?,
            Op::Unclip(n) => self.unmask(*n),
            Op::Glyphs { run, m, paint } => self.glyphs(run, m, paint)?,
            Op::EndPage => {}
            Op::Layer(a) => {
                let far = f32::MAX;
                let l = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: D2D_RECT_F { left: -far, top: -far, right: far, bottom: far },
                    geometricMask: ManuallyDrop::new(None),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: Matrix3x2::identity(),
                    opacity: a.clamp(0.0, 1.0) as f32,
                    opacityBrush: ManuallyDrop::new(None),
                    layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                };
                // SAFETY: the parameters live through the call. The mask list keeps the count for the pop.
                unsafe { self.dc.PushLayer(&l, None) };
                self.masks.push(Mask::Layer);
            }
            Op::EndLayer => self.unmask(1),
        }
        Ok(())
    }

    fn style(&self, p: &Pen) -> Result<Option<ID2D1StrokeStyle>> {
        if p.dash.is_empty() && p.cap == LineCap::Butt && p.join == LineJoin::Miter && (p.miter - 10.0).abs() < 0.01 {
            return Ok(None);
        }
        let cap = match p.cap { LineCap::Butt => D2D1_CAP_STYLE_FLAT, LineCap::Round => D2D1_CAP_STYLE_ROUND, LineCap::Square => D2D1_CAP_STYLE_SQUARE };
        let w = p.width.max(1e-3);
        let mut dash: Vec<f32> = p.dash.iter().map(|d| (d / w) as f32).collect();
        if dash.len() % 2 == 1 {
            dash.extend_from_within(..);
        }
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: match p.join { LineJoin::Miter => D2D1_LINE_JOIN_MITER_OR_BEVEL, LineJoin::Round => D2D1_LINE_JOIN_ROUND, LineJoin::Bevel => D2D1_LINE_JOIN_BEVEL },
            miterLimit: p.miter as f32,
            dashStyle: if dash.is_empty() { D2D1_DASH_STYLE_SOLID } else { D2D1_DASH_STYLE_CUSTOM },
            dashOffset: (p.dash_at / w) as f32,
            transformType: D2D1_STROKE_TRANSFORM_TYPE_NORMAL,
        };
        // SAFETY: the properties and the dashes live through the call.
        unsafe { self.gpu.factory.CreateStrokeStyle(&props, (!dash.is_empty()).then_some(&dash[..]))?.cast().map(Some) }
    }

    fn glyphs(&mut self, run: &GlyphRun, m: &Matrix, paint: &Paint) -> Result<()> {
        let write = self.gpu.write.clone();
        let Some(face) = self.gpu.fonts.face(&write, &run.font) else { return Ok(()) };
        // A leaning font leans round its baseline.
        let m = if run.font.lean { Matrix::multiply(&Matrix::new(1.0, 0.0, -0.2, 1.0, 0.0, 0.0), m) } else { *m };
        let b = self.brush(paint, 1.0, Some(&m))?;
        self.space(&m);
        let ids: Vec<u16> = run.glyphs.iter().map(|g| g.id as u16).collect();
        let steps = vec![0.0f32; ids.len()];
        let places: Vec<DWRITE_GLYPH_OFFSET> = run.glyphs.iter().map(|g| DWRITE_GLYPH_OFFSET { advanceOffset: g.x, ascenderOffset: -g.y }).collect();
        let mut r = DWRITE_GLYPH_RUN {
            fontFace: ManuallyDrop::new(Some(face.face.clone())),
            fontEmSize: run.size,
            glyphCount: ids.len() as u32,
            glyphIndices: ids.as_ptr(),
            glyphAdvances: steps.as_ptr(),
            glyphOffsets: places.as_ptr(),
            isSideways: false.into(),
            bidiLevel: 0,
        };
        let zero = Vector2 { X: 0.0, Y: 0.0 };
        // SAFETY: the arrays have `glyphCount` entries and live until the end of this block.
        unsafe {
            let mut done = false;
            if face.colors {
                if let Ok(w2) = write.cast::<IDWriteFactory2>() {
                    if let Ok(layers) = w2.TranslateColorGlyphRun(0.0, 0.0, &r, None, DWRITE_MEASURING_MODE_NATURAL, None, 0) {
                        while layers.MoveNext().is_ok_and(|b| b.as_bool()) {
                            let l = &*layers.GetCurrentRun()?;
                            let own;
                            // 0xFFFF stands for the colour of the text.
                            let brush = if l.paletteIndex == 0xFFFF {
                                &b
                            } else {
                                own = self.dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: l.runColor.r, g: l.runColor.g, b: l.runColor.b, a: l.runColor.a }, None)?.cast::<ID2D1Brush>()?;
                                &own
                            };
                            self.dc.DrawGlyphRun(Vector2 { X: l.baselineOriginX, Y: l.baselineOriginY }, &l.glyphRun, None, brush, DWRITE_MEASURING_MODE_NATURAL);
                        }
                        done = true;
                    }
                }
            }
            if !done {
                self.dc.DrawGlyphRun(zero, &r, None, &b, DWRITE_MEASURING_MODE_NATURAL);
            }
            ManuallyDrop::drop(&mut r.fontFace);
        }
        Ok(())
    }
}
