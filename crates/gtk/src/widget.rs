//! What all parts of a screen have: a place among the others, size, focus, actions and input.

use crate::controls::{Application, Window};
use crate::gdk;
use crate::gio::{ActionMapExt, SimpleAction, SimpleActionGroup};
use crate::glib;
use crate::graphene::{Point, Rect};
use crate::input::Controller;
use crate::object::{new, Cast, IsA, Object, ObjectExt, ObjectType, WeakRef};
use crate::value::{of_object, GString, ToValue, Value};
use crate::wire;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

crate::class! {
    Widget: Object;
    ActionMap: Object;
    Accessible: Object;
}
impl<T: IsA<Widget>> IsA<Accessible> for T {}

/// Numbers for the choices of GTK that go to the screens as words.
macro_rules! words {
    ($($(#[$m:meta])* $n:ident { $($v:ident $w:literal),* $(,)? })*) => { $(
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        $(#[$m])*
        pub enum $n { $($v),* }
        impl ToValue for $n {
            fn to_value(&self) -> Value {
                Value::Str(match self { $($n::$v => $w),* }.into())
            }
        }
        impl crate::value::FromValue for $n {
            fn from_value(v: &Value) -> Option<$n> {
                match v.str()? { $($w => Some($n::$v),)* _ => None }
            }
        }
    )* };
}
pub(crate) use words;

words! {
    Align { Fill "fill", Start "start", End "end", Center "center", Baseline "baseline" }
    Orientation { Horizontal "h", Vertical "v" }
    AccessibleRole { Presentation "none", Img "img", TextBox "text", Status "status", List "list", Heading "heading", TabList "tabs", Tab "tab", Grid "grid", Table "table", Button "button", Group "group", Document "document", Generic "generic", Label "label" }
    AccessibleAnnouncementPriority { Low "low", Medium "medium", High "high" }
    AccessibleTextContentChange { Insert "insert", Remove "remove" }
    Overflow { Visible "visible", Hidden "hidden" }
    DirectionType { TabForward "tab", TabBackward "back", Down "down", Up "up", Left "left", Right "right" }
}

/// The name of the pointer that a widget shows.
#[derive(Clone)]
pub struct CursorName(pub String);
impl ToValue for CursorName {
    fn to_value(&self) -> Value {
        self.0.to_value()
    }
}

pub mod accessible {
    pub enum Property<'a> {
        Label(&'a str),
        Description(&'a str),
        MultiLine(bool),
        ReadOnly(bool),
    }
    pub enum State {
        Selected(Option<bool>),
    }
}

/// The settings of the person.
pub struct Settings;
impl Settings {
    fn ask(k: &str) -> Option<serde_json::Value> {
        wire::query("setting", json!({ "name": k }))
    }
    pub fn is_gtk_enable_animations(&self) -> bool {
        Settings::ask("animations").and_then(|v| v.as_bool()).unwrap_or(true)
    }
    pub fn is_gtk_cursor_blink(&self) -> bool {
        self.gtk_cursor_blink_time() > 0
    }
    /// A whole blink: there and gone.
    pub fn gtk_cursor_blink_time(&self) -> i32 {
        Settings::ask("blink").and_then(|v| v.as_i64()).unwrap_or(1060) as i32
    }
}

pub struct FrameClock;
impl FrameClock {
    /// Microseconds.
    pub fn frame_time(&self) -> i64 {
        thread_local!(static START: std::time::Instant = std::time::Instant::now());
        START.with(|s| s.elapsed().as_micros() as i64) + 1
    }
}

type Groups = RefCell<Vec<(String, Object)>>;
type Controllers = RefCell<Vec<Controller>>;
/// What a click on the widget has as its answer from the layout: the natural size at the last measure.
type Natural = Cell<(f64, f64)>;

macro_rules! ints {
    ($($get:ident $set:ident $name:literal;)*) => { $(
        pub fn $get(&self) -> i32 { self.get($name).int().unwrap_or(0) as i32 }
        pub fn $set(&self, v: i32) { self.set($name, v.to_value()); }
    )* };
}

impl Widget {
    // ------------------------------------------------------------ the tree

    pub(crate) fn put_kid(&self, slot: &'static str, k: &impl IsA<Widget>) {
        let n = self.0 .0.kids.borrow().len();
        self.put_kid_at(slot, k, n);
    }

    pub(crate) fn put_kid_at(&self, slot: &'static str, k: &impl IsA<Widget>, at: usize) {
        let k: &Widget = k.upcast_ref();
        k.leave();
        let mut l = self.0 .0.kids.borrow_mut();
        let at = at.min(l.len());
        l.insert(at, (slot, k.object().clone()));
        drop(l);
        k.0 .0.parent.replace(Rc::downgrade(&self.0 .0));
        wire::kids(self.object());
    }

    /// The only part at a place: a new one takes the place of the old one.
    pub(crate) fn set_kid(&self, slot: &'static str, k: Option<&Widget>) {
        if let (Some(old), Some(k)) = (self.kid(slot), k) {
            if old == *k {
                return;
            }
        }
        if let Some(old) = self.kid(slot) {
            old.leave();
        }
        if let Some(k) = k {
            self.put_kid(slot, k);
        }
    }

    pub(crate) fn kid(&self, slot: &str) -> Option<Widget> {
        self.0 .0.kids.borrow().iter().find(|k| k.0 == slot).map(|k| Widget(k.1.clone()))
    }

    pub(crate) fn kids(&self) -> Vec<Widget> {
        self.0 .0.kids.borrow().iter().map(|k| Widget(k.1.clone())).collect()
    }

    /// Out of its parent.
    pub(crate) fn leave(&self) {
        if let Some(p) = self.parent() {
            let old = {
                let mut l = p.0 .0.kids.borrow_mut();
                l.iter().position(|k| k.1 == *self.object()).map(|i| l.remove(i))
            };
            drop(old);
            wire::kids(p.object());
            self.0 .0.parent.replace(Default::default());
        }
    }

    pub fn unparent(&self) {
        self.leave();
    }
    pub fn set_parent(&self, p: &impl IsA<Widget>) {
        p.upcast_ref::<Widget>().put_kid("float", self);
    }
    pub fn parent(&self) -> Option<Widget> {
        self.0 .0.parent.borrow().upgrade().map(|p| Widget(Object(p)))
    }
    pub fn first_child(&self) -> Option<Widget> {
        self.0 .0.kids.borrow().first().map(|k| Widget(k.1.clone()))
    }
    pub fn last_child(&self) -> Option<Widget> {
        self.0 .0.kids.borrow().last().map(|k| Widget(k.1.clone()))
    }
    pub fn next_sibling(&self) -> Option<Widget> {
        let p = self.parent()?;
        let l = p.0 .0.kids.borrow();
        let i = l.iter().position(|k| k.1 == *self.object())?;
        l.get(i + 1).map(|k| Widget(k.1.clone()))
    }
    pub fn is_ancestor(&self, a: &impl IsA<Widget>) -> bool {
        let mut p = self.parent();
        while let Some(w) = p {
            if w == *a.upcast_ref::<Widget>() {
                return true;
            }
            p = w.parent();
        }
        false
    }
    pub(crate) fn chain(&self) -> Vec<Widget> {
        let mut l = vec![self.clone()];
        while let Some(p) = l.last().and_then(Widget::parent) {
            l.push(p);
        }
        l
    }
    /// The window that it is in.
    pub fn root(&self) -> Option<Widget> {
        self.chain().into_iter().find(|w| w.is::<Window>())
    }
    pub(crate) fn window(&self) -> Option<Window> {
        self.root().and_then(|w| w.downcast::<Window>().ok())
    }

    // ------------------------------------------------------------ looks

    ints! {
        margin_start set_margin_start "margin-start"; margin_end set_margin_end "margin-end"; margin_top set_margin_top "margin-top"; margin_bottom set_margin_bottom "margin-bottom";
        width_request set_width_request "width-request"; height_request set_height_request "height-request";
    }
    pub fn set_size_request(&self, w: i32, h: i32) {
        self.set_width_request(w);
        self.set_height_request(h);
    }
    pub fn set_hexpand(&self, v: bool) {
        self.set("hexpand", v.to_value());
    }
    pub fn set_vexpand(&self, v: bool) {
        self.set("vexpand", v.to_value());
    }
    pub fn set_halign(&self, v: Align) {
        self.set("halign", v.to_value());
    }
    pub fn set_valign(&self, v: Align) {
        self.set("valign", v.to_value());
    }
    pub fn set_visible(&self, v: bool) {
        self.set("visible", v.to_value());
    }
    pub fn get_visible(&self) -> bool {
        self.get("visible").bool().unwrap_or(true)
    }
    /// It and all that it is in.
    pub fn is_visible(&self) -> bool {
        self.chain().iter().all(|w| if w.is::<Window>() { w.flag("shown") } else { w.get_visible() })
    }
    pub fn is_mapped(&self) -> bool {
        self.root().is_some() && self.is_visible()
    }
    pub fn set_sensitive(&self, v: bool) {
        self.set("sensitive", v.to_value());
    }
    pub fn is_sensitive(&self) -> bool {
        self.chain().iter().all(|w| w.get("sensitive").bool().unwrap_or(true)) && self.get("allowed").bool().unwrap_or(true)
    }
    pub fn set_can_target(&self, v: bool) {
        self.set("can-target", v.to_value());
    }
    pub fn set_focusable(&self, v: bool) {
        self.set("focusable", v.to_value());
    }
    pub fn set_focus_on_click(&self, v: bool) {
        self.set("focus-on-click", v.to_value());
    }
    pub fn set_overflow(&self, v: Overflow) {
        self.set("overflow", v.to_value());
    }
    pub fn set_widget_name(&self, v: &str) {
        self.set("name", v.to_value());
    }
    pub fn set_tooltip_text(&self, v: Option<&str>) {
        self.set("tooltip", v.to_value());
    }
    pub fn tooltip_text(&self) -> Option<GString> {
        self.get("tooltip").str().map(Into::into)
    }
    pub fn set_has_tooltip(&self, v: bool) {
        self.set("has-tooltip", v.to_value());
    }
    pub fn set_cursor_from_name(&self, n: Option<&str>) {
        self.set("cursor", n.to_value());
    }
    pub fn set_cursor(&self, c: Option<&CursorName>) {
        self.set("cursor", c.to_value());
    }

    fn classes(&self) -> Vec<String> {
        self.get("classes").str().unwrap_or("").split_whitespace().map(String::from).collect()
    }
    pub fn add_css_class(&self, c: &str) {
        let mut l = self.classes();
        if !l.iter().any(|x| x == c) {
            l.push(c.into());
            self.set("classes", l.join(" ").to_value());
        }
    }
    pub fn remove_css_class(&self, c: &str) {
        let mut l = self.classes();
        l.retain(|x| x != c);
        self.set("classes", l.join(" ").to_value());
    }
    pub fn has_css_class(&self, c: &str) -> bool {
        self.classes().iter().any(|x| x == c)
    }

    pub fn update_property(&self, l: &[accessible::Property<'_>]) {
        for p in l {
            match p {
                accessible::Property::Label(t) => self.set("a-label", t.to_value()),
                accessible::Property::Description(t) => self.set("a-description", t.to_value()),
                accessible::Property::MultiLine(b) => self.set("a-lines", b.to_value()),
                accessible::Property::ReadOnly(b) => self.set("a-read-only", b.to_value()),
            };
        }
    }
    pub fn update_state(&self, l: &[accessible::State]) {
        for accessible::State::Selected(b) in l {
            self.set("a-selected", b.unwrap_or(false).to_value());
        }
    }
    /// Words for the screen reader, without a change on the screen.
    pub fn announce(&self, t: &str, _: AccessibleAnnouncementPriority) {
        wire::call("say", json!({ "id": self.id(), "text": t }));
    }

    // ------------------------------------------------------------ place and size

    pub fn width(&self) -> i32 {
        self.0 .0.size.get().0 as i32
    }
    pub fn height(&self) -> i32 {
        self.0 .0.size.get().1 as i32
    }
    pub fn scale_factor(&self) -> f64 {
        self.root().map_or(1.0, |w| w.get("scale").num().unwrap_or(1.0))
    }
    pub(crate) fn set_natural(&self, w: f64, h: f64) {
        self.part::<Natural>("natural", Natural::default).set((w, h));
    }
    /// (least, natural, -1, -1), as the last layout found it.
    pub fn measure(&self, o: Orientation, _: i32) -> (i32, i32, i32, i32) {
        let (w, h) = self.attached::<Natural>("natural").map_or((120.0, 32.0), |n| n.get());
        let n = if o == Orientation::Horizontal { w } else { h }.ceil() as i32;
        (n, n, -1, -1)
    }
    pub fn queue_draw(&self) {
        wire::draw(self.object());
    }
    pub fn queue_allocate(&self) {
        wire::call("layout", json!({ "id": self.id() }));
    }
    pub fn queue_resize(&self) {
        self.queue_allocate();
    }
    pub fn compute_bounds(&self, to: &impl IsA<Widget>) -> Option<Rect> {
        let v = wire::query("bounds", json!({ "id": self.id(), "to": to.object().id() }))?;
        let n = |i: usize| v[i].as_f64().map(|v| v as f32);
        Some(Rect::new(n(0)?, n(1)?, n(2)?, n(3)?))
    }
    pub fn compute_point(&self, to: &impl IsA<Widget>, p: &Point) -> Option<Point> {
        let r = self.compute_bounds(to)?;
        Some(Point::new(r.x() + p.x(), r.y() + p.y()))
    }

    // ------------------------------------------------------------ focus

    pub fn grab_focus(&self) -> bool {
        // An entry of a list or a form gives it to the part that takes text.
        if let Some(w) = self.window() {
            w.set_focus_now(Some(self));
        }
        wire::call("focus", json!({ "id": self.id() }));
        true
    }
    pub fn has_focus(&self) -> bool {
        self.window().and_then(|w| w.focus_now()).is_some_and(|f| f == *self)
    }
    /// The part of it on the way to the focus.
    pub fn focus_child(&self) -> Option<Widget> {
        let f = self.window()?.focus_now()?.chain();
        let i = f.iter().position(|w| w == self)?;
        f.get(i.checked_sub(1)?).cloned()
    }
    pub fn is_focus(&self) -> bool {
        self.has_focus()
    }
    pub fn child_focus(&self, d: DirectionType) -> bool {
        wire::call("move-focus", json!({ "id": self.id(), "to": d.to_value().str() }));
        true
    }
    pub fn activate(&self) -> bool {
        crate::front::press(self);
        true
    }

    // ------------------------------------------------------------ actions

    pub fn insert_action_group(&self, prefix: &str, g: Option<&SimpleActionGroup>) {
        let l = self.part::<Groups>("groups", Groups::default);
        l.borrow_mut().retain(|x| x.0 != prefix);
        if let Some(g) = g {
            l.borrow_mut().push((prefix.into(), g.object().clone()));
        }
        wire::acts();
    }
    pub fn set_action_name(&self, a: Option<&str>) {
        self.set("action", a.to_value());
    }
    pub fn set_action_target_value(&self, v: Option<&Value>) {
        self.set("target", v.cloned().unwrap_or_default());
    }
    pub fn set_detailed_action_name(&self, a: &str) {
        let (a, t) = crate::gio::detailed(a);
        self.set("action", a.to_value());
        self.set("target", t);
    }
    /// The action with a name such as "win.save", from here up to the window and the program.
    pub(crate) fn find_action(&self, full: &str) -> Option<SimpleAction> {
        let (prefix, name) = full.split_once('.')?;
        for w in self.chain() {
            if let Some(g) = w.attached::<Groups>("groups") {
                if let Some(o) = g.borrow().iter().find(|g| g.0 == prefix) {
                    if let Some(a) = SimpleActionGroup::wrap(o.1.clone()).lookup_action(name) {
                        return Some(a);
                    }
                }
            }
            // A menu or a dialog of its own hangs on another widget.
            if let Some(a) = w.attached::<WeakRef<Widget>>("above").and_then(|p| p.upgrade()).and_then(|p| p.find_action(full)) {
                return Some(a);
            }
        }
        if prefix == "app" { Application::the().and_then(|a| a.lookup_action(name)) } else { None }
    }
    pub fn activate_action(&self, full: &str, v: Option<&Value>) -> Result<(), glib::Error> {
        let a = self.find_action(full).ok_or_else(|| glib::Error::new("no such command"))?;
        a.activate(v);
        Ok(())
    }

    // ------------------------------------------------------------ the rest

    pub fn add_controller(&self, c: impl IsA<Controller>) {
        let c: Controller = c.upcast();
        c.attach("widget", self.downgrade());
        self.part::<Controllers>("controllers", Controllers::default).borrow_mut().push(c.clone());
        // The screens send only the input that somebody wants.
        let mut l: Vec<String> = self.get("input").str().unwrap_or("").split_whitespace().map(String::from).collect();
        let k = c.kind();
        if !k.is_empty() && !l.iter().any(|x| x == k) {
            l.push(k.into());
            self.set("input", l.join(" ").to_value());
        }
    }
    /// The last one that was added comes first, as in GTK.
    pub(crate) fn controllers(&self) -> Vec<Controller> {
        self.attached::<Controllers>("controllers").map(|l| l.borrow().iter().rev().cloned().collect()).unwrap_or_default()
    }
    pub fn settings(&self) -> Settings {
        Settings
    }
    pub fn display(&self) -> gdk::Display {
        gdk::Display
    }
    pub fn clipboard(&self) -> gdk::Clipboard {
        gdk::Clipboard::new(false)
    }
    pub fn primary_clipboard(&self) -> gdk::Clipboard {
        gdk::Clipboard::new(true)
    }
    pub fn add_tick_callback(&self, f: impl Fn(&Widget, &FrameClock) -> glib::ControlFlow + 'static) {
        let me = self.downgrade();
        glib::tick(move || me.upgrade().map_or(glib::ControlFlow::Break, |w| f(&w, &FrameClock)));
    }
    pub fn connect_map(&self, f: impl Fn(&Widget) + 'static) {
        self.on("map", move |w, _| {
            f(w);
            Value::None
        });
    }
    pub fn connect_destroy(&self, f: impl Fn(&Widget) + 'static) {
        self.on("destroy", move |w, _| {
            f(w);
            Value::None
        });
    }
    pub fn connect_show(&self, f: impl Fn(&Self) + 'static) {
        self.on("show", move |w, _| {
            f(w);
            Value::None
        });
    }
    pub fn create_pango_layout(&self, t: Option<&str>) -> pango::Layout {
        let l = pango::Layout::new(&pango::Context::default());
        l.set_text(t.unwrap_or(""));
        l
    }
}

/// Buttons and menus follow their actions: what cannot run is grey, and what is on is down.
pub(crate) fn sync_actions() {
    for w in wire::every::<Widget>() {
        let name = w.get("action");
        let Some(name) = name.str().filter(|n| !n.is_empty()) else { continue };
        if w.root().is_none() {
            continue;
        }
        let a = w.find_action(name);
        w.set("allowed", a.as_ref().is_some_and(SimpleAction::is_enabled).to_value());
        if let Some(s) = a.and_then(|a| a.state()) {
            let on = match &s {
                Value::Bool(b) => *b,
                s => *s == w.get("target"),
            };
            w.set("active", on.to_value());
        }
    }
}

/// Gives each widget a size and lets it draw, for the tests.
pub(crate) fn alone() {
    use crate::canvas::Canvas;
    for w in wire::every::<Widget>() {
        let win = w.is::<Window>();
        if !w.is_mapped() || w.width() != 0 && !win {
            continue;
        }
        let size = if win {
            (w.get("default-width").num().unwrap_or(800.0), w.get("default-height").num().unwrap_or(600.0))
        } else if w.is::<Canvas>() {
            let q = |n: &str| w.get(n).num().filter(|v| *v > 0.0);
            (q("width-request").unwrap_or(900.0), q("height-request").unwrap_or(620.0))
        } else {
            (120.0, 32.0)
        };
        crate::front::sized(&w, size.0, size.1);
    }
    for c in wire::every::<Canvas>() {
        if c.is_mapped() {
            let _ = c.frame(1.0);
        }
    }
}

#[allow(unused)]
pub(crate) fn make<T: ObjectType>() -> T {
    new()
}
#[allow(unused)]
pub(crate) fn as_value(w: &impl ObjectType) -> Value {
    of_object(w)
}
