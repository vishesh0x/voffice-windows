//! The widget that every document view draws on: it scrolls, calls a drawing function with the part that shows, and tells
//! screen readers the text.

use gtk::glib;
use gtk::prelude::*;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;

pub use gtk::canvas::Reader;

/// What a canvas remembers between two layouts.
#[derive(Default)]
struct State {
    content: Cell<(f64, f64)>,
    /// The width of the view when the pages were set.
    seen: Cell<f64>,
    /// The scroll place to use as soon as the content is large enough.
    wish: Cell<Option<(f64, f64)>>,
}

#[derive(Clone)]
pub struct Canvas {
    it: gtk::canvas::Canvas,
    state: Rc<State>,
}

impl Deref for Canvas {
    type Target = gtk::canvas::Canvas;
    fn deref(&self) -> &gtk::canvas::Canvas {
        &self.it
    }
}
impl ObjectType for Canvas {
    fn class() -> &'static gtk::object::Class {
        gtk::canvas::Canvas::class()
    }
    fn object(&self) -> &glib::Object {
        self.it.object()
    }
    fn wrap(o: glib::Object) -> Canvas {
        let state = o.part("state", State::default);
        Canvas { it: gtk::canvas::Canvas::wrap(o), state }
    }
    fn wrap_ref(_: &glib::Object) -> &Canvas {
        unreachable!("a canvas is not a view of its object")
    }
}
impl IsA<gtk::Widget> for Canvas {}

impl Canvas {
    pub fn new(role: gtk::AccessibleRole, label: &str) -> Canvas {
        let c = Canvas::wrap(gtk::canvas::Canvas::plain().object().clone());
        c.set("role", role.to_value());
        c.set_focusable(true);
        c.set_hexpand(true);
        c.set_vexpand(true);
        c.update_property(&[gtk::accessible::Property::Label(&crate::i18n::t(label))]);
        c
    }

    /// The place for the canvas in a window. It has its own bars, so nothing goes round it.
    pub fn scroller(&self) -> gtk::Widget {
        self.set("scrolls", true.to_value());
        self.it.clone().upcast()
    }

    /// `f(snapshot, width, height)` draws the visible part; `scroll` tells where that part is.
    pub fn on_draw(&self, f: impl Fn(&gtk::Snapshot, f64, f64) + 'static) {
        self.set_draw(f);
        // The first layout can come when nobody listens for the size.
        let me = self.downgrade();
        self.set_sized(move |_, _| {
            if let Some(c) = me.upgrade() {
                c.adjust();
            }
        });
    }

    /// Called with the new size of the widget, before it draws.
    pub fn on_resize(&self, f: impl Fn(f64, f64) + 'static) {
        let me = self.downgrade();
        self.set_sized(move |w, h| {
            // The view may ask for another content size here (a page that fits the window), so it comes first.
            f(w, h);
            if let Some(c) = me.upgrade() {
                c.adjust();
            }
        });
    }

    fn adjust(&self) {
        let (w, h) = (f64::from(self.width()), f64::from(self.height()));
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let (cw, ch) = self.state.content.get();
        let set = |a: Option<gtk::Adjustment>, content: f64, view: f64, wish: Option<f64>| {
            if let Some(a) = a {
                let v = wish.unwrap_or(a.value()).clamp(0.0, (content - view).max(0.0));
                a.configure(v, 0.0, content.max(view), 40.0, (view - 40.0).max(1.0), view);
            }
        };
        let wish = self.state.wish.take();
        set(self.hadjustment(), cw, w, wish.map(|p| p.0));
        set(self.vadjustment(), ch, h, wish.map(|p| p.1));
    }

    pub fn set_content(&self, w: f64, h: f64) {
        if self.state.content.replace((w, h)) != (w, h) {
            self.adjust();
        }
        self.queue_draw();
    }

    /// The same for pages: what is in the middle from left to right stays there, and new pages start in the middle.
    pub fn set_pages(&self, w: f64, h: f64) {
        let old = self.state.content.get().0;
        let view = f64::from(self.width());
        let seen = self.state.seen.replace(view);
        let at = self.scroll().0;
        self.set_content(w, h);
        if view > 0.0 && (old, seen) != (w, view) {
            let mid = if old <= seen || seen <= 0.0 { 0.5 } else { (at + seen / 2.0) / old };
            if let Some(a) = self.hadjustment() {
                a.set_value(mid * w - view / 2.0);
            }
        }
    }

    pub fn scroll(&self) -> (f64, f64) {
        let v = |a: Option<gtk::Adjustment>| a.map_or(0.0, |a| a.value().round());
        (v(self.hadjustment()), v(self.vadjustment()))
    }

    pub fn scroll_to(&self, x: f64, y: f64) {
        if self.width() == 0 {
            self.state.wish.set(Some((x, y)));
            return;
        }
        if let Some(a) = self.hadjustment() {
            a.set_value(x);
        }
        if let Some(a) = self.vadjustment() {
            a.set_value(y);
        }
    }

    /// Scrolls just enough to show a box of the content.
    pub fn reveal(&self, x: f64, y: f64, w: f64, h: f64, margin: f64) {
        let (sx, sy) = self.scroll();
        let near = |s: f64, view: f64, a: f64, size: f64| {
            if size + 2.0 * margin >= view || a - margin < s {
                (a - margin).max(0.0)
            } else if a + size + margin > s + view {
                a + size + margin - view
            } else {
                s
            }
        };
        if self.width() == 0 {
            self.state.wish.set(Some(((x - margin).max(0.0), (y - margin).max(0.0))));
            return;
        }
        let nx = near(sx, f64::from(self.width()), x, w);
        let ny = near(sy, f64::from(self.height()), y, h);
        if (nx, ny) != (sx, sy) {
            self.scroll_to(nx, ny);
        }
    }

    /// Ctrl and the wheel, or two fingers: `f(factor, x, y)` with the point that must stay in place.
    pub fn on_zoom(&self, f: impl Fn(f64, f64, f64) + 'static) {
        let f = Rc::new(f);
        let at = Rc::new(Cell::new((0.0, 0.0)));
        let m = gtk::EventControllerMotion::new();
        let p = at.clone();
        m.connect_motion(move |_, x, y| p.set((x, y)));
        self.add_controller(m);
        let s = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        s.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (g, p) = (f.clone(), at.clone());
        s.connect_scroll(move |c, _, dy| {
            if !c.current_event_state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                return glib::Propagation::Proceed;
            }
            let (x, y) = p.get();
            let step = if c.unit() == gtk::gdk::ScrollUnit::Wheel { dy * 0.1 } else { dy * 0.005 };
            g((-step).exp(), x, y);
            glib::Propagation::Stop
        });
        self.add_controller(s);
        let z = gtk::GestureZoom::new();
        let last = Rc::new(Cell::new(1.0));
        let l = last.clone();
        z.connect_begin(move |_, _| l.set(1.0));
        z.connect_scale_changed(move |z, scale| {
            let (x, y) = z.bounding_box_center().unwrap_or(at.get());
            f(scale / last.replace(scale), x, y);
        });
        self.add_controller(z);
    }
}
