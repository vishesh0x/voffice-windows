//! The calls of GTK 4 that the screens of Voffice use.
//!
//! The Linux app of Voffice is written for GTK. This crate has the same names, so the same screens work on Windows: it
//! keeps the tree of widgets, the properties and the signals, and sends each change to the program that has the real
//! controls (see `wire` and `front`). Nothing here is from GTK itself.

pub mod canvas;
pub mod controls;
pub mod dialogs;
pub mod front;
pub mod gdk;
pub mod gio;
pub mod glib;
pub mod input;
pub mod object;
mod snapshot;
pub mod text;
pub mod value;
pub mod widget;
pub mod wire;

pub use cairo;
pub use pango;

pub use controls::*;
pub use dialogs::{Answer, ColorDialog, FileDialog, FileLauncher, License, UriLauncher};
pub use input::*;
pub use snapshot::Snapshot;
pub use text::{TextBuffer, TextIter, TextView};
pub use widget::*;

pub mod graphene {
    #[derive(Clone, Copy, Debug, PartialEq, Default)]
    pub struct Rect(f32, f32, f32, f32);
    impl Rect {
        pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
            Rect(x, y, w, h)
        }
        pub fn x(&self) -> f32 {
            self.0
        }
        pub fn y(&self) -> f32 {
            self.1
        }
        pub fn width(&self) -> f32 {
            self.2
        }
        pub fn height(&self) -> f32 {
            self.3
        }
    }
    #[derive(Clone, Copy, Debug, PartialEq, Default)]
    pub struct Size(f32, f32);
    impl Size {
        pub fn new(w: f32, h: f32) -> Size {
            Size(w, h)
        }
        pub fn width(&self) -> f32 {
            self.0
        }
        pub fn height(&self) -> f32 {
            self.1
        }
    }
    #[derive(Clone, Copy, Debug, PartialEq, Default)]
    pub struct Point(f32, f32);
    impl Point {
        pub fn new(x: f32, y: f32) -> Point {
            Point(x, y)
        }
        pub fn x(&self) -> f32 {
            self.0
        }
        pub fn y(&self) -> f32 {
            self.1
        }
    }
}

pub mod gsk {
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub enum ScalingFilter {
        Linear,
        Nearest,
        Trilinear,
    }
}

pub mod prelude {
    pub use crate::controls::{EntryExt, PopoverExt};
    pub use crate::gio::ActionMapExt;
    pub use crate::object::{Cast, CastNone, IsA, ObjectExt, ObjectType};
    pub use crate::value::{ToValue, ToVariant};
    use crate::{Widget, Window};

    /// Names of GTK for calls that say their trait.
    pub struct GtkWindowExt;
    impl GtkWindowExt {
        pub fn focus(w: &impl IsA<Window>) -> Option<Widget> {
            w.upcast_ref::<Window>().focus_now()
        }
    }
    pub struct RootExt;
    impl RootExt {
        pub fn focus(w: &impl IsA<Window>) -> Option<Widget> {
            w.upcast_ref::<Window>().focus_now()
        }
    }
    pub struct WidgetExt;
    impl WidgetExt {
        pub fn activate_action(w: &impl IsA<Widget>, a: &str, v: Option<&crate::glib::Variant>) -> Result<(), crate::glib::Error> {
            w.upcast_ref::<Widget>().activate_action(a, v)
        }
    }
}
