//! The names of libadwaita that the screens of Voffice use. The work is in the crate `gtk`.

pub use gtk::dialogs::{AboutDialog, AlertDialog, Dialog, PreferencesDialog, ResponseAppearance};
pub use gtk::{
    ActionRow, Application, ApplicationWindow, Banner, Breakpoint, CallbackAnimationTarget, Easing, TimedAnimation, BreakpointCondition, BreakpointConditionLengthType, ButtonContent, Clamp, ColorScheme, ComboRow, EntryRow, ExpanderRow, HeaderBar,
    LengthUnit, NavigationPage, NavigationSplitView, OverlaySplitView, PasswordEntryRow, PreferencesGroup, PreferencesPage, PreferencesRow, SpinRow, SplitButton, StatusPage, StyleManager,
    SwitchRow, ToolbarStyle, ToolbarView, WindowTitle,
};
/// A window with its own parts.
pub type Window = gtk::ApplicationWindow;

pub mod prelude {
    pub use gtk::prelude::*;
}
