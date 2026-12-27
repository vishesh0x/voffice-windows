//! Objects with properties, signals and a parent: what GObject is for GTK.

use crate::value::{FromValue, GString, ToValue, Value};
use crate::wire;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::ptr::NonNull;
use std::rc::{Rc, Weak};

#[derive(Debug)]
pub struct Class {
    pub name: &'static str,
    pub parent: Option<&'static Class>,
}

impl Class {
    pub fn is(&self, other: &Class) -> bool {
        let mut c = Some(self);
        while let Some(k) = c {
            if std::ptr::eq(k, other) || k.name == other.name {
                return true;
            }
            c = k.parent;
        }
        false
    }
}

type Hook = Rc<dyn Fn(&[Value]) -> Value>;

struct Hooked {
    id: u64,
    /// The name of a signal, or of a property with "notify::" before it.
    name: String,
    f: Hook,
}

pub(crate) struct Inner {
    pub id: u64,
    pub class: &'static Class,
    props: RefCell<HashMap<&'static str, Value>>,
    hooks: RefCell<Vec<Hooked>>,
    /// The parts of a widget, each with the name of its place.
    pub kids: RefCell<Vec<(&'static str, Object)>>,
    pub parent: RefCell<Weak<Inner>>,
    pub any: RefCell<HashMap<&'static str, Rc<dyn Any>>>,
    pub size: Cell<(f64, f64)>,
    pub widget: bool,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if self.widget {
            wire::gone(self.id);
        }
    }
}

thread_local!(static NEXT: Cell<u64> = const { Cell::new(1) });

pub(crate) fn number() -> u64 {
    NEXT.with(|n| {
        let v = n.get();
        n.set(v + 1);
        v
    })
}

#[repr(transparent)]
#[derive(Clone)]
pub struct Object(pub(crate) Rc<Inner>);

pub static OBJECT: Class = Class { name: "Object", parent: None };

/// Every type of object. Each one is an [`Object`] and nothing more.
pub trait ObjectType: Clone + 'static {
    fn class() -> &'static Class;
    fn object(&self) -> &Object;
    fn wrap(o: Object) -> Self;
    fn wrap_ref(o: &Object) -> &Self;
}

/// `Self` is a `T`, or a kind of `T`.
pub trait IsA<T: ObjectType>: ObjectType {}

impl ObjectType for Object {
    fn class() -> &'static Class {
        &OBJECT
    }
    fn object(&self) -> &Object {
        self
    }
    fn wrap(o: Object) -> Object {
        o
    }
    fn wrap_ref(o: &Object) -> &Object {
        o
    }
}
impl<T: ObjectType> IsA<Object> for T {}

impl PartialEq for Object {
    fn eq(&self, o: &Object) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}
impl Eq for Object {}
impl std::hash::Hash for Object {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.id.hash(h);
    }
}
impl fmt::Debug for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.0.class.name, self.0.id)
    }
}

/// Makes a type of object: its name, its parent, and all types over it.
#[macro_export]
macro_rules! class {
    (@isa $name:ident Object) => {};
    (@isa $name:ident $parent:ident) => {
        impl $crate::object::IsA<$parent> for $name {}
    };
    ($($name:ident : $parent:ident $(, $over:ident)*;)*) => { $(
        #[repr(transparent)]
        #[derive(Clone, PartialEq, Eq, Hash, Debug)]
        pub struct $name($parent);
        impl std::ops::Deref for $name {
            type Target = $parent;
            fn deref(&self) -> &$parent {
                &self.0
            }
        }
        impl $crate::object::ObjectType for $name {
            fn class() -> &'static $crate::object::Class {
                static PARENT: std::sync::OnceLock<$crate::object::Class> = std::sync::OnceLock::new();
                PARENT.get_or_init(|| $crate::object::Class { name: stringify!($name), parent: Some(<$parent as $crate::object::ObjectType>::class()) })
            }
            fn object(&self) -> &$crate::object::Object {
                $crate::object::ObjectType::object(&self.0)
            }
            fn wrap(o: $crate::object::Object) -> Self {
                $name(<$parent as $crate::object::ObjectType>::wrap(o))
            }
            fn wrap_ref(o: &$crate::object::Object) -> &Self {
                // SAFETY: every class is a transparent wrapper of its parent, down to `Object`.
                unsafe { &*std::ptr::from_ref(o).cast::<Self>() }
            }
        }
        impl $crate::object::IsA<$name> for $name {}
        $crate::class!(@isa $name $parent);
        $(impl $crate::object::IsA<$over> for $name {})*
        impl AsRef<$name> for $name {
            fn as_ref(&self) -> &$name {
                self
            }
        }
        impl $crate::value::ToValue for $name {
            fn to_value(&self) -> $crate::value::Value {
                $crate::value::of_object(self)
            }
        }
        impl $crate::value::FromValue for $name {
            fn from_value(v: &$crate::value::Value) -> Option<$name> {
                use $crate::object::Cast;
                match v {
                    $crate::value::Value::Obj(o) => o.clone().downcast::<$name>().ok(),
                    _ => None,
                }
            }
        }
    )* };
}

