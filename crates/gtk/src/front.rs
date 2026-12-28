//! What the program that shows the screens calls: events of the controls, sizes, keys and the pointer.

use crate::canvas::Canvas;
use crate::controls::*;
use crate::dialogs::{AlertDialog, Answer, Dialog};
use crate::gdk::{Key, ModifierType};
use crate::gio::{Entry as Line, Menu};
use crate::input;
use crate::object::{Cast, Object, ObjectType};
use crate::text::TextView;
use crate::value::{ToValue, Value};
use crate::widget::Widget;
use crate::wire;
use serde_json::{json, Value as Json};
use std::cell::Cell;

thread_local! {
    static EVENT: Cell<bool> = const { Cell::new(false) };
}

/// The change comes from the screens, so they know it already.
pub(crate) fn from_front() -> bool {
    EVENT.with(Cell::get)
}

pub(crate) fn nobody() -> bool {
    wire::query("here", json!({})).is_none()
}

/// A click, as with the mouse.
pub(crate) fn press(w: &Widget) {
    if !w.is_sensitive() {
        return;
    }
    if let Some(a) = w.downcast_ref::<Answer>() {
        return a.press();
    }
    let action = w.words("action");
    if let Some(t) = w.downcast_ref::<ToggleButton>() {
        if action.is_empty() {
            t.set_active(!t.is_active());
            t.emit("toggled", &[]);
        }
    } else if let Some(c) = w.downcast_ref::<CheckButton>() {
        let on = action.is_empty() && (!c.is_active() || c.get("group") == Value::None && !c.flag("grouped"));
        if on {
            check(c, !c.is_active());
        }
    } else if let Some(s) = w.downcast_ref::<SwitchRow>() {
        s.set_active(!s.is_active());
    } else if let Some(m) = w.downcast_ref::<MenuButton>() {
        return if m.is_active() { m.popdown() } else { m.popup() };
    } else if let Some(r) = w.downcast_ref::<ListBoxRow>() {
        return row(r);
    } else if let Some(e) = w.downcast_ref::<Entry>() {
        e.emit("activate", &[]);
        return;
    }
    w.emit("clicked", &[]);
    if !action.is_empty() {
        if let Some(a) = w.find_action(&action) {
            a.activate(Some(&w.get("target")).filter(|v| **v != Value::None));
        }
        // The state of the action decides how the button looks, also when it did not change.
        w.notify("active");
        wire::prop(w, "active");
    }
}

/// Of a group of buttons only one is on.
fn check(c: &CheckButton, on: bool) {
    let head = c.get("group").get::<CheckButton>().unwrap_or_else(|_| c.clone());
    if on {
        for o in wire::every::<CheckButton>() {
            if o != *c && (o == head || o.get("group") == head.to_value()) && o.is_active() {
                o.set_active(false);
                o.emit("toggled", &[]);
            }
        }
    }
    c.set_active(on);
    c.emit("toggled", &[]);
}

/// A row that was clicked or got Enter.
fn row(r: &ListBoxRow) {
    let Some(p) = r.parent() else { return };
    if let Some(l) = p.downcast_ref::<ListBox>() {
        if l.get("selection").str() != Some("none") && r.get("selectable") != Value::Bool(false) {
            l.select_row(Some(r));
        }
        if r.get("activatable") != Value::Bool(false) {
            l.emit("row-activated", &[r.to_value()]);
        }
    }
    r.emit("activated", &[]);
}

pub(crate) fn sized(w: &Widget, width: f64, height: f64) {
    let old = w.object().0.size.replace((width, height));
    if old == (width, height) {
        return;
    }
    breakpoints(w, width, height);
    if let Some(c) = w.downcast_ref::<Canvas>() {
        c.sized(width, height);
        c.queue_draw();
    }
    if w.is::<DrawingArea>() {
        w.queue_draw();
    }
    w.emit("resized", &[]);
}

/// A window or a dialog shows for the first time.
pub(crate) fn mapped(w: &Widget) {
    for k in all_in(w) {
        k.emit("map", &[]);
    }
}

fn f(v: &Json, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Json, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}

