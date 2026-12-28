//! The names of libadwaita that the screens of Voffice use. The work is in the crate `gtk`.

pub use gtk::dialogs::{AboutDialog, AlertDialog, Dialog, PreferencesDialog, ResponseAppearance};
pub use gtk::{
    ActionRow, Application, ApplicationWindow, Banner, Breakpoint, BreakpointBin,
    BreakpointCondition, BreakpointConditionLengthType, ButtonContent, CallbackAnimationTarget,
    Clamp, ColorScheme, ComboRow, Easing, EntryRow, ExpanderRow, HeaderBar, LengthUnit,
    NavigationPage, NavigationSplitView, OverlaySplitView, PasswordEntryRow, PreferencesGroup,
    PreferencesPage, PreferencesRow, SpinRow, SplitButton, StatusPage, StyleManager, SwitchRow,
    TimedAnimation, ToolbarStyle, ToolbarView, WindowTitle,
};
/// A window with its own parts.
pub type Window = gtk::ApplicationWindow;

pub mod prelude {
    pub use gtk::prelude::*;
}
