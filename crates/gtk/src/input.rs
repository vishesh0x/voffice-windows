//! Keys, the pointer, touch and drops: who hears them, and in which order.

use crate::controls::{Application, Window};
use crate::gdk::{DragAction, FileList, Key, ModifierType, Rectangle, ScrollUnit};
use crate::glib::{Propagation, Type};
use crate::object::{new, Builder, Cast, IsA, Object, ObjectExt, ObjectType, WeakRef};
use crate::value::{GString, ToValue, Value};
use crate::widget::{words, Widget};
use crate::wire;
use serde_json::json;
use std::cell::{Cell, RefCell};

crate::class! {
    Controller: Object;
    EventControllerKey: Controller;
    EventControllerMotion: Controller;
    EventControllerScroll: Controller;
    EventControllerFocus: Controller;
    ShortcutController: Controller;
    GestureClick: Controller;
    GestureDrag: Controller;
    GestureZoom: Controller;
    DropTarget: Controller;
    IMMulticontext: Object;
    Shortcut: Object;
}

words! {
    PropagationPhase { Capture "capture", Bubble "bubble", Target "target", None "none" }
    EventSequenceState { None "none", Claimed "claimed", Denied "denied" }
}

thread_local!(static STATE: Cell<ModifierType> = const { Cell::new(ModifierType(0)) });

pub(crate) fn set_state(m: ModifierType) {
    STATE.with(|s| s.set(m));
}

macro_rules! news {
    ($($n:ident)*) => { $( impl $n {
        #[allow(clippy::new_without_default)]
        pub fn new() -> $n { new() }
    } )* };
}
news! { EventControllerKey EventControllerMotion EventControllerFocus ShortcutController GestureClick GestureDrag GestureZoom IMMulticontext }

impl Controller {
    /// The kind of input that the screens must send for it.
    pub(crate) fn kind(&self) -> &'static str {
        if self.is::<GestureClick>() || self.is::<GestureDrag>() {
            "press"
        } else if self.is::<EventControllerMotion>() {
            "move"
        } else if self.is::<EventControllerScroll>() {
            "wheel"
        } else if self.is::<GestureZoom>() {
            "zoom"
        } else if self.is::<DropTarget>() {
            "drop"
        } else if self.is::<EventControllerFocus>() {
            ""
        } else {
            "key"
        }
    }
    pub fn widget(&self) -> Option<Widget> {
        self.attached::<WeakRef<Widget>>("widget").and_then(|w| w.upgrade())
    }
    pub fn set_propagation_phase(&self, p: PropagationPhase) {
        self.set("phase", p.to_value());
    }
    fn captures(&self) -> bool {
        self.get("phase").str() == Some("capture")
    }
    pub fn current_event_state(&self) -> ModifierType {
        STATE.with(Cell::get)
    }
    pub fn set_button(&self, b: u32) {
        self.set("button", b.to_value());
    }
    pub fn current_button(&self) -> u32 {
        self.number("now-button") as u32
    }
    pub fn set_state(&self, s: EventSequenceState) {
        self.set("state", s.to_value());
    }
    fn claimed(&self) -> bool {
        self.get("state").str() == Some("claimed")
    }
    fn takes(&self, button: u32) -> bool {
        let b = self.get("button").int().unwrap_or(1);
        b == 0 || b == i64::from(button)
    }
    pub fn point(&self, _: Option<()>) -> Option<(f64, f64)> {
        pair(&self.get("now"))
    }
}

fn pair(v: &Value) -> Option<(f64, f64)> {
    match v {
        Value::List(l) => Some((l.first()?.num()?, l.get(1)?.num()?)),
        _ => None,
    }
}
fn at(x: f64, y: f64) -> Value {
    Value::List(vec![Value::Num(x), Value::Num(y)].into())
}
fn n(a: &[Value], i: usize) -> f64 {
    a.get(i).and_then(Value::num).unwrap_or(0.0)
}

