//! The widget that a document view draws on by itself. It scrolls with two adjustments, and tells screen readers its text.

use crate::controls::Adjustment;
use crate::object::{new, ObjectExt, ObjectType};
use crate::snapshot::Snapshot;
use crate::value::Value;
use crate::widget::Widget;
use std::cell::Cell;
use std::rc::Rc;
use voffice_gpu::Frame;

crate::class! {
    Canvas: Widget;
}

/// The text of a canvas for screen readers. Offsets are characters.
pub trait Reader {
    fn text(&self) -> String;
    fn caret(&self) -> u32;
    fn selection(&self) -> Option<(u32, u32)>;
}

type Draw = Box<dyn Fn(&Snapshot, f64, f64)>;
type Sized = Box<dyn Fn(f64, f64)>;

impl Canvas {
    pub fn plain() -> Canvas {
        let c: Canvas = new();
        for n in ["h-adj", "v-adj"] {
            let a = Adjustment::plain();
            let (x, y) = (c.downgrade(), c.downgrade());
            a.connect_value_changed(move |_| {
                if let Some(c) = x.upgrade() {
                    c.queue_draw();
                    c.show_bars();
                }
            });
            a.on_notify("upper", move |_| {
                if let Some(c) = y.upgrade() {
                    c.show_bars();
                }
            });
            c.attach(n, a);
        }
        c
    }

    /// The bars of the screen follow the adjustments.
    fn show_bars(&self) {
        let one = |a: Option<Adjustment>| a.map_or(Value::None, |a| Value::List(vec![Value::Num(a.value().round()), Value::Num(a.upper()), Value::Num(a.page_size())].into()));
        self.set("bars", Value::List(vec![one(self.hadjustment()), one(self.vadjustment())].into()));
    }

    pub fn hadjustment(&self) -> Option<Adjustment> {
        self.attached::<Adjustment>("h-adj").map(|a| (*a).clone())
    }
    pub fn vadjustment(&self) -> Option<Adjustment> {
        self.attached::<Adjustment>("v-adj").map(|a| (*a).clone())
    }
    pub fn set_draw(&self, f: impl Fn(&Snapshot, f64, f64) + 'static) {
        self.attach("draw", Box::new(f) as Draw);
        self.queue_draw();
    }
    pub fn set_sized(&self, f: impl Fn(f64, f64) + 'static) {
        self.attach("sized", Box::new(f) as Sized);
    }
    pub(crate) fn sized(&self, w: f64, h: f64) {
        if let Some(f) = self.attached::<Sized>("sized") {
            f(w, h);
        }
    }
    pub fn set_reader(&self, r: Rc<dyn Reader>) {
        self.attach("reader", r);
        self.set("reads", Value::Bool(true));
    }
    pub fn reader(&self) -> Option<Rc<dyn Reader>> {
        self.attached::<Rc<dyn Reader>>("reader").map(|r| (*r).clone())
    }
    /// The adjustments never change, so the function runs once.
    pub fn connect_hadjustment_notify(&self, f: impl Fn(&Canvas)) {
        f(self);
    }
    pub fn connect_vadjustment_notify(&self, f: impl Fn(&Canvas)) {
        f(self);
    }
    pub fn update_contents(&self, _: crate::AccessibleTextContentChange, _: u32, _: u32) {
        self.text_changed();
    }
    pub fn update_caret_position(&self) {
        self.text_changed();
    }
    pub fn update_selection_bound(&self) {
        self.text_changed();
    }
    /// Tells the screen reader that the text or the caret changed.
    pub fn text_changed(&self) {
        // Several come at once.
        if self.part("read-wait", || Cell::new(false)).replace(true) {
            return;
        }
        let me = self.downgrade();
        crate::glib::idle_add_local_once(move || {
            if let Some(c) = me.upgrade() {
                c.part("read-wait", || Cell::new(false)).set(false);
                crate::wire::call("read", serde_json::json!({ "id": c.id() }));
            }
        });
    }
    /// What it shows now. `scale`: pixels for each unit.
    pub fn frame(&self, scale: f64) -> Option<Frame> {
        let (w, h) = self.object().0.size.get();
        if w < 1.0 || h < 1.0 {
            return None;
        }
        let f = self.attached::<Draw>("draw")?;
        let s = Snapshot::new();
        s.scale.set(scale);
        f(&s, w, h);
        Some(s.frame(w, h, self.attached::<Cell<u32>>("back").map_or(0, |b| b.get())))
    }
    /// The colour under everything: alpha, red, green, blue.
    pub fn set_back(&self, c: u32) {
        self.part("back", || Cell::new(0)).set(c);
        self.queue_draw();
    }
}