pub fn new<T: ObjectType>() -> T {
    let class = T::class();
    let widget = class.is(crate::Widget::class());
    let o = Object(Rc::new(Inner {
        id: number(),
        class,
        props: RefCell::default(),
        hooks: RefCell::default(),
        kids: RefCell::default(),
        parent: RefCell::default(),
        any: RefCell::default(),
        size: Cell::new((0.0, 0.0)),
        widget,
    }));
    if widget {
        wire::fresh(&o);
    }
    T::wrap(o)
}

pub trait Cast: ObjectType {
    fn upcast<T: ObjectType>(self) -> T
    where
        Self: IsA<T>,
    {
        T::wrap(self.object().clone())
    }
    fn upcast_ref<T: ObjectType>(&self) -> &T
    where
        Self: IsA<T>,
    {
        T::wrap_ref(self.object())
    }
    fn is<T: ObjectType>(&self) -> bool {
        self.object().0.class.is(T::class())
    }
    fn downcast<T: ObjectType>(self) -> Result<T, Self> {
        if self.is::<T>() { Ok(T::wrap(self.object().clone())) } else { Err(self) }
    }
    fn downcast_ref<T: ObjectType>(&self) -> Option<&T> {
        self.is::<T>().then(|| T::wrap_ref(self.object()))
    }
}
impl<T: ObjectType> Cast for T {}

pub trait CastNone {
    fn and_downcast<T: ObjectType>(self) -> Option<T>;
    fn and_downcast_ref<T: ObjectType>(&self) -> Option<&T>;
}
impl<S: ObjectType> CastNone for Option<S> {
    fn and_downcast<T: ObjectType>(self) -> Option<T> {
        self.and_then(|o| o.downcast::<T>().ok())
    }
    fn and_downcast_ref<T: ObjectType>(&self) -> Option<&T> {
        self.as_ref().and_then(|o| o.downcast_ref::<T>())
    }
}

/// The number of a connected function.
#[derive(Debug, PartialEq, Eq)]
pub struct SignalHandlerId(u64);

impl Object {
    pub fn id(&self) -> u64 {
        self.0.id
    }

    pub fn get(&self, name: &str) -> Value {
        self.0.props.borrow().get(name).cloned().unwrap_or_default()
    }

    pub fn flag(&self, name: &str) -> bool {
        self.get(name).bool().unwrap_or(false)
    }

    pub fn words(&self, name: &str) -> GString {
        self.get(name).str().unwrap_or("").into()
    }

    pub fn number(&self, name: &str) -> f64 {
        self.get(name).num().unwrap_or(0.0)
    }

    /// Sets a property, tells the screen, and tells who listens. Gives true when it changed.
    pub fn set(&self, name: &'static str, v: Value) -> bool {
        self.put(name, v, true)
    }

    /// `out`: the screen does not know this yet.
    pub fn put(&self, name: &'static str, v: Value, out: bool) -> bool {
        {
            let mut p = self.0.props.borrow_mut();
            if p.get(name).unwrap_or(&Value::None) == &v {
                return false;
            }
            p.insert(name, v);
        }
        if out && self.0.widget {
            wire::prop(self, name);
        }
        self.notify(name);
        true
    }

    /// Tells who listens to a property, also when it is as it was.
    pub fn notify(&self, name: &str) {
        if !self.0.hooks.borrow().is_empty() {
            self.emit(&format!("notify::{name}"), &[]);
        }
    }

    pub fn props(&self) -> Vec<(&'static str, Value)> {
        let mut v: Vec<_> = self.0.props.borrow().iter().map(|(k, v)| (*k, v.clone())).collect();
        v.sort_by_key(|p| p.0);
        v
    }

    pub fn hook(&self, name: &str, f: impl Fn(&[Value]) -> Value + 'static) -> SignalHandlerId {
        let id = number();
        self.0.hooks.borrow_mut().push(Hooked { id, name: name.into(), f: Rc::new(f) });
        SignalHandlerId(id)
    }

    pub fn disconnect(&self, id: SignalHandlerId) {
        self.0.hooks.borrow_mut().retain(|h| h.id != id.0);
    }

    pub fn has_hook(&self, name: &str) -> bool {
        self.0.hooks.borrow().iter().any(|h| h.name == name)
    }

    /// Calls the functions of a signal. The first one that gives true ends it.
    pub fn emit(&self, name: &str, args: &[Value]) -> Value {
        let l: Vec<Hook> = self.0.hooks.borrow().iter().filter(|h| h.name == name).map(|h| h.f.clone()).collect();
        let mut out = Value::None;
        for f in l {
            out = f(args);
            if out == Value::Bool(true) {
                break;
            }
        }
        out
    }

    /// All functions go, so that circles of objects end.
    pub(crate) fn deaf(&self) {
        let _old = std::mem::take(&mut *self.0.hooks.borrow_mut());
    }