/// A function that gets numbers.
macro_rules! numbers {
    ($($t:ident { $($f:ident $n:literal ($($a:ident $i:literal $k:ty),*);)* })*) => { $( impl $t { $(
        pub fn $f(&self, f: impl Fn(&$t $(, $k)*) + 'static) {
            self.on($n, move |o, a| { let _ = a; f(o $(, n(a, $i) as $k)*); Value::None });
        }
    )* } )* };
}
numbers! {
    EventControllerMotion { connect_enter "enter" (x 0 f64, y 1 f64); connect_motion "motion" (x 0 f64, y 1 f64); connect_leave "leave" (); }
    EventControllerFocus { connect_enter "enter" (); connect_leave "leave" (); }
    GestureClick { connect_pressed "pressed" (k 0 i32, x 1 f64, y 2 f64); connect_released "released" (k 0 i32, x 1 f64, y 2 f64); }
    GestureDrag { connect_drag_begin "begin" (x 0 f64, y 1 f64); connect_drag_update "update" (x 0 f64, y 1 f64); connect_drag_end "end" (x 0 f64, y 1 f64); }
    GestureZoom { connect_scale_changed "scale" (k 0 f64); }
}
impl GestureZoom {
    pub fn connect_begin(&self, f: impl Fn(&GestureZoom, Option<&()>) + 'static) {
        self.on("begin", move |z, _| {
            f(z, None);
            Value::None
        });
    }
    pub fn bounding_box_center(&self) -> Option<(f64, f64)> {
        pair(&self.get("now"))
    }
}
impl GestureClick {
    pub fn builder() -> Builder<GestureClick> {
        Builder(new())
    }
}
impl GestureDrag {
    pub fn start_point(&self) -> Option<(f64, f64)> {
        pair(&self.get("start"))
    }
    pub fn offset(&self) -> Option<(f64, f64)> {
        pair(&self.get("offset"))
    }
}

#[derive(Clone, Copy)]
pub struct EventControllerScrollFlags;
impl EventControllerScrollFlags {
    pub const VERTICAL: EventControllerScrollFlags = EventControllerScrollFlags;
    pub const BOTH_AXES: EventControllerScrollFlags = EventControllerScrollFlags;
}
impl EventControllerScroll {
    pub fn new(_: EventControllerScrollFlags) -> EventControllerScroll {
        new()
    }
    pub fn unit(&self) -> ScrollUnit {
        if self.flag("fine") { ScrollUnit::Surface } else { ScrollUnit::Wheel }
    }
    /// `f(controller, dx, dy)`: one step of the wheel is 1; a touch pad gives units of the screen.
    pub fn connect_scroll(&self, f: impl Fn(&EventControllerScroll, f64, f64) -> Propagation + 'static) {
        self.on("scroll", move |c, a| Value::Bool(f(c, n(a, 0), n(a, 1)).is_stop()));
    }
}

impl EventControllerKey {
    /// `f(controller, key, code, modifiers)`.
    pub fn connect_key_pressed(&self, f: impl Fn(&EventControllerKey, Key, u32, ModifierType) -> Propagation + 'static) {
        self.on("key", move |c, a| Value::Bool(f(c, Key(n(a, 0) as u32), 0, ModifierType(n(a, 1) as u32)).is_stop()));
    }
    /// The letter of this key goes to a text that has the focus from now on.
    pub fn forward(&self, t: &crate::text::TextView) {
        if let Some(c) = Key(self.number("last") as u32).to_unicode() {
            t.buffer().insert_at_cursor(&c.to_string());
        }
    }
    pub fn set_im_context(&self, im: Option<&IMMulticontext>) {
        if let Some(im) = im {
            self.attach("im", im.clone());
        }
    }
    pub fn im_context(&self) -> Option<IMMulticontext> {
        self.attached::<IMMulticontext>("im").map(|i| (*i).clone())
    }
}

/// The way of the system to write letters that no key has.
impl IMMulticontext {
    pub fn set_client_widget(&self, w: Option<&impl IsA<Widget>>) {
        if let Some(w) = w {
            let w: &Widget = w.upcast_ref();
            w.attach("im", self.clone());
            w.set("writes", true.to_value());
            self.attach("widget", w.downgrade());
        }
    }
    fn say(&self, what: &str, v: serde_json::Value) {
        if let Some(w) = self.attached::<WeakRef<Widget>>("widget").and_then(|w| w.upgrade()) {
            wire::call(what, json!({ "id": w.id(), "v": v }));
        }
    }
    pub fn connect_commit(&self, f: impl Fn(&IMMulticontext, &str) + 'static) {
        self.on("commit", move |i, a| {
            f(i, a.first().and_then(Value::str).unwrap_or(""));
            Value::None
        });
    }
    pub fn connect_preedit_changed(&self, f: impl Fn(&IMMulticontext) + 'static) {
        self.on("preedit", move |i, _| {
            f(i);
            Value::None
        });
    }
    /// The text that is not final yet, and the place of the caret in it.
    pub fn preedit_string(&self) -> (GString, pango::AttrList, i32) {
        let t = self.words("preedit");
        let at = t.chars().count() as i32;
        (t, pango::AttrList::new(), at)
    }
    pub fn set_cursor_location(&self, r: &Rectangle) {
        self.say("caret", json!([r.x(), r.y(), r.width(), r.height()]));
    }
    pub fn reset(&self) {
        if !self.words("preedit").is_empty() {
            self.set("preedit", "".to_value());
            self.say("im-reset", json!(true));
        }
    }
    pub fn focus_in(&self) {}
    pub fn focus_out(&self) {}
}