/// An event of a widget. Gives true when somebody used it and the screens must not.
pub fn event(id: u64, name: &str, v: &Json) -> bool {
    let Some(o) = wire::find(id) else { return false };
    EVENT.with(|e| e.set(true));
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            EVENT.with(|e| e.set(false));
        }
    }
    let _done = Done;
    let w = Widget::wrap(o);
    if let Some(m) = v["mods"].as_u64() {
        input::set_state(ModifierType(m as u32));
    }
    match name {
        "click" => press(&w),
        "text" => text(&w, v),
        "enter" => enter(&w),
        "apply" => {
            w.emit("apply", &[]);
        }
        "stop" => {
            w.emit("stop-search", &[]);
        }
        "active" => {
            w.put("active", v["on"].as_bool().unwrap_or(false).to_value(), false);
            if w.is::<MenuButton>() && v["on"] == false {
                w.emit("closed", &[]);
                if let Some(p) = w.kid("popover") {
                    p.emit("closed", &[]);
                }
            }
        }
        "selected" => {
            w.put("selected", (f(v, "at") as u32).to_value(), false);
        }
        "value" => {
            w.put("value", f(v, "to").to_value(), false);
        }
        "expanded" => {
            w.put("expanded", v["on"].as_bool().unwrap_or(false).to_value(), false);
        }
        "switched" => {
            w.put("active", v["on"].as_bool().unwrap_or(false).to_value(), false);
        }
        "page" => {
            w.put("shown-child", s(v, "to").to_value(), false);
        }
        "picked" => {
            w.emit("picked", &[s(v, "text").to_value()]);
        }
        "select-row" => {
            if let Some(l) = w.downcast_ref::<ListBox>() {
                l.select_row(l.row_at_index(f(v, "at") as i32).as_ref());
            }
        }
        "side" => {
            w.put("side-shown", v["on"].as_bool().unwrap_or(false).to_value(), false);
        }
        "back" => {
            w.put("content-shown", false.to_value(), false);
        }
        "position" => {
            w.put("position", (f(v, "to") as i32).to_value(), false);
        }
        "desk" => {
            if let Some(c) = w.downcast_ref::<Canvas>() {
                c.set_back(v["to"].as_u64().unwrap_or(0) as u32);
            }
        }
        "size" => sized(&w, f(v, "w"), f(v, "h")),
        "scale" => {
            w.put("scale", f(v, "to").to_value(), false);
            for c in wire::every::<Canvas>() {
                c.queue_draw();
            }
        }
        "focus" => {
            if let Some(win) = w.window() {
                win.set_focus_now(Some(&w));
            }
        }
        "unfocus" => {
            if let Some(win) = w.window().filter(|x| x.focus_now().as_ref() == Some(&w)) {
                win.set_focus_now(None);
            }
        }
        "window-active" => {
            if let Some(win) = w.downcast_ref::<Window>() {
                win.became_active();
            }
        }
        "fullscreen" => {
            w.put("fullscreen", v["on"].as_bool().unwrap_or(false).to_value(), false);
        }
        "close" => {
            if let Some(d) = w.downcast_ref::<Dialog>() {
                d.close();
            } else if let Some(win) = w.downcast_ref::<Window>() {
                win.close();
            }
        }
        "closed" => {
            w.emit("closed", &[]);
        }
        "opened" => {
            if let Some(b) = w.downcast_ref::<MenuButton>() {
                b.put("active", true.to_value(), false);
                if let Some(p) = b.kid("popover") {
                    p.emit("show", &[]);
                }
            } else {
                w.emit("show", &[]);
            }
        }
        // An item of a menu: the action and its target.
        "menu" => {
            let target = v["target"].as_str().map_or(Value::None, |t| t.to_value());
            let from = above(&w).unwrap_or_else(|| w.clone());
            if let Some(a) = from.find_action(s(v, "action")) {
                a.activate(Some(&target).filter(|v| **v != Value::None));
            }
        }
        "scroll" => {
            let set = |a: Option<Adjustment>, k: &str| {
                if let (Some(a), Some(x)) = (a, v[k].as_f64()) {
                    a.set_value(x);
                }
            };
            if let Some(c) = w.downcast_ref::<Canvas>() {
                set(c.hadjustment(), "x");
                set(c.vadjustment(), "y");
            } else if let Some(sw) = w.downcast_ref::<ScrolledWindow>() {
                for (a, at, all, page) in [(sw.hadjustment(), "x", "aw", "w"), (sw.vadjustment(), "y", "ah", "h")] {
                    a.put("upper", f(v, all).to_value(), false);
                    a.put("page", f(v, page).to_value(), false);
                    a.put("value", f(v, at).to_value(), false);
                }
            }
        }
        "press" => return input::press(&w, &input::Point { x: f(v, "x"), y: f(v, "y"), button: f(v, "button") as u32, clicks: f(v, "clicks") as i32 }),
        "enter-pointer" => input::motion(&w, f(v, "x"), f(v, "y"), true),
        "move" => input::motion(&w, f(v, "x"), f(v, "y"), false),
        "leave" => input::leave(&w),
        "release" => input::release(&w, f(v, "x"), f(v, "y")),
        "wheel" => return input::wheel(&w, f(v, "dx"), f(v, "dy"), v["fine"] == true),
        "zoom" => input::zoom(&w, f(v, "scale"), f(v, "x"), f(v, "y"), v["first"] == true),
        "key" => {
            let Some(win) = w.downcast_ref::<Window>() else { return false };
            let key = match v["char"].as_str().and_then(|c| c.chars().next()) {
                Some(c) => Key::from_char(c),
                None => Key(f(v, "key") as u32),
            };
            let m = ModifierType(f(v, "mods") as u32);
            if input::key(win, key, m, v["late"] == true) {
                return true;
            }
            // A letter that came to the window and not to the field of the view goes into the text all the same.
            let c = v["char"].as_str().filter(|_| v["late"].is_null() && !m.intersects(ModifierType::CONTROL_MASK | ModifierType::ALT_MASK));
            let im = win.focus_now().and_then(|w| w.attached::<input::IMMulticontext>("im"));
            let (Some(c), Some(im)) = (c, im) else { return false };
            im.emit("commit", &[c.to_value()]);
            return true;
        }
        "commit" => {
            if let Some(im) = w.attached::<input::IMMulticontext>("im") {
                im.set("preedit", "".to_value());
                im.emit("commit", &[s(v, "text").to_value()]);
            }
        }
        "preedit" => {
            if let Some(im) = w.attached::<input::IMMulticontext>("im") {
                im.set("preedit", s(v, "text").to_value());
                im.emit("preedit", &[]);
            }
        }
        "drag-over" | "drag-leave" | "drop" => {
            let files = v["files"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(crate::gio::File::for_path)).collect());
            let what = match name {
                "drag-over" => "enter",
                "drag-leave" => "leave",
                n => n,
            };
            return input::drop(&w, what, f(v, "x"), f(v, "y"), files);
        }
        _ => {}
    }
    false
}

