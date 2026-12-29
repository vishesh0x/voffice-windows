//! The way between the objects here and the program that shows them. That program gets a list of changes, and gives events.

use crate::object::{Inner, Object, ObjectType};
use crate::value::Value;
use crate::{gdk, glib};
pub use serde_json::{json, Value as Json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::rc::{Rc, Weak};

#[derive(Default)]
struct Wire {
    all: RefCell<HashMap<u64, Weak<Inner>>>,
    fresh: RefCell<BTreeSet<u64>>,
    props: RefCell<BTreeMap<u64, BTreeSet<&'static str>>>,
    kids: RefCell<BTreeSet<u64>>,
    gone: RefCell<Vec<u64>>,
    calls: RefCell<Vec<Json>>,
    draw: RefCell<BTreeSet<u64>>,
    asked: RefCell<HashMap<u64, glib::Asked<Option<Json>>>>,
    pictures: RefCell<HashMap<u64, gdk::Texture>>,
    query: Cell<Option<fn(&str) -> Option<String>>>,
    /// Actions, or the way to them, changed.
    acts: Cell<bool>,
}

thread_local!(static WIRE: Wire = Wire::default());

fn with<T>(f: impl FnOnce(&Wire) -> T) -> Option<T> {
    WIRE.try_with(f).ok()
}

/// `f` answers questions of the screens at once: JSON in, JSON out.
pub fn set_query(f: fn(&str) -> Option<String>) {
    with(|w| w.query.set(Some(f)));
}

pub(crate) fn fresh(o: &Object) {
    with(|w| {
        w.all.borrow_mut().insert(o.id(), Rc::downgrade(&o.0));
        w.fresh.borrow_mut().insert(o.id());
        w.acts.set(true);
    });
}

pub(crate) fn prop(o: &Object, name: &'static str) {
    with(|w| {
        if !w.fresh.borrow().contains(&o.id()) {
            w.props.borrow_mut().entry(o.id()).or_default().insert(name);
        }
        if name == "action" || name == "target" {
            w.acts.set(true);
        }
    });
}

pub(crate) fn kids(o: &Object) {
    with(|w| {
        w.acts.set(true);
        w.kids.borrow_mut().insert(o.id())
    });
}

pub(crate) fn gone(id: u64) {
    with(|w| {
        w.all.borrow_mut().remove(&id);
        w.props.borrow_mut().remove(&id);
        w.kids.borrow_mut().remove(&id);
        w.draw.borrow_mut().remove(&id);
        if !w.fresh.borrow_mut().remove(&id) {
            w.gone.borrow_mut().push(id);
        }
    });
}

pub(crate) fn draw(o: &Object) {
    with(|w| w.draw.borrow_mut().insert(o.id()));
}

pub(crate) fn acts() {
    with(|w| w.acts.set(true));
}

pub fn find(id: u64) -> Option<Object> {
    with(|w| w.all.borrow().get(&id).and_then(Weak::upgrade)).flatten().map(Object)
}

fn all() -> Vec<Object> {
    let mut l: Vec<Object> = with(|w| w.all.borrow().values().filter_map(Weak::upgrade).map(Object).collect()).unwrap_or_default();
    l.sort_by_key(Object::id);
    l
}

pub(crate) fn every<T: ObjectType>() -> Vec<T> {
    use crate::object::Cast;
    all().into_iter().filter_map(|o| o.downcast::<T>().ok()).collect()
}

/// Tells the screens to do something.
pub fn call(name: &str, args: Json) {
    with(|w| w.calls.borrow_mut().push(json!([name, args])));
}

/// Asks the screens something that they know at once.
pub fn query(name: &str, args: Json) -> Option<Json> {
    let f = with(|w| w.query.get()).flatten()?;
    serde_json::from_str(&f(&json!([name, args]).to_string())?).ok()
}

/// Asks the screens something that takes time, as a dialog for files. None: nobody answers, or the user stopped it.
pub fn ask(name: &str, args: Json) -> impl Future<Output = Option<Json>> {
    let (a, r) = glib::reply();
    let id = crate::object::number();
    if with(|w| w.query.get()).flatten().is_some() {
        with(|w| {
            w.asked.borrow_mut().insert(id, a);
            w.calls.borrow_mut().push(json!([name, args, id]));
        });
    } else {
        // In a test nobody is there to answer.
        ASKED.with(|l| l.borrow_mut().push(name.to_string()));
        a.answer(None);
    }
    r
}

thread_local!(static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) });
/// What was asked with nobody there, for the tests.
pub fn unanswered() -> Vec<String> {
    ASKED.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

pub fn answer(id: u64, v: Option<Json>) {
    if let Some(a) = with(|w| w.asked.borrow_mut().remove(&id)).flatten() {
        a.answer(v.filter(|v| !v.is_null()));
    }
}

fn plain(v: &Value) -> Json {
    match v {
        Value::None => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(n) => json!(n),
        Value::Num(n) => json!(n),
        Value::Str(s) => json!(&**s),
        Value::List(l) => Json::Array(l.iter().map(plain).collect()),
        Value::Obj(o) => json!({ "o": o.id() }),
        Value::Any(_) => match v.get::<gdk::Texture>() {
            Ok(t) => {
                let j = json!({ "t": t.id(), "w": t.natural().0, "h": t.natural().1 });
                with(|w| w.pictures.borrow_mut().insert(t.id(), t));
                j
            }
            Err(_) => Json::Null,
        },
    }
}

/// The picture that a change named. The screens take it once.
pub fn picture(id: u64) -> Option<gdk::Texture> {
    with(|w| w.pictures.borrow_mut().remove(&id)).flatten()
}

fn kids_of(o: &Object) -> Json {
    Json::Array(o.0.kids.borrow().iter().map(|(slot, k)| json!([slot, k.id()])).collect())
}

/// All changes since the last call: `n` new, `k` the parts of an object, `p` properties, `c` something to do, `d` draw
/// again, `x` gone.
pub fn changes() -> Option<String> {
    if with(|w| w.acts.replace(false))? {
        crate::widget::sync_actions();
    }
    let mut out: Vec<Json> = Vec::new();
    with(|w| {
        let fresh: Vec<Object> = std::mem::take(&mut *w.fresh.borrow_mut()).into_iter().filter_map(|id| w.all.borrow().get(&id).and_then(Weak::upgrade).map(Object)).collect();
        for o in &fresh {
            let props: serde_json::Map<String, Json> = o.props().iter().map(|(k, v)| (k.to_string(), plain(v))).collect();
            out.push(json!(["n", o.id(), o.0.class.name, props]));
        }
        let mut kids = std::mem::take(&mut *w.kids.borrow_mut());
        kids.extend(fresh.iter().filter(|o| !o.0.kids.borrow().is_empty()).map(Object::id));
        for id in kids {
            if let Some(o) = find(id) {
                out.push(json!(["k", id, kids_of(&o)]));
            }
        }
        for (id, names) in std::mem::take(&mut *w.props.borrow_mut()) {
            if let Some(o) = find(id) {
                let props: serde_json::Map<String, Json> = names.iter().map(|k| (k.to_string(), plain(&o.get(k)))).collect();
                out.push(json!(["p", id, props]));
            }
        }
        for c in std::mem::take(&mut *w.calls.borrow_mut()) {
            out.push(json!(["c", c]));
        }
        for id in std::mem::take(&mut *w.gone.borrow_mut()) {
            out.push(json!(["x", id]));
        }
        let draw = std::mem::take(&mut *w.draw.borrow_mut());
        if !draw.is_empty() {
            out.push(json!(["d", draw]));
        }
    });
    if out.is_empty() { None } else { serde_json::to_string(&out).ok() }
}

/// With nobody who shows the screens, as in the tests: each widget gets a size, and what wants to draw draws.
pub(crate) fn alone() {
    if with(|w| w.query.get().is_some()).unwrap_or(true) {
        return;
    }
    let _ = changes();
    crate::widget::alone();
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn from_base64(t: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(t.len() / 4 * 3);
    let (mut bits, mut n) = (0u32, 0);
    for b in t.bytes().filter(|b| *b != b'=' && !b.is_ascii_whitespace()) {
        bits = bits << 6 | B64.iter().position(|c| *c == b)? as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}