// ---------------------------------------------------------------- shortcuts

/// A key with its modifiers, as "<Control><Shift>z".
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trigger {
    pub key: Key,
    pub mods: ModifierType,
}

impl Trigger {
    pub fn parse(t: &str) -> Option<Trigger> {
        let (mut mods, mut rest) = (ModifierType(0), t);
        while let Some((m, r)) = rest.strip_prefix('<').and_then(|r| r.split_once('>')) {
            mods |= match m {
                "Control" | "Ctrl" | "Primary" => ModifierType::CONTROL_MASK,
                "Shift" => ModifierType::SHIFT_MASK,
                "Alt" => ModifierType::ALT_MASK,
                _ => ModifierType::SUPER_MASK,
            };
            rest = r;
        }
        Some(Trigger { key: Key::from_name(rest)?, mods })
    }
    pub fn fits(&self, k: Key, m: ModifierType) -> bool {
        let all = ModifierType(1 | 4 | 8 | 64);
        let m = m & all;
        if self.key.to_lower() == k.to_lower() && self.mods == m {
            return true;
        }
        // A sign that needs Shift on this keyboard, as "+".
        self.key == k && k.to_unicode().is_some_and(|c| !c.is_alphanumeric()) && (self.mods | ModifierType::SHIFT_MASK) == m && !self.mods.contains(ModifierType::SHIFT_MASK)
    }
    pub fn label(&self) -> String {
        let mut out = String::new();
        for (m, n) in [(ModifierType::CONTROL_MASK, "Ctrl+"), (ModifierType::ALT_MASK, "Alt+"), (ModifierType::SHIFT_MASK, "Shift+"), (ModifierType::SUPER_MASK, "Win+")] {
            if self.mods.contains(m) {
                out += n;
            }
        }
        out + &self.key.label()
    }
}

pub struct ShortcutTrigger;
impl ShortcutTrigger {
    pub fn parse_string(t: &str) -> Option<Trigger> {
        Trigger::parse(t)
    }
}
pub struct NamedAction;
impl NamedAction {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(n: &str) -> String {
        n.into()
    }
}
impl Shortcut {
    pub fn new(t: Option<Trigger>, a: Option<String>) -> Shortcut {
        let s: Shortcut = new();
        s.attach("trigger", t);
        s.set("action", a.to_value());
        s
    }
    pub fn set_arguments(&self, v: Option<&Value>) {
        self.set("target", v.cloned().unwrap_or_default());
    }
}
type Shortcuts = RefCell<Vec<Shortcut>>;
impl ShortcutController {
    pub fn add_shortcut(&self, s: Shortcut) {
        self.part::<Shortcuts>("shortcuts", Shortcuts::default).borrow_mut().push(s);
    }
    fn key(&self, on: &Widget, k: Key, m: ModifierType) -> bool {
        let Some(l) = self.attached::<Shortcuts>("shortcuts") else { return false };
        let hit = l.borrow().iter().find(|s| s.attached::<Option<Trigger>>("trigger").is_some_and(|t| t.is_some_and(|t| t.fits(k, m)))).cloned();
        let Some(s) = hit else { return false };
        let name = s.words("action");
        let Some(a) = on.find_action(&name).filter(|a| a.is_enabled()) else { return false };
        a.activate(Some(&s.get("target")).filter(|v| **v != Value::None));
        true
    }
}

/// The keys that a person can press for an action, for the menus.
pub(crate) fn shown_keys(from: &Widget, action: &str, target: &Value) -> Option<String> {
    let (name, t) = (action, target);
    let full = match t.str() {
        Some(t) => format!("{name}::{t}"),
        None => name.to_string(),
    };
    if let Some(k) = Application::the().and_then(|a| a.accels().iter().find(|x| x.1 == full).map(|x| x.0.label())) {
        return Some(k);
    }
    let win = from.window()?;
    let mut hit = None;
    for w in crate::controls::all_in(&win) {
        for c in w.controllers().iter().filter_map(|c| c.downcast_ref::<ShortcutController>()) {
            let Some(l) = c.attached::<Shortcuts>("shortcuts") else { continue };
            for s in l.borrow().iter().filter(|s| *s.words("action") == *name && s.get("target") == *t) {
                hit = s.attached::<Option<Trigger>>("trigger").and_then(|t| *t).map(|t| t.label());
                break;
            }
        }
        if hit.is_some() {
            break;
        }
    }
    hit
}

