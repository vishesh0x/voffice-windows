//! Values of properties, signals and actions.

use crate::object::{Object, ObjectType};
use std::any::Any;
use std::fmt;
use std::ops::Deref;
use std::rc::Rc;

/// A text.
#[derive(Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GString(String);

impl GString {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl Deref for GString {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}
impl AsRef<str> for GString {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
impl fmt::Display for GString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl fmt::Debug for GString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}
impl From<&str> for GString {
    fn from(s: &str) -> GString {
        GString(s.into())
    }
}
impl From<String> for GString {
    fn from(s: String) -> GString {
        GString(s)
    }
}
impl From<GString> for String {
    fn from(s: GString) -> String {
        s.0
    }
}
impl PartialEq<str> for GString {
    fn eq(&self, o: &str) -> bool {
        self.0 == o
    }
}
impl PartialEq<&str> for GString {
    fn eq(&self, o: &&str) -> bool {
        self.0 == *o
    }
}
impl PartialEq<String> for GString {
    fn eq(&self, o: &String) -> bool {
        self.0 == *o
    }
}
impl PartialEq<GString> for String {
    fn eq(&self, o: &GString) -> bool {
        *self == o.0
    }
}
impl PartialEq<GString> for &str {
    fn eq(&self, o: &GString) -> bool {
        **self == *o.0
    }
}
impl PartialEq<GString> for str {
    fn eq(&self, o: &GString) -> bool {
        *self == *o.0
    }
}

#[derive(Clone, Default)]
pub enum Value {
    #[default]
    None,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(Rc<str>),
    List(Rc<Vec<Value>>),
    Obj(Object),
    Any(Rc<dyn Any>),
}

impl PartialEq for Value {
    fn eq(&self, o: &Value) -> bool {
        match (self, o) {
            (Value::None, Value::None) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Num(a), Value::Num(b)) => a == b,
            (Value::Str(a), Value::Str(b)) => a == b,
            (Value::List(a), Value::List(b)) => a == b,
            (Value::Obj(a), Value::Obj(b)) => a == b,
            (Value::Any(a), Value::Any(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::None => write!(f, "none"),
            Value::Bool(v) => write!(f, "{v}"),
            Value::Int(v) => write!(f, "{v}"),
            Value::Num(v) => write!(f, "{v}"),
            Value::Str(v) => write!(f, "{v:?}"),
            Value::List(v) => write!(f, "{v:?}"),
            Value::Obj(o) => write!(f, "{o:?}"),
            Value::Any(_) => write!(f, "something"),
        }
    }
}

impl Value {
    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Int(n) => Some(*n as f64),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Num(n) => Some(*n as i64),
            Value::Int(n) => Some(*n),
            _ => None,
        }
    }

    pub fn get<T: FromValue>(&self) -> Result<T, String> {
        T::from_value(self).ok_or_else(|| "another type".into())
    }
}

pub trait ToValue {
    fn to_value(&self) -> Value;
}

pub trait FromValue: Sized {
    fn from_value(v: &Value) -> Option<Self>;
}

/// What an action gets. Here it is the same as a value.
pub trait ToVariant {
    fn to_variant(&self) -> Value;
}

impl<T: ToValue + ?Sized> ToVariant for T {
    fn to_variant(&self) -> Value {
        self.to_value()
    }
}

macro_rules! plain {
    ($($t:ty => $make:expr, $from:expr;)*) => { $(
        impl ToValue for $t {
            fn to_value(&self) -> Value {
                $make(self.clone())
            }
        }
        impl FromValue for $t {
            fn from_value(v: &Value) -> Option<$t> {
                $from(v)
            }
        }
    )* };
}

plain! {
    bool => Value::Bool, Value::bool;
    i32 => |v: i32| Value::Int(v.into()), |v: &Value| v.int().map(|v| v as i32);
    u32 => |v: u32| Value::Int(v.into()), |v: &Value| v.int().map(|v| v as u32);
    f64 => Value::Num, Value::num;
    f32 => |v: f32| Value::Num(v.into()), |v: &Value| v.num().map(|v| v as f32);
    String => |v: String| Value::Str(v.into()), |v: &Value| v.str().map(String::from);
    GString => |v: GString| Value::Str(v.0.into()), |v: &Value| v.str().map(GString::from);
}

impl ToValue for str {
    fn to_value(&self) -> Value {
        Value::Str(self.into())
    }
}

impl<T: ToValue + ?Sized> ToValue for &T {
    fn to_value(&self) -> Value {
        (*self).to_value()
    }
}

impl<T: ToValue> ToValue for Option<T> {
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::None, ToValue::to_value)
    }
}

impl ToValue for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
}

pub fn of_object(o: &impl ObjectType) -> Value {
    Value::Obj(o.object().clone())
}