    pub fn attach<T: 'static>(&self, name: &'static str, v: T) {
        self.0.any.borrow_mut().insert(name, Rc::new(v));
    }

    pub fn attached<T: 'static>(&self, name: &str) -> Option<Rc<T>> {
        self.0.any.borrow().get(name).cloned()?.downcast::<T>().ok()
    }

    pub fn detach(&self, name: &str) {
        let _old = self.0.any.borrow_mut().remove(name);
    }

    /// The one kept under a name, or a new one.
    pub fn part<T: 'static>(&self, name: &'static str, make: impl FnOnce() -> T) -> Rc<T> {
        if let Some(v) = self.attached::<T>(name) {
            return v;
        }
        let v = Rc::new(make());
        self.0.any.borrow_mut().insert(name, v.clone());
        v
    }

    /// # Safety
    /// `data` must ask for the same type.
    pub unsafe fn set_data<T: 'static>(&self, name: &'static str, v: T) {
        self.attach(name, v);
    }

    /// # Safety
    /// The value must have the type that `set_data` had, and must not outlive the object.
    pub unsafe fn data<T: 'static>(&self, name: &str) -> Option<NonNull<T>> {
        self.attached::<T>(name).map(|r| NonNull::from(&*r))
    }

    pub fn bind_property<'a>(&self, from: &'static str, to: &'a impl ObjectType, name: &'static str) -> Binding<'a> {
        Binding { from: self.clone(), prop: from, to: to.object().clone(), name, not: false, now: false, turn: None, _p: PhantomData }
    }
}

pub struct Binding<'a> {
    from: Object,
    prop: &'static str,
    to: Object,
    name: &'static str,
    not: bool,
    now: bool,
    turn: Option<Rc<dyn Fn(&Value) -> Option<Value>>>,
    _p: PhantomData<&'a ()>,
}

impl Binding<'_> {
    /// The other property gets what `f` makes of the first one.
    pub fn transform_to<A: FromValue, B: ToValue>(mut self, f: impl Fn(&(), A) -> Option<B> + 'static) -> Self {
        self.turn = Some(Rc::new(move |v| f(&(), A::from_value(v)?).map(|b| b.to_value())));
        self
    }
    pub fn invert_boolean(mut self) -> Self {
        self.not = true;
        self
    }
    pub fn sync_create(mut self) -> Self {
        self.now = true;
        self
    }
    pub fn build(self) {
        let (from, to, prop, name, not, turn) = (Rc::downgrade(&self.from.0), Rc::downgrade(&self.to.0), self.prop, self.name, self.not, self.turn);
        let go = move || {
            if let (Some(a), Some(b)) = (from.upgrade(), to.upgrade()) {
                let v = Object(a).get(prop);
                let v = match &turn {
                    Some(f) => f(&v),
                    None => Some(if not { Value::Bool(!v.bool().unwrap_or(false)) } else { v }),
                };
                if let Some(v) = v {
                    Object(b).set(name, v);
                }
            }
        };
        if self.now {
            go();
        }
        self.from.hook(&format!("notify::{prop}"), move |_| {
            go();
            Value::None
        });
    }
}

pub struct WeakRef<T>(RefCell<Weak<Inner>>, PhantomData<T>);

impl<T> Default for WeakRef<T> {
    fn default() -> Self {
        WeakRef(RefCell::default(), PhantomData)
    }
}
impl<T> Clone for WeakRef<T> {
    fn clone(&self) -> Self {
        WeakRef(RefCell::new(self.0.borrow().clone()), PhantomData)
    }
}
impl<T: ObjectType> WeakRef<T> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn upgrade(&self) -> Option<T> {
        self.0.borrow().upgrade().map(|r| T::wrap(Object(r)))
    }
    pub fn set(&self, o: Option<&T>) {
        self.0.replace(o.map(|o| Rc::downgrade(&o.object().0)).unwrap_or_default());
    }
}

pub trait ObjectExt: ObjectType {
    fn downgrade(&self) -> WeakRef<Self> {
        WeakRef(RefCell::new(Rc::downgrade(&self.object().0)), PhantomData)
    }
    /// `(name)` as the caller of the signal gets it: the object itself first.
    fn on(&self, name: &str, f: impl Fn(&Self, &[Value]) -> Value + 'static) -> SignalHandlerId {
        let me = self.downgrade();
        self.object().hook(name, move |a| me.upgrade().map_or(Value::None, |o| f(&o, a)))
    }
    fn on_notify(&self, name: &str, f: impl Fn(&Self) + 'static) -> SignalHandlerId {
        self.on(&format!("notify::{name}"), move |o, _| {
            f(o);
            Value::None
        })
    }
}
impl<T: ObjectType> ObjectExt for T {}

/// Builds an object with properties one after the other.
pub struct Builder<T>(pub(crate) T);

impl<T: ObjectType> Builder<T> {
    pub fn with(self, name: &'static str, v: impl ToValue) -> Self {
        self.0.object().set(name, v.to_value());
        self
    }
    pub fn build(self) -> T {
        self.0
    }
}