// ---------------------------------------------------------------- the way of a key

fn give_key(w: &Widget, k: Key, m: ModifierType, capture: bool) -> bool {
    for c in w.controllers() {
        if c.captures() != capture {
            continue;
        }
        if let Some(s) = c.downcast_ref::<ShortcutController>() {
            if s.key(w, k, m) {
                return true;
            }
        } else if c.is::<EventControllerKey>() && c.set("last", k.0.to_value()) | true && c.emit("key", &[k.0.to_value(), m.0.to_value()]) == Value::Bool(true) {
            return true;
        }
    }
    false
}

/// A key comes to a window. `late`: the control with the focus had it first and did not use it.
pub(crate) fn key(win: &Window, k: Key, m: ModifierType, late: bool) -> bool {
    set_state(m);
    let focus = win.focus_now().filter(|f| f.is_ancestor(win) && f.is_mapped()).unwrap_or_else(|| win.clone().upcast());
    let chain = focus.chain();
    if !late {
        // A dialog keeps the keys of the program away from what lies under it.
        let dialog = win.visible_dialog();
        for (t, a) in Application::the().map(|a| a.accels()).unwrap_or_default() {
            if !t.fits(k, m) {
                continue;
            }
            let (name, target) = crate::gio::detailed(&a);
            if dialog.is_some() && name != "app.quit" {
                continue;
            }
            if let Some(a) = focus.find_action(&name).filter(|a| a.is_enabled()) {
                a.activate(Some(&target).filter(|v| **v != Value::None));
                return true;
            }
        }
        if chain.iter().rev().any(|w| give_key(w, k, m, true)) {
            return true;
        }
        // The controls of the system get it now; what we draw ourselves does not wait for them.
        if !own(&focus) {
            return false;
        }
    }
    for w in &chain {
        if give_key(w, k, m, false) {
            return true;
        }
    }
    // A letter in a window with a search field.
    if let Some(e) = win.get("typing-to").get::<crate::controls::SearchEntry>().ok().filter(|e| !late || !e.has_focus()) {
        let plain = !m.intersects(ModifierType::CONTROL_MASK | ModifierType::ALT_MASK);
        if let Some(c) = k.to_unicode().filter(|c| plain && !c.is_whitespace() && !e.has_focus() && !takes_text(&focus)) {
            let t = format!("{}{c}", e.text());
            e.grab_focus();
            e.set_text(&t);
            e.set_position(t.chars().count() as i32);
            return true;
        }
    }
    false
}

fn takes_text(w: &Widget) -> bool {
    use crate::controls::{Entry, EntryRow, SpinRow};
    w.is::<Entry>() || w.is::<EntryRow>() || w.is::<SpinRow>() || w.is::<crate::text::TextView>()
}

/// Widgets that Voffice draws itself.
fn own(w: &Widget) -> bool {
    w.is::<crate::canvas::Canvas>() || w.is::<crate::controls::DrawingArea>()
}

/// Tells the controllers which part has the focus now.
pub(crate) fn focus_moved(old: Option<&Widget>, new: Option<&Widget>) {
    let (a, b) = (old.map(Widget::chain).unwrap_or_default(), new.map(Widget::chain).unwrap_or_default());
    for (l, other, what) in [(&a, &b, "leave"), (&b, &a, "enter")] {
        for w in l.iter().filter(|w| !other.contains(w)) {
            for c in w.controllers().iter().filter(|c| c.is::<EventControllerFocus>()) {
                c.emit(what, &[]);
            }
        }
    }
}

// ---------------------------------------------------------------- the pointer

pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
    pub button: u32,
    pub clicks: i32,
}

pub(crate) fn press(w: &Widget, p: &Point) -> bool {
    let mut claimed = false;
    for c in w.controllers().iter().filter(|c| c.kind() == "press" && c.takes(p.button)) {
        c.set("state", Value::None);
        c.set("now-button", p.button.to_value());
        c.set("start", at(p.x, p.y));
        c.set("offset", at(0.0, 0.0));
        c.set("now", at(p.x, p.y));
        c.set("held", true.to_value());
        if c.is::<GestureDrag>() {
            c.emit("begin", &[Value::Num(p.x), Value::Num(p.y)]);
        } else {
            c.set("clicks", p.clicks.to_value());
            c.emit("pressed", &[p.clicks.to_value(), Value::Num(p.x), Value::Num(p.y)]);
        }
        claimed |= c.claimed();
    }
    claimed
}