/// The widget that a floating menu belongs to.
fn above(w: &Widget) -> Option<Widget> {
    if w.is::<PopoverMenu>() { w.parent() } else { None }
}

fn text(w: &Widget, v: &Json) {
    if let Some(t) = w.downcast_ref::<TextView>() {
        let to = f(v, "to") as i32;
        t.buffer().typed(v["text"].as_str(), v["from"].as_f64().map_or(to, |x| x as i32), to);
        if let Some(x) = v["text"].as_str() {
            t.put("text", x.to_value(), false);
        }
        return;
    }
    if let Some(t) = v["text"].as_str() {
        if w.put("text", t.to_value(), false) {
            w.emit("changed", &[]);
            w.emit("search-changed", &[]);
        }
    }
}

/// Enter in a field: the field first, then the button that Enter presses in this dialog or window.
fn enter(w: &Widget) {
    let used = w.object().has_hook("activate");
    w.emit("activate", &[]);
    if w.flag("default-key") || !used {
        let d = w.chain().into_iter().find(|p| p.is::<Dialog>()).and_then(|d| d.downcast::<Dialog>().ok());
        let b = match &d {
            Some(d) => d.default_widget(),
            None => w.window().and_then(|x| x.default_widget()),
        };
        if let Some(b) = b.filter(|_| w.flag("default-key")) {
            press(&b);
        }
    }
}

// ---------------------------------------------------------------- questions of the screens

fn lines(from: &Widget, m: &Menu) -> Json {
    let l: Vec<Json> = m
        .entries()
        .borrow()
        .iter()
        .map(|e| match e {
            Line::Item { label, action, target } => {
                let a = from.find_action(action);
                let state = a.as_ref().and_then(|a| a.state());
                let on = match &state {
                    Some(Value::Bool(b)) => Some(*b),
                    Some(s) => Some(s == target),
                    None => None,
                };
                json!({ "label": label.replace("__", "\u{1}").replace('_', "").replace('\u{1}', "_"), "action": action, "target": target.str(), "enabled": a.is_some_and(|a| a.is_enabled()), "on": on, "one": state.is_some_and(|s| s.bool().is_none()), "keys": input::shown_keys(from, action, target) })
            }
            Line::Part { title, menu, sub } => json!({ "title": title, "sub": sub, "items": lines(from, menu) }),
        })
        .collect();
    Json::Array(l)
}

/// Answers a question about a widget: the lines of its menu, the place of a part, the text for a screen reader.
pub fn answer(id: u64, what: &str, v: &Json) -> Json {
    let Some(w) = wire::find(id).map(Widget::wrap) else { return Json::Null };
    match what {
        "menu" => {
            let from = above(&w).unwrap_or_else(|| w.clone());
            w.attached::<Menu>("menu").map_or(Json::Null, |m| lines(&from, &m))
        }
        "place" => {
            let Some(o) = w.downcast_ref::<Overlay>() else { return Json::Null };
            let Some(k) = wire::find(f(v, "id") as u64).map(Widget::wrap) else { return Json::Null };
            k.set_natural(f(v, "w"), f(v, "h"));
            w.object().0.size.set((f(v, "all-w"), f(v, "all-h")));
            o.place_of(&k).map_or(Json::Null, |r| json!([r.x(), r.y(), r.width(), r.height()]))
        }
        "text" => {
            let Some(r) = w.downcast_ref::<Canvas>().and_then(|c| c.reader()) else { return Json::Null };
            json!({ "text": r.text(), "caret": r.caret(), "selection": r.selection() })
        }
        _ => Json::Null,
    }
}

/// The pixels of a drawing area: its surface.
pub fn pixels(id: u64, w: f64, h: f64, scale: f64) -> Option<cairo::ImageSurface> {
    let o: Object = wire::find(id)?;
    o.downcast_ref::<DrawingArea>()?.pixels(w, h, scale)
}

/// The frame of a canvas.
pub fn frame(id: u64, scale: f64) -> Option<voffice_gpu::Frame> {
    let o: Object = wire::find(id)?;
    o.downcast_ref::<Canvas>()?.frame(scale)
}

/// Gives the answer of an alert, for the tests.
pub fn respond(d: &AlertDialog, id: &str) {
    d.respond(id);
}
