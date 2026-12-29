//! What a view draws: pieces that stay the same for a while, and what lies over them.

use crate::gdk::{Texture, RGBA};
use crate::graphene::{Point, Rect};
use crate::gsk::ScalingFilter;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use voffice_gpu::{Frame, Item, Sheet};

pub struct Snapshot {
    cr: cairo::Context,
    /// The last context that `append_cairo` gave: what it drew goes in before the next thing.
    lent: RefCell<Option<cairo::Context>>,
    /// Which of the open pushes are layers.
    layers: RefCell<Vec<bool>>,
    items: RefCell<Vec<Item>>,
    /// The last whole picture.
    whole: RefCell<Option<Texture>>,
    /// Pixels of the screen for each unit, for a thing that must know it.
    pub scale: Cell<f64>,
}

impl Snapshot {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Snapshot {
        Snapshot { cr: cairo::Context::recording(), lent: RefCell::default(), layers: RefCell::default(), items: RefCell::default(), whole: RefCell::default(), scale: Cell::new(1.0) }
    }
    fn settle(&self) {
        if let Some(c) = self.lent.take() {
            self.cr.show_scene(&c.take());
        }
    }
    pub fn push_clip(&self, r: &Rect) {
        self.save();
        self.layers.borrow_mut().push(false);
        self.cr.rectangle(r.x().into(), r.y().into(), r.width().into(), r.height().into());
        self.cr.clip();
    }
    /// What comes until the next `pop` shows through.
    pub fn push_opacity(&self, a: f64) {
        self.save();
        self.cr.begin_layer(a);
        self.layers.borrow_mut().push(true);
    }
    pub fn pop(&self) {
        self.settle();
        if self.layers.borrow_mut().pop() == Some(true) {
            self.cr.end_layer();
        }
        self.restore();
    }
    pub fn save(&self) {
        self.settle();
        let _ = self.cr.save();
    }
    pub fn restore(&self) {
        self.settle();
        let _ = self.cr.restore();
    }
    pub fn translate(&self, p: &Point) {
        self.settle();
        self.cr.translate(p.x().into(), p.y().into());
    }
    pub fn rotate(&self, degrees: f32) {
        self.settle();
        self.cr.rotate(f64::from(degrees).to_radians());
    }
    pub fn scale(&self, x: f32, y: f32) {
        self.settle();
        self.cr.scale(x.into(), y.into());
    }
    pub fn append_color(&self, c: &RGBA, r: &Rect) {
        self.settle();
        self.cr.set_source_rgba(c.red().into(), c.green().into(), c.blue().into(), c.alpha().into());
        self.cr.rectangle(r.x().into(), r.y().into(), r.width().into(), r.height().into());
        let _ = self.cr.fill();
    }
    /// A new context for drawing. The box is only a hint.
    pub fn append_cairo(&self, _: &Rect) -> cairo::Context {
        self.settle();
        let c = cairo::Context::recording();
        self.lent.replace(Some(c.clone()));
        c
    }
    /// A picture with another size of its own. Only for a snapshot that has one picture.
    pub fn to_paintable(self, size: Option<&crate::graphene::Size>) -> Option<Texture> {
        let t = self.whole.take()?;
        Some(size.map_or(t.clone(), |s| t.with_size(s.width(), s.height())))
    }
    pub fn append_texture(&self, t: &Texture, r: &Rect) {
        self.append_scaled_texture(t, ScalingFilter::Linear, r);
    }
    pub fn append_scaled_texture(&self, t: &Texture, f: ScalingFilter, r: &Rect) {
        let Some(s) = t.surface() else { return };
        if t.width() == 0 || t.height() == 0 {
            return;
        }
        self.whole.replace(Some(t.clone()));
        self.save();
        self.cr.translate(r.x().into(), r.y().into());
        self.cr.scale(f64::from(r.width()) / f64::from(t.width()), f64::from(r.height()) / f64::from(t.height()));
        let p = cairo::SurfacePattern::create(&s);
        p.set_filter(if f == ScalingFilter::Nearest { cairo::Filter::Nearest } else { cairo::Filter::Good });
        let _ = self.cr.set_source(&p);
        let _ = self.cr.paint();
        self.restore();
    }
    /// A page or a slide that looks the same while its key is the same, so its pixels stay on the graphics card.
    /// `rect` is its place, and `zoom` the units here for each unit of the scene.
    pub fn append_sheet(&self, key: u64, rect: (f64, f64, f64, f64), zoom: f64, scene: Rc<cairo::Scene>) {
        self.settle();
        let mut l = self.items.borrow_mut();
        l.push(Item::Scene(self.cr.cut()));
        l.push(Item::Sheet(Sheet { key, scene, x: rect.0, y: rect.1, w: rect.2, h: rect.3, zoom }));
    }
    pub fn frame(self, w: f64, h: f64, back: u32) -> Frame {
        self.settle();
        let mut items = self.items.into_inner();
        items.push(Item::Scene(self.cr.take()));
        items.retain(|i| !matches!(i, Item::Scene(s) if s.ops.is_empty()));
        Frame { w, h, back, items }
    }
}