pub(crate) fn motion(w: &Widget, x: f64, y: f64, first: bool) {
    let l = w.controllers();
    for c in l.iter().filter(|c| c.is::<EventControllerMotion>()) {
        c.emit(if first { "enter" } else { "motion" }, &[Value::Num(x), Value::Num(y)]);
    }
    for c in l.iter().filter(|c| c.is::<GestureDrag>() && c.flag("held")) {
        let (sx, sy) = pair(&c.get("start")).unwrap_or_default();
        c.set("offset", at(x - sx, y - sy));
        c.set("now", at(x, y));
        c.emit("update", &[Value::Num(x - sx), Value::Num(y - sy)]);
    }
}

pub(crate) fn leave(w: &Widget) {
    for c in w.controllers().iter().filter(|c| c.is::<EventControllerMotion>()) {
        c.emit("leave", &[]);
    }
}

pub(crate) fn release(w: &Widget, x: f64, y: f64) {
    for c in w.controllers().iter().filter(|c| c.kind() == "press" && c.flag("held")) {
        c.set("held", false.to_value());
        c.set("now", at(x, y));
        if c.is::<GestureDrag>() {
            let (sx, sy) = pair(&c.get("start")).unwrap_or_default();
            c.set("offset", at(x - sx, y - sy));
            c.emit("end", &[Value::Num(x - sx), Value::Num(y - sy)]);
        } else {
            c.emit("released", &[c.get("clicks"), Value::Num(x), Value::Num(y)]);
        }
    }
}

pub(crate) fn wheel(w: &Widget, dx: f64, dy: f64, fine: bool) -> bool {
    for capture in [true, false] {
        for c in w.controllers().iter().filter(|c| c.is::<EventControllerScroll>() && c.captures() == capture) {
            c.set("fine", fine.to_value());
            if c.emit("scroll", &[Value::Num(dx), Value::Num(dy)]) == Value::Bool(true) {
                return true;
            }
        }
    }
    false
}

/// Two fingers: `scale` is from the start of the gesture.
pub(crate) fn zoom(w: &Widget, scale: f64, x: f64, y: f64, first: bool) {
    for c in w.controllers().iter().filter(|c| c.is::<GestureZoom>()) {
        c.set("now", at(x, y));
        if first {
            c.emit("begin", &[]);
        }
        c.emit("scale", &[Value::Num(scale)]);
    }
}

// ---------------------------------------------------------------- drops

impl DropTarget {
    pub fn new(_: Type, _: DragAction) -> DropTarget {
        new()
    }
    pub fn connect_enter(&self, f: impl Fn(&DropTarget, f64, f64) -> DragAction + 'static) {
        self.on("enter", move |t, a| {
            f(t, n(a, 0), n(a, 1));
            Value::None
        });
    }
    pub fn connect_leave(&self, f: impl Fn(&DropTarget) + 'static) {
        self.on("leave", move |t, _| {
            f(t);
            Value::None
        });
    }
    pub fn connect_drop(&self, f: impl Fn(&DropTarget, &Value, f64, f64) -> bool + 'static) {
        self.on("drop", move |t, a| Value::Bool(f(t, a.first().unwrap_or(&Value::None), n(a, 1), n(a, 2))));
    }
}

pub(crate) fn drop(w: &Widget, what: &str, x: f64, y: f64, files: Option<Vec<crate::gio::File>>) -> bool {
    let v = files.map_or(Value::None, |l| Value::Any(std::rc::Rc::new(FileList::new(l))));
    let mut any = false;
    for c in w.controllers().iter().filter(|c| c.is::<DropTarget>()) {
        let r = if what == "drop" { c.emit(what, &[v.clone(), Value::Num(x), Value::Num(y)]) } else { c.emit(what, &[Value::Num(x), Value::Num(y)]) };
        any |= r == Value::Bool(true);
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_have_names_and_fit() {
        let t = Trigger::parse("<Control><Shift>z").unwrap();
        let (c, s) = (ModifierType::CONTROL_MASK, ModifierType::SHIFT_MASK);
        assert!(t.fits(Key::from_char('Z'), c | s) && t.fits(Key::from_char('z'), c | s) && !t.fits(Key::from_char('z'), c));
        assert_eq!(t.label(), "Ctrl+Shift+Z");
        // Shift is part of the sign "+" on most keyboards.
        let p = Trigger::parse("<Control>plus").unwrap();
        assert!(p.fits(Key::plus, c | s) && p.fits(Key::plus, c));
        assert_eq!(Trigger::parse("<Shift>F3").unwrap().label(), "Shift+F3");
        assert!(Trigger::parse("<Control>nothing").is_none());
    }
}
