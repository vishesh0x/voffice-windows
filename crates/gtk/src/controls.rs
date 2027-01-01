//! The controls of GTK and libadwaita that Voffice uses. Each one is a name, some properties and some signals; the program
//! that shows them has the real control.

use crate::gdk;
use crate::gio::{self, Menu, SimpleAction};
use crate::glib;
use crate::object::{new, Builder, Cast, IsA, Object, ObjectExt, ObjectType, SignalHandlerId, WeakRef};
use crate::value::{GString, ToValue, Value};
use crate::widget::{words, Align, CursorName, Orientation, Overflow, Widget};
use crate::wire;
use serde_json::json;
use std::cell::{Cell, RefCell};

crate::class! {
    Box: Widget;
    Button: Widget;
    ToggleButton: Button, Widget;
    CheckButton: Widget;
    MenuButton: Widget;
    Label: Widget;
    Image: Widget;
    Picture: Widget;
    Entry: Widget;
    SearchEntry: Entry, Widget;
    PasswordEntry: Entry, Widget;
    DropDown: Widget;
    ScrolledWindow: Widget;
    ListBox: Widget;
    ListBoxRow: Widget;
    FlowBox: Widget;
    FlowBoxChild: Widget;
    Grid: Widget;
    Overlay: Widget;
    Stack: Widget;
    StackSwitcher: Widget;
    Paned: Widget;
    Popover: Widget;
    PopoverMenu: Popover, Widget;
    Revealer: Widget;
    Separator: Widget;
    Spinner: Widget;
    Frame: Widget;
    CenterBox: Widget;
    DrawingArea: Widget;
    FontBox: Widget;
    Fixed: Widget;
    PickList: Widget;
    Scale: Widget;
    ProgressBar: Widget;
    Window: Widget;
    ApplicationWindow: Window, Widget;
    HeaderBar: Widget;
    WindowTitle: Widget;
    ToolbarView: Widget;
    OverlaySplitView: Widget;
    NavigationSplitView: Widget;
    NavigationPage: Widget;
    Clamp: Widget;
    BreakpointBin: Widget;
    Banner: Widget;
    StatusPage: Widget;
    PreferencesPage: Widget;
    PreferencesGroup: Widget;
    PreferencesRow: ListBoxRow, Widget;
    ActionRow: PreferencesRow, ListBoxRow, Widget;
    SwitchRow: ActionRow, PreferencesRow, ListBoxRow, Widget;
    ComboRow: ActionRow, PreferencesRow, ListBoxRow, Widget;
    SpinRow: ActionRow, PreferencesRow, ListBoxRow, Widget;
    ExpanderRow: PreferencesRow, ListBoxRow, Widget;
    EntryRow: PreferencesRow, ListBoxRow, Widget;
    PasswordEntryRow: EntryRow, PreferencesRow, ListBoxRow, Widget;
    SplitButton: Widget;
    ButtonContent: Widget;

    Adjustment: Object;
    StringList: Object;
    FileFilter: Object;
    StyleManager: Object;
    Breakpoint: Object;
    Application: Object;
}
impl IsA<crate::ActionMap> for Application {}

words! {
    PolicyType { Never "never", Automatic "auto", Always "always", External "external" }
    SelectionMode { None "none", Single "single", Browse "browse", Multiple "multiple" }
    Justification { Left "start", Right "end", Center "center", Fill "fill" }
    ContentFit { Fill "fill", Contain "contain", Cover "cover", ScaleDown "down" }
    WrapMode { None "none", Char "char", Word "word", WordChar "word-char" }
    PositionType { Left "left", Right "right", Top "top", Bottom "bottom" }
    ArrowType { Up "up", Down "down", Left "left", Right "right", None "none" }
    TextDirection { None "none", Ltr "ltr", Rtl "rtl" }
    InputPurpose { FreeForm "text", Number "number", Digits "digits" }
    RevealerTransitionType { SlideUp "up", SlideDown "down", None "none", Crossfade "fade" }
    ToolbarStyle { Flat "flat", Raised "raised" }
    ColorScheme { Default "default", ForceLight "light", ForceDark "dark" }
}

impl ToValue for pango::EllipsizeMode {
    fn to_value(&self) -> Value {
        Value::Str(match self { pango::EllipsizeMode::None => "none", pango::EllipsizeMode::Middle => "middle", _ => "end" }.into())
    }
}
impl ToValue for pango::WrapMode {
    fn to_value(&self) -> Value {
        Value::Str("word-char".into())
    }
}

/// Gives a type a way to start: `Name::new()` and `Name::builder()`.
macro_rules! starts {
    ($($n:ident)*) => { $(
        impl $n {
            pub fn builder() -> Builder<$n> {
                Builder(new())
            }
        }
    )* };
}
starts! { DropDown Fixed Box Button ToggleButton CheckButton MenuButton Label Image Picture Entry SearchEntry PasswordEntry ScrolledWindow ListBox ListBoxRow FlowBox
    FlowBoxChild Grid Overlay StackSwitcher Paned Popover Revealer Spinner Frame CenterBox DrawingArea Window ApplicationWindow HeaderBar ToolbarView
    OverlaySplitView NavigationSplitView Clamp BreakpointBin Banner StatusPage PreferencesGroup ActionRow SwitchRow ComboRow EntryRow PasswordEntryRow ExpanderRow SplitButton
    ButtonContent Application }

macro_rules! news {
    ($($n:ident)*) => { $(
        impl $n {
            #[allow(clippy::new_without_default)]
            pub fn new() -> $n {
                new()
            }
        }
    )* };
}
news! { CheckButton ProgressBar Button ToggleButton Overlay Stack Popover Entry HeaderBar ToolbarView PreferencesPage PreferencesGroup FileFilter ListBox ScrolledWindow Picture }

/// Properties that are plain values: `name set_name "wire": type`.
macro_rules! props {
    ($($t:ident { $($get:ident $set:ident $n:literal $k:tt;)* })*) => { $( impl $t { $( props!(@ $get $set $n $k); )* } )* };
    (@ $get:ident $set:ident $n:literal text) => {
        pub fn $get(&self) -> GString { self.words($n) }
        pub fn $set(&self, v: &str) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal maybe) => {
        pub fn $get(&self) -> Option<GString> { self.get($n).str().map(Into::into) }
        pub fn $set(&self, v: Option<&str>) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal icon) => {
        pub fn $get(&self) -> Option<GString> { self.get($n).str().map(Into::into) }
        pub fn $set(&self, v: &str) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal bool) => {
        pub fn $get(&self) -> bool { self.flag($n) }
        pub fn $set(&self, v: bool) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal int) => {
        pub fn $get(&self) -> i32 { self.number($n) as i32 }
        pub fn $set(&self, v: i32) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal num) => {
        pub fn $get(&self) -> f64 { self.number($n) }
        pub fn $set(&self, v: f64) { self.set($n, v.to_value()); }
    };
    (@ $get:ident $set:ident $n:literal kid) => {
        pub fn $get(&self) -> Option<Widget> { self.kid($n) }
        pub fn $set(&self, v: Option<&impl IsA<Widget>>) { self.set_kid($n, v.map(|w| w.upcast_ref::<Widget>())); }
    };
    (@ $get:ident $set:ident $n:literal [$k:ty]) => {
        pub fn $set(&self, v: $k) { self.set($n, v.to_value()); }
    };
}

props! {
    Button { child set_child "child" kid; icon_name set_icon_name "icon" icon; }
    CheckButton { child set_child "child" kid; label set_label "label" maybe; uses_underline set_use_underline "mnemonic" bool; is_inconsistent set_inconsistent "mixed" bool; }
    MenuButton { icon_name set_icon_name "icon" icon; is_active set_active "active" bool; is_primary set_primary "primary" bool; child set_child "child" kid; }
    Label { label set_label "label" text; is_selectable set_selectable "selectable" bool; wraps set_wrap "wrap" bool; max_width_chars set_max_width_chars "max-chars" int;
        width_chars set_width_chars "chars" int; lines set_lines "lines" int; _e set_ellipsize "ellipsize" [pango::EllipsizeMode]; _j set_justify "justify" [Justification]; }
    Image { pixel_size set_pixel_size "pixel-size" int; }
    Picture { _f set_content_fit "fit" [ContentFit]; can_shrink set_can_shrink "shrink" bool; }
    Entry { is_editable set_editable "editable" bool; shows_text set_visibility "shows-text" bool; max_length set_max_length "most" int; placeholder set_placeholder_text "placeholder" maybe; width_chars set_width_chars "chars" int; }
    ScrolledWindow { child set_child "child" kid; }
    ListBoxRow { child set_child "child" kid; is_selectable set_selectable "selectable" bool; is_activatable set_activatable "activatable" bool; }
    FlowBox { a set_max_children_per_line "most" int; b set_min_children_per_line "least" int; }
    Overlay { child set_child "child" kid; }
    Paned { position set_position "position" int; end_child set_end_child "end" kid; start_child set_start_child "start" kid; }
    Popover { child set_child "child" kid; has_arrow set_has_arrow "arrow" bool; }
    Revealer { child set_child "child" kid; reveals_child set_reveal_child "reveal" bool; }
    Frame { child set_child "child" kid; label set_label "label" maybe; }
    ProgressBar { fraction set_fraction "value" num; }
    CenterBox { a set_start_widget "start" kid; b set_center_widget "center" kid; c set_end_widget "end" kid; }
    Window { child set_child "child" kid; title set_title "title" maybe; is_resizable set_resizable "resizable" bool; is_decorated set_decorated "decorated" bool; is_modal set_modal "modal" bool; }
    ApplicationWindow { content set_content "child" kid; }
    HeaderBar { title_widget set_title_widget "title" kid; }
    WindowTitle { title set_title "title" text; subtitle set_subtitle "subtitle" text; }
    ToolbarView { content set_content "child" kid; _s set_top_bar_style "style" [ToolbarStyle]; }
    OverlaySplitView { content set_content "child" kid; sidebar set_sidebar "side" kid; shows_sidebar set_show_sidebar "side-shown" bool; is_collapsed set_collapsed "collapsed" bool; }
    NavigationSplitView { is_collapsed set_collapsed "collapsed" bool; shows_content set_show_content "content-shown" bool; }
    Clamp { child set_child "child" kid; }
    BreakpointBin { child set_child "child" kid; }
    Banner { title set_title "title" text; button_label set_button_label "button" maybe; is_revealed set_revealed "revealed" bool; }
    StatusPage { title set_title "title" text; description set_description "description" maybe; child set_child "child" kid; icon_name set_icon_name "icon" maybe; }
    PreferencesPage { title set_title "title" text; }
    PreferencesGroup { title set_title "title" text; description set_description "description" maybe; header_suffix set_header_suffix "suffix" kid; }
    PreferencesRow { title set_title "title" text; }
    ActionRow { subtitle set_subtitle "subtitle" icon; activatable_widget set_activatable_widget "target-widget" kid; }
    SwitchRow { is_active set_active "active" bool; }
    ComboRow { }
    SpinRow { value set_value "value" num; }
    ExpanderRow { subtitle set_subtitle "subtitle" text; is_expanded set_expanded "expanded" bool; enables_expansion set_enable_expansion "active" bool; }
    EntryRow { shows_apply_button set_show_apply_button "apply" bool; }
    SplitButton { child set_child "child" kid; label set_label "label" maybe; }
    ButtonContent { label set_label "label" text; icon_name set_icon_name "icon" text; }
}

/// Connects a function with the object alone.
macro_rules! signals {
    ($($t:ident { $($f:ident $n:literal;)* })*) => { $( impl $t { $(
        pub fn $f(&self, f: impl Fn(&$t) + 'static) -> SignalHandlerId {
            self.on($n, move |o, _| { f(o); Value::None })
        }
    )* } )* };
}
signals! {
    Button { connect_clicked "clicked"; }
    ToggleButton { connect_toggled "toggled"; }
    CheckButton { connect_toggled "toggled"; connect_active_notify "notify::active"; }
    MenuButton { connect_active_notify "notify::active"; }
    Entry { connect_changed "changed"; connect_activate "activate"; connect_search_changed "search-changed"; connect_stop_search "stop-search"; }
    DropDown { connect_selected_notify "notify::selected"; }
    Popover { connect_closed "closed"; }
    Window { connect_focus_widget_notify "notify::focus-widget"; connect_visible_dialog_notify "notify::dialog"; connect_fullscreened_notify "notify::fullscreen"; }
    OverlaySplitView { connect_show_sidebar_notify "notify::side-shown"; }
    NavigationSplitView { connect_collapsed_notify "notify::collapsed"; }
    SwitchRow { connect_active_notify "notify::active"; }
    ComboRow { connect_selected_notify "notify::selected"; }
    SpinRow { connect_value_notify "notify::value"; connect_changed "notify::value"; }
    EntryRow { connect_changed "changed"; connect_apply "apply"; connect_entry_activated "activate"; }
    ActionRow { connect_activated "activated"; }
    ExpanderRow { connect_expanded_notify "notify::expanded"; connect_enable_expansion_notify "notify::active"; }
    Adjustment { connect_value_changed "notify::value"; connect_changed "changed"; }
    StyleManager { connect_dark_notify "notify::dark"; connect_high_contrast_notify "notify::high-contrast"; }
    Stack { connect_visible_child_notify "notify::shown-child"; }
    Paned { connect_position_notify "notify::position"; }
}

// ---------------------------------------------------------------- builders

/// All properties that a builder can get, for every type.
impl<T: ObjectType> Builder<T> {
    fn widget(&self) -> &Widget {
        Widget::wrap_ref(self.0.object())
    }
    fn part(self, slot: &'static str, k: &impl IsA<Widget>) -> Self {
        self.widget().set_kid(slot, Some(k.upcast_ref()));
        self
    }
    fn part_maybe(self, slot: &'static str, k: Option<&Widget>) -> Self {
        self.widget().set_kid(slot, k);
        self
    }
    pub fn child(self, k: &impl IsA<Widget>) -> Self {
        self.part("child", k)
    }
    pub fn content(self, k: &impl IsA<Widget>) -> Self {
        self.part("child", k)
    }
    pub fn title_widget(self, k: &impl IsA<Widget>) -> Self {
        self.part("title", k)
    }
    pub fn start_child(self, k: &impl IsA<Widget>) -> Self {
        self.part("start", k)
    }
    pub fn end_child(self, k: &impl IsA<Widget>) -> Self {
        self.part("end", k)
    }
    pub fn start_widget(self, k: &impl IsA<Widget>) -> Self {
        self.part("start", k)
    }
    pub fn center_widget(self, k: &impl IsA<Widget>) -> Self {
        self.part("center", k)
    }
    pub fn end_widget(self, k: &impl IsA<Widget>) -> Self {
        self.part("end", k)
    }
    pub fn popover(self, k: &impl IsA<Widget>) -> Self {
        self.part("popover", k)
    }
    pub fn extra_child(self, k: &impl IsA<Widget>) -> Self {
        self.part("extra", k)
    }
    pub fn sidebar(self, k: Option<&Widget>) -> Self {
        self.part_maybe("side", k)
    }
    pub fn stack(self, s: &Stack) -> Self {
        s.set("switched", true.to_value());
        self.with("stack", s.clone())
    }
    pub fn action_name(self, a: &str) -> Self {
        self.widget().set_detailed_action_name(a);
        self
    }
    pub fn menu_model(self, m: &Menu) -> Self {
        self.0.object().attach("menu", m.clone());
        self.with("has-menu", true)
    }
    pub fn css_classes<S: AsRef<str>>(self, l: impl IntoIterator<Item = S>) -> Self {
        let l: Vec<String> = l.into_iter().map(|s| s.as_ref().to_string()).collect();
        self.with("classes", l.join(" "))
    }
    pub fn application(self, a: &impl IsA<Application>) -> Self {
        a.upcast_ref::<Application>().add_window(Window::wrap_ref(self.0.object()));
        self
    }
    pub fn model(self, m: &StringList) -> Self {
        let o = self.0.object();
        o.attach("model", m.clone());
        let me = o.downgrade();
        m.on_notify("items", move |m: &StringList| {
            if let Some(o) = me.upgrade() {
                o.set("items", m.get("items"));
            }
        });
        self.with("items", m.get("items"))
    }
    pub fn buffer(self, b: &crate::text::TextBuffer) -> Self {
        crate::text::TextView::wrap_ref(self.0.object()).set_buffer(Some(b));
        self
    }
    pub fn flags(self, _: gio::ApplicationFlags) -> Self {
        self
    }
    pub fn filters(self, l: &gio::ListStore) -> Self {
        let v: Vec<FileFilter> = l.all().iter().filter_map(|v| v.get().ok()).collect();
        self.0.object().attach("filters", v);
        self
    }
    pub fn paintable(self, t: &gdk::Texture) -> Self {
        self.with("picture", t)
    }
    pub fn cursor(self, c: &CursorName) -> Self {
        self.with("cursor", c)
    }
}

macro_rules! build {
    ($($f:ident $n:literal $t:ty;)*) => { impl<T: ObjectType> Builder<T> { $( pub fn $f(self, v: $t) -> Self { self.with($n, v) } )* } };
}
macro_rules! build_text {
    ($($f:ident $n:literal;)*) => { impl<T: ObjectType> Builder<T> { $( pub fn $f(self, v: impl AsRef<str>) -> Self { self.with($n, v.as_ref()) } )* } };
}
build_text! {
    label "label"; title "title"; subtitle "subtitle"; description "description"; icon_name "icon"; tooltip_text "tooltip"; placeholder_text "placeholder"; text "text"; heading "heading";
    body "body"; default_response "default"; close_response "close"; dropdown_tooltip "more-tooltip"; application_name "title"; application_icon "icon"; developer_name "developer";
    version "version"; comments "comments"; accelerator "accelerator"; section_name "section"; initial_name "initial-name"; application_id "application-id";
}
build! {
    margin_start "margin-start" i32; margin_end "margin-end" i32; margin_top "margin-top" i32; margin_bottom "margin-bottom" i32; width_request "width-request" i32;
    height_request "height-request" i32; hexpand "hexpand" bool; vexpand "vexpand" bool; halign "halign" Align; valign "valign" Align; visible "visible" bool; can_target "can-target" bool;
    focusable "focusable" bool; focus_on_click "focus-on-click" bool; overflow "overflow" Overflow; accessible_role "role" crate::AccessibleRole; orientation "orientation" Orientation;
    spacing "spacing" i32; homogeneous "homogeneous" bool; row_spacing "row-spacing" i32; column_spacing "column-spacing" i32; selection_mode "selection" SelectionMode;
    max_children_per_line "most" u32; min_children_per_line "least" u32; xalign "xalign" f32; wrap "wrap" bool; ellipsize "ellipsize" pango::EllipsizeMode; justify "justify" Justification;
    width_chars "chars" i32; max_width_chars "max-chars" i32; lines "lines" i32; selectable "selectable" bool; use_markup "markup" bool; activatable "activatable" bool;
    subtitle_selectable "selectable" bool; hscrollbar_policy "h-policy" PolicyType; vscrollbar_policy "v-policy" PolicyType; min_content_height "min-height" i32;
    max_content_height "max-height" i32; min_content_width "min-width" i32; propagate_natural_height "natural-height" bool; propagate_natural_width "natural-width" bool;
    active "active" bool; revealed "revealed" bool; expanded "expanded" bool; show_enable_switch "switch" bool; enable_expansion "active" bool; activates_default "default-key" bool;
    show_apply_button "apply" bool; show_peek_icon "peek" bool; input_purpose "purpose" InputPurpose; primary "primary" bool; direction "direction" ArrowType; always_show_arrow "arrow" bool;
    has_arrow "arrow" bool; wide_handle "wide" bool; shrink_start_child "start-shrinks" bool; shrink_end_child "end-shrinks" bool; resize_start_child "start-grows" bool;
    resize_end_child "end-grows" bool; min_sidebar_width "side-min" f64; max_sidebar_width "side-max" f64; sidebar_width_fraction "side-part" f64; show_sidebar "side-shown" bool;
    maximum_size "most" i32; tightening_threshold "tight" i32; show_start_title_buttons "start-buttons" bool; show_end_title_buttons "end-buttons" bool; default_width "default-width" i32;
    default_height "default-height" i32; content_width "width" i32; content_height "height" i32; decorated "decorated" bool; modal "modal" bool; pixel_size "pixel-size" i32;
    can_shrink "shrink" bool; content_fit "fit" ContentFit; spinning "spinning" bool; transition_type "transition" RevealerTransitionType; selected "selected" u32;
    search_enabled "search" bool; pin_sidebar "pin" bool; monospace "mono" bool; accepts_tab "tab" bool; top_margin "pad-top" i32; bottom_margin "pad-bottom" i32; left_margin "pad-left" i32;
    use_underline "mnemonic" bool; yalign "yalign" f32; max_content_width "max-width" i32; follows_content_size "natural" bool; can_close "can-close" bool; editable "editable" bool;
    cursor_visible "caret" bool; max_length "most" i32; sensitive "sensitive" bool; right_margin "pad-right" i32; max_height "max-rows" u32; with_alpha "alpha" bool;
}
/// `wrap_mode` and `popover position` take types of two families.
impl<T: ObjectType> Builder<T> {
    pub fn wrap_mode(self, v: impl ToValue) -> Self {
        self.with("wrap-mode", v)
    }
    pub fn button(self, b: u32) -> Self {
        self.with("button", b)
    }
}
impl Builder<Paned> {
    pub fn position(self, v: i32) -> Self {
        self.with("position", v)
    }
}
impl Builder<Popover> {
    pub fn position(self, p: PositionType) -> Self {
        self.with("side", p)
    }
}

// ---------------------------------------------------------------- what is special

impl Box {
    pub fn new(o: Orientation, spacing: i32) -> Box {
        Box::builder().orientation(o).spacing(spacing).build()
    }
    pub fn append(&self, w: &impl IsA<Widget>) {
        self.put_kid("item", w);
    }
    pub fn prepend(&self, w: &impl IsA<Widget>) {
        self.put_kid_at("item", w, 0);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
    pub fn insert_child_after(&self, w: &impl IsA<Widget>, after: Option<&impl IsA<Widget>>) {
        let at = after.and_then(|a| self.kids().iter().position(|k| k == a.upcast_ref::<Widget>())).map_or(0, |i| i + 1);
        self.put_kid_at("item", w, at);
    }
    pub fn set_orientation(&self, o: Orientation) {
        self.set("orientation", o.to_value());
    }
    pub fn set_spacing(&self, v: i32) {
        self.set("spacing", v.to_value());
    }
}

impl Button {
    pub fn with_label(t: &str) -> Button {
        Button::builder().label(t).build()
    }
    pub fn label(&self) -> Option<GString> {
        self.get("label").str().map(Into::into)
    }
    pub fn set_label(&self, t: &str) {
        self.set("label", t.to_value());
    }
    pub fn emit_clicked(&self) {
        crate::front::press(self);
    }
}

/// The place of the letters in a field.
pub trait EntryExt: IsA<Widget> {
    fn set_alignment(&self, x: f32) {
        self.upcast_ref::<Widget>().set("xalign", f64::from(x).to_value());
    }
}
impl EntryExt for Entry {}

/// What each kind of popover can do.
pub trait PopoverExt: IsA<Popover> {
    fn set_pointing_to(&self, r: Option<&gdk::Rectangle>) {
        self.upcast_ref::<Popover>().set_pointing_to(r);
    }
    fn connect_closed(&self, f: impl Fn(&Popover) + 'static) {
        self.upcast_ref::<Popover>().connect_closed(f);
    }
    fn popup(&self) {
        self.upcast_ref::<Popover>().popup();
    }
}
impl<T: IsA<Popover>> PopoverExt for T {}

impl ToggleButton {
    pub fn is_active(&self) -> bool {
        self.flag("active")
    }
    /// Also a change by the program is told, as in GTK.
    pub fn set_active(&self, on: bool) {
        if self.is_active() != on {
            self.set("active", on.to_value());
            self.emit("toggled", &[]);
        }
    }
}

impl CheckButton {
    pub fn with_label(t: &str) -> CheckButton {
        CheckButton::builder().label(t).build()
    }
    pub fn set_group(&self, g: Option<&CheckButton>) {
        self.set("group", g.cloned().to_value());
        if let Some(g) = g {
            g.put("grouped", true.to_value(), false);
        }
    }
    pub fn is_active(&self) -> bool {
        self.flag("active")
    }
    /// Of a group of buttons only one is on.
    pub fn set_active(&self, on: bool) {
        let head = self.get("group").get::<CheckButton>().unwrap_or_else(|_| self.clone());
        if on && head.flag("grouped") {
            for o in wire::every::<CheckButton>() {
                if o != *self && (o == head || o.get("group") == head.to_value()) && o.is_active() {
                    o.set("active", false.to_value());
                    o.emit("toggled", &[]);
                }
            }
        }
        if self.is_active() != on {
            self.set("active", on.to_value());
            self.emit("toggled", &[]);
        }
    }
}

fn menu_of(o: &Object) -> Option<Menu> {
    o.attached::<Menu>("menu").map(|m| (*m).clone())
}

impl MenuButton {
    pub fn label(&self) -> Option<GString> {
        self.get("label").str().map(Into::into)
    }
    pub fn set_label(&self, t: &str) {
        self.set("label", t.to_value());
    }
    pub fn set_popover(&self, p: Option<&impl IsA<Widget>>) {
        self.set_kid("popover", p.map(|p| p.upcast_ref::<Widget>()));
    }
    pub fn popover(&self) -> Option<Popover> {
        if let Some(p) = self.kid("popover") {
            return p.downcast().ok();
        }
        let m = menu_of(self)?;
        let p = PopoverMenu::from_model(Some(&m));
        self.set_kid("popover", Some(&p));
        Some(p.upcast())
    }
    pub fn set_menu_model(&self, m: Option<&Menu>) {
        match m {
            Some(m) => self.attach("menu", m.clone()),
            None => self.detach("menu"),
        }
        self.set("has-menu", m.is_some().to_value());
    }
    pub fn menu_model(&self) -> Option<Menu> {
        menu_of(self)
    }
    /// `f` runs before each time that it opens, and can give it a new page.
    pub fn set_create_popup_func(&self, f: impl Fn(&MenuButton) + 'static) {
        self.set("makes-popover", true.to_value());
        self.on("make-popover", move |b, _| {
            f(b);
            Value::None
        });
    }
    pub fn popup(&self) {
        self.emit("make-popover", &[]);
        self.set("active", true.to_value());
        wire::call("open", json!({ "id": self.id() }));
    }
    pub fn popdown(&self) {
        self.set("active", false.to_value());
        wire::call("close", json!({ "id": self.id() }));
    }
}
impl SplitButton {
    pub fn set_menu_model(&self, m: Option<&Menu>) {
        if let Some(m) = m {
            self.attach("menu", m.clone());
        }
        self.set("has-menu", m.is_some().to_value());
    }
}

impl Label {
    pub fn new(t: Option<&str>) -> Label {
        Label::builder().label(t.unwrap_or("")).build()
    }
    pub fn text(&self) -> GString {
        self.label()
    }
    pub fn set_text(&self, t: &str) {
        self.set("markup", false.to_value());
        self.set_label(t);
    }
    pub fn set_markup(&self, t: &str) {
        self.set("markup", true.to_value());
        self.set_label(t);
    }
    pub fn set_xalign(&self, v: f32) {
        self.set("xalign", v.to_value());
    }
    pub fn set_yalign(&self, v: f32) {
        self.set("yalign", v.to_value());
    }
    /// Only the scale and the family of the whole text.
    pub fn set_attributes(&self, a: Option<&pango::AttrList>) {
        let (scale, family) = a.map(pango::AttrList::whole).unwrap_or_default();
        self.set("text-scale", scale.to_value());
        self.set("family", family.to_value());
        let (bold, slant, ink) = a.map(pango::AttrList::letters).unwrap_or_default();
        self.set("bold", bold.to_value());
        self.set("italic", slant.to_value());
        self.set("ink", ink.map(|c| f64::from(u32::from(c[0] >> 8) << 16 | u32::from(c[1] >> 8) << 8 | u32::from(c[2] >> 8))).map_or(Value::None, |v| v.to_value()));
    }
}

impl Image {
    pub fn from_icon_name(n: &str) -> Image {
        Image::builder().icon_name(n).build()
    }
    pub fn set_icon_name(&self, n: Option<&str>) {
        self.set("icon", n.to_value());
    }
    pub fn set_paintable(&self, t: Option<&gdk::Texture>) {
        self.set("picture", t.to_value());
    }
}
impl Picture {
    pub fn set_paintable(&self, t: Option<&gdk::Texture>) {
        self.set("picture", t.to_value());
    }
    pub fn paintable(&self) -> Option<gdk::Texture> {
        self.get("picture").get().ok()
    }
    pub fn set_alternative_text(&self, t: Option<&str>) {
        self.set("a-label", t.to_value());
    }
}

macro_rules! entry {
    ($($t:ident)*) => { $( impl $t {
        pub fn text(&self) -> GString {
            self.words("text")
        }
        pub fn set_text(&self, t: &str) {
            if self.set("text", t.to_value()) {
                self.emit("changed", &[]);
                self.emit("search-changed", &[]);
            }
        }
        pub fn select_region(&self, from: i32, to: i32) {
            wire::call("select", json!({ "id": self.id(), "from": from, "to": to }));
        }
        pub fn set_position(&self, at: i32) {
            wire::call("select", json!({ "id": self.id(), "from": at, "to": at }));
        }
        /// The part that takes the keys.
        pub fn delegate(&self) -> Option<Widget> {
            Some(self.upcast_ref::<Widget>().clone())
        }
    } )* };
}
entry! { Entry EntryRow }
impl SearchEntry {
    /// Letters that are typed anywhere in this widget go to the field.
    pub fn set_key_capture_widget(&self, w: Option<&impl IsA<Widget>>) {
        if let Some(w) = w {
            w.upcast_ref::<Widget>().set("typing-to", self.to_value());
        }
    }
}

impl StringList {
    pub fn n_items(&self) -> u32 {
        match self.get("items") {
            Value::List(l) => l.len() as u32,
            _ => 0,
        }
    }
    pub fn string(&self, i: u32) -> Option<GString> {
        match self.get("items") {
            Value::List(l) => l.get(i as usize)?.str().map(Into::into),
            _ => None,
        }
    }
    pub fn splice(&self, at: u32, gone: u32, new: &[&str]) {
        let mut l = match self.get("items") {
            Value::List(l) => (*l).clone(),
            _ => Vec::new(),
        };
        let at = (at as usize).min(l.len());
        let end = (at + gone as usize).min(l.len());
        l.splice(at..end, new.iter().map(|t| t.to_value()));
        self.set("items", Value::List(l.into()));
    }
    pub fn new(l: &[&str]) -> StringList {
        let s: StringList = new();
        s.set("items", Value::List(l.iter().map(|t| t.to_value()).collect::<Vec<_>>().into()));
        s
    }
}

macro_rules! choice {
    ($($t:ident)*) => { $( impl $t {
        pub fn selected(&self) -> u32 {
            self.number("selected") as u32
        }
        pub fn set_selected(&self, i: u32) {
            self.set("selected", i.to_value());
        }
        pub fn set_model(&self, m: Option<&StringList>) {
            self.set("items", m.map(|m| m.get("items")).unwrap_or_default());
        }
    } )* };
}
choice! { DropDown ComboRow }
impl DropDown {
    pub fn from_strings(l: &[&str]) -> DropDown {
        let d: DropDown = new();
        d.set_model(Some(&StringList::new(l)));
        d
    }
}

impl Adjustment {
    pub fn new(v: f64, lower: f64, upper: f64, step: f64, big: f64, page: f64) -> Adjustment {
        let a: Adjustment = new();
        a.configure(v, lower, upper, step, big, page);
        a
    }
    pub(crate) fn plain() -> Adjustment {
        new()
    }
    pub fn value(&self) -> f64 {
        self.number("value")
    }
    pub fn set_value(&self, v: f64) {
        self.set("value", v.clamp(self.lower(), (self.upper() - self.page_size()).max(self.lower())).to_value());
    }
    /// Moves just enough to show a part.
    pub fn clamp_page(&self, a: f64, b: f64) {
        let (v, p) = (self.value(), self.page_size());
        if a < v {
            self.set_value(a);
        } else if b > v + p {
            self.set_value(b - p);
        }
    }
    pub fn upper(&self) -> f64 {
        self.number("upper")
    }
    pub fn lower(&self) -> f64 {
        self.number("lower")
    }
    pub fn page_size(&self) -> f64 {
        self.number("page")
    }
    pub fn configure(&self, v: f64, lower: f64, upper: f64, step: f64, big: f64, page: f64) {
        for (n, x) in [("lower", lower), ("step", step), ("big-step", big)] {
            self.set(n, x.to_value());
        }
        self.set("upper", upper.to_value());
        self.set("page", page.to_value());
        self.set_value(v);
        self.emit("changed", &[]);
    }
}

impl ScrolledWindow {
    pub fn hadjustment(&self) -> Adjustment {
        self.adjustment("h-adj")
    }
    pub fn vadjustment(&self) -> Adjustment {
        self.adjustment("v-adj")
    }
    fn adjustment(&self, n: &'static str) -> Adjustment {
        // A canvas scrolls by itself.
        if let Some(c) = self.kid("child").and_then(|k| k.downcast::<crate::canvas::Canvas>().ok()) {
            return if n == "h-adj" { c.hadjustment() } else { c.vadjustment() }.unwrap_or_else(Adjustment::plain);
        }
        let new_one = self.attached::<Adjustment>(n).is_none();
        let a = (*self.part(n, Adjustment::plain)).clone();
        if new_one {
            let me = self.downgrade();
            let h = n == "h-adj";
            a.connect_value_changed(move |a| {
                if let Some(s) = me.upgrade() {
                    if crate::front::from_front() {
                        return;
                    }
                    wire::call("scroll", json!({ "id": s.id(), "h": h, "to": a.value() }));
                }
            });
        }
        a
    }
    pub fn set_min_content_height(&self, v: i32) {
        self.set("min-height", v.to_value());
    }
    pub fn set_vscrollbar_policy(&self, p: PolicyType) {
        self.set("v-policy", p.to_value());
    }
}

impl ListBox {
    pub fn append(&self, w: &impl IsA<Widget>) {
        self.insert(w, -1);
    }
    pub fn insert(&self, w: &impl IsA<Widget>, at: i32) {
        let w: &Widget = w.upcast_ref();
        let row = if w.is::<ListBoxRow>() { w.clone() } else { ListBoxRow::builder().child(w).build().upcast() };
        let n = self.kids().len();
        self.put_kid_at("row", &row, usize::try_from(at).unwrap_or(n));
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        let w: &Widget = w.upcast_ref();
        if self.selected_row().is_some_and(|r| *r.upcast_ref::<Widget>() == *w) {
            self.set("selected", Value::None);
        }
        match w.parent() {
            Some(p) if p.is::<ListBoxRow>() && !w.is::<ListBoxRow>() => p.leave(),
            _ => w.leave(),
        }
    }
    pub fn remove_all(&self) {
        self.set("selected", Value::None);
        self.kids().iter().for_each(Widget::leave);
    }
    pub fn row_at_index(&self, i: i32) -> Option<ListBoxRow> {
        self.kids().get(usize::try_from(i).ok()?).cloned().and_then(|w| w.downcast().ok())
    }
    pub fn selected_row(&self) -> Option<ListBoxRow> {
        self.get("selected").get().ok()
    }
    pub fn select_row(&self, r: Option<&ListBoxRow>) {
        if self.set("selected", r.cloned().to_value()) {
            self.emit("row-selected", &[r.cloned().to_value()]);
        }
    }
    pub fn unselect_all(&self) {
        self.select_row(None);
    }
    pub fn set_filter_func(&self, f: impl Fn(&ListBoxRow) -> bool + 'static) {
        self.attach("filter", std::boxed::Box::new(f) as std::boxed::Box<dyn Fn(&ListBoxRow) -> bool>);
        self.invalidate_filter();
    }
    pub fn invalidate_filter(&self) {
        let Some(f) = self.attached::<std::boxed::Box<dyn Fn(&ListBoxRow) -> bool>>("filter") else { return };
        for r in self.kids().into_iter().filter_map(|k| k.downcast::<ListBoxRow>().ok()) {
            r.set("filtered", (!f(&r)).to_value());
        }
    }
    pub fn set_activate_on_single_click(&self, v: bool) {
        self.set("one-click", v.to_value());
    }
    pub fn set_placeholder(&self, w: Option<&impl IsA<Widget>>) {
        self.set_kid("placeholder", w.map(|w| w.upcast_ref::<Widget>()));
    }
    pub fn connect_row_activated(&self, f: impl Fn(&ListBox, &ListBoxRow) + 'static) {
        self.on("row-activated", move |l, a| {
            if let Some(Ok(r)) = a.first().map(|v| v.get::<ListBoxRow>()) {
                f(l, &r);
            }
            Value::None
        });
    }
    pub fn connect_row_selected(&self, f: impl Fn(&ListBox, Option<&ListBoxRow>) + 'static) {
        self.on("row-selected", move |l, a| {
            f(l, a.first().and_then(|v| v.get::<ListBoxRow>().ok()).as_ref());
            Value::None
        });
    }
}
impl ListBoxRow {
    pub fn index(&self) -> i32 {
        self.parent().and_then(|p| p.kids().iter().position(|k| *k == *self.upcast_ref::<Widget>())).map_or(-1, |i| i as i32)
    }
    pub fn is_selected(&self) -> bool {
        self.parent().is_some_and(|p| p.get("selected") == self.to_value())
    }
}

/// Nothing in a list is selected.
pub const INVALID_LIST_POSITION: u32 = u32::MAX;

/// Each part at a place of its own.
impl Fixed {
    pub fn put(&self, w: &impl IsA<Widget>, x: f64, y: f64) {
        self.move_(w, x, y);
        self.put_kid("item", w);
    }
    pub fn move_(&self, w: &impl IsA<Widget>, x: f64, y: f64) {
        w.upcast_ref::<Widget>().set("at", Value::List(vec![x.to_value(), y.to_value()].into()));
    }
}

/// A list of texts where the person selects one, or several with Ctrl and Shift.
impl PickList {
    pub fn new(many: bool) -> PickList {
        let l: PickList = new();
        l.set("many", many.to_value());
        l
    }
    pub fn set_items(&self, l: &[String]) {
        self.set("items", Value::List(l.iter().map(ToValue::to_value).collect::<Vec<_>>().into()));
    }
    pub fn picked(&self) -> Vec<usize> {
        match self.get("picked") {
            Value::List(l) => l.iter().filter_map(|v| v.get::<f64>().ok()).map(|n| n as usize).collect(),
            _ => Vec::new(),
        }
    }
    pub fn set_picked(&self, l: &[usize]) {
        self.set("picked", Value::List(l.iter().map(|n| (*n as f64).to_value()).collect::<Vec<_>>().into()));
    }
    pub fn connect_picked(&self, f: impl Fn(Vec<usize>) + 'static) {
        self.on_notify("picked", move |l: &PickList| f(l.picked()));
    }
    /// Two clicks on a row, or Enter.
    pub fn connect_activate(&self, f: impl Fn() + 'static) {
        self.on("activate", move |_, _| {
            f();
            Value::None
        });
    }
}

impl Scale {
    pub fn new(o: Orientation, a: Option<&Adjustment>) -> Scale {
        let s: Scale = new();
        s.set("orientation", o.to_value());
        let Some(a) = a else { return s };
        let show = {
            let me = s.downgrade();
            move |a: &Adjustment| {
                if let Some(s) = me.upgrade() {
                    for (n, v) in [("least", a.lower()), ("most", a.upper()), ("step", a.number("step")), ("page", a.number("big-step")), ("value", a.value())] {
                        s.set(n, v.to_value());
                    }
                }
            }
        };
        show(a);
        let f = show.clone();
        a.connect_changed(move |a| f(a));
        a.connect_value_changed(show);
        // The person moves it.
        let a = a.clone();
        s.on_notify("value", move |s: &Scale| a.set_value(s.number("value")));
        s
    }
}

impl Frame {
    pub fn new(t: Option<&str>) -> Frame {
        let f: Frame = new();
        f.set_label(t);
        f
    }
}

impl Banner {
    pub fn new(t: &str) -> Banner {
        Banner::builder().title(t).build()
    }
}

impl FlowBox {
    pub fn insert(&self, w: &impl IsA<Widget>, at: i32) {
        let n = self.kids().len();
        self.put_kid_at("item", w, usize::try_from(at).unwrap_or(n));
    }
    pub fn append(&self, w: &impl IsA<Widget>) {
        self.put_kid("item", w);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
    pub fn remove_all(&self) {
        self.kids().iter().for_each(Widget::leave);
    }
}

impl Grid {
    pub fn attach(&self, w: &impl IsA<Widget>, col: i32, row: i32, cols: i32, rows: i32) {
        let w: &Widget = w.upcast_ref();
        w.set("cell", Value::List(vec![col.to_value(), row.to_value(), cols.to_value(), rows.to_value()].into()));
        self.put_kid("item", w);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
}

type Place = std::boxed::Box<dyn Fn(&Overlay, &Widget) -> Option<gdk::Rectangle>>;
impl Overlay {
    pub fn add_overlay(&self, w: &impl IsA<Widget>) {
        self.put_kid("over", w);
    }
    pub fn remove_overlay(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
    pub fn connect_get_child_position(&self, f: impl Fn(&Overlay, &Widget) -> Option<gdk::Rectangle> + 'static) {
        self.attach("place", std::boxed::Box::new(f) as Place);
        self.set("places", true.to_value());
    }
    pub(crate) fn place_of(&self, w: &Widget) -> Option<gdk::Rectangle> {
        self.attached::<Place>("place").and_then(|f| f(self, w))
    }
}

impl Stack {
    pub fn add_named(&self, w: &impl IsA<Widget>, name: Option<&str>) {
        self.add_titled(w, name, "");
    }
    pub fn add_titled(&self, w: &impl IsA<Widget>, name: Option<&str>, title: &str) {
        let w: &Widget = w.upcast_ref();
        w.set("page", name.to_value());
        w.set("page-title", title.to_value());
        self.put_kid("page", w);
        if self.visible_child_name().is_none() {
            self.set("shown-child", name.to_value());
        }
    }
    pub fn add_child(&self, w: &impl IsA<Widget>) {
        self.put_kid("page", w);
    }
    pub fn set_visible_child_name(&self, n: &str) {
        self.set("shown-child", n.to_value());
    }
    pub fn visible_child_name(&self) -> Option<GString> {
        self.get("shown-child").str().map(Into::into)
    }
    pub fn set_vhomogeneous(&self, _: bool) {}
}

impl Popover {
    pub fn popup(&self) {
        wire::call("open", json!({ "id": self.id() }));
        self.emit("show", &[]);
    }
    pub fn popdown(&self) {
        match self.parent().and_then(|p| p.downcast::<MenuButton>().ok()) {
            Some(b) => b.popdown(),
            None => wire::call("close", json!({ "id": self.id() })),
        }
        if crate::front::nobody() {
            self.emit("closed", &[]);
        }
    }
    pub fn set_pointing_to(&self, r: Option<&gdk::Rectangle>) {
        self.set("at", r.map_or(Value::None, |r| Value::List(vec![r.x().to_value(), r.y().to_value(), r.width().to_value(), r.height().to_value()].into())));
    }
    pub fn set_position(&self, p: PositionType) {
        self.set("side", p.to_value());
    }
    pub fn set_autohide(&self, v: bool) {
        self.set("autohide", v.to_value());
    }
}
impl PopoverMenu {
    pub fn from_model(m: Option<&Menu>) -> PopoverMenu {
        let p: PopoverMenu = new();
        if let Some(m) = m {
            p.attach("menu", m.clone());
        }
        p.set("has-menu", m.is_some().to_value());
        p
    }
}

impl Separator {
    pub fn new(o: Orientation) -> Separator {
        let s: Separator = new();
        s.set("orientation", o.to_value());
        s
    }
}

pub(crate) type DrawFn = std::boxed::Box<dyn Fn(&DrawingArea, &cairo::Context, i32, i32)>;
impl DrawingArea {
    pub fn set_draw_func(&self, f: impl Fn(&DrawingArea, &cairo::Context, i32, i32) + 'static) {
        self.attach("draw", std::boxed::Box::new(f) as DrawFn);
        self.queue_draw();
    }
    pub fn set_content_width(&self, v: i32) {
        self.set("width", v.to_value());
    }
    pub fn set_content_height(&self, v: i32) {
        self.set("height", v.to_value());
    }
    pub fn content_width(&self) -> i32 {
        self.number("width") as i32
    }
    pub fn content_height(&self) -> i32 {
        self.number("height") as i32
    }
    /// Its pixels at a size in units and pixels for each unit.
    pub fn pixels(&self, w: f64, h: f64, scale: f64) -> Option<cairo::ImageSurface> {
        let f = self.attached::<DrawFn>("draw")?;
        let s = cairo::ImageSurface::create(cairo::Format::ARgb32, (w * scale).ceil().max(1.0) as i32, (h * scale).ceil().max(1.0) as i32).ok()?;
        let cr = cairo::Context::new(&s).ok()?;
        cr.scale(scale, scale);
        f(self, &cr, w as i32, h as i32);
        s.flush();
        Some(s)
    }
}

/// A list of all fonts of the computer, each in its own letters.
impl FontBox {
    pub fn new(names: &[String], pick: impl Fn(&str) + 'static) -> FontBox {
        let b: FontBox = new();
        b.set("items", Value::List(names.iter().map(ToValue::to_value).collect::<Vec<_>>().into()));
        b.on("picked", move |_, a| {
            if let Some(t) = a.first().and_then(Value::str) {
                pick(t);
            }
            Value::None
        });
        b
    }
    pub fn show_font(&self, n: &str) {
        self.set("text", n.to_value());
    }
}

// ---------------------------------------------------------------- windows

thread_local! {
    static THE: RefCell<Option<Application>> = const { RefCell::new(None) };
    static WINDOWS: RefCell<Vec<Window>> = const { RefCell::new(Vec::new()) };
    static LAST: RefCell<WeakRef<Window>> = RefCell::new(WeakRef::default());
}

impl Default for Window {
    fn default() -> Window {
        new()
    }
}

impl Window {
    pub fn set_default_icon_name(_: &str) {}
    pub fn list_toplevels() -> Vec<Widget> {
        WINDOWS.with(|w| w.borrow().iter().map(|w| w.clone().upcast()).collect())
    }
    pub fn present(&self) {
        let first = !self.flag("shown");
        WINDOWS.with(|w| {
            let mut w = w.borrow_mut();
            if !w.contains(self) {
                w.push(self.clone());
            }
        });
        LAST.with(|l| l.borrow().set(Some(self)));
        self.set("shown", true.to_value());
        wire::call("present", json!({ "id": self.id() }));
        if first {
            crate::front::mapped(self);
        }
    }
    /// Asks the window first; it can say no.
    pub fn close(&self) {
        if self.emit("close-request", &[]) != Value::Bool(true) {
            self.destroy();
        }
    }
    pub fn destroy(&self) {
        if self.flag("destroyed") {
            return;
        }
        self.set("destroyed", true.to_value());
        self.set("shown", false.to_value());
        wire::call("destroy", json!({ "id": self.id() }));
        let me = self.clone();
        WINDOWS.with(|w| w.borrow_mut().retain(|x| *x != me));
        if let Some(a) = Application::the() {
            a.forget_window(self);
        }
        for w in all_in(self) {
            w.emit("destroy", &[]);
            w.deaf();
        }
        self.kids().iter().for_each(Widget::leave);
        if let Some(a) = Application::the() {
            a.leave_if_done();
        }
    }
    /// The window is on its way out.
    pub fn connect_unrealize(&self, f: impl Fn(&Window) + 'static) {
        self.on("destroy", move |w, _| {
            f(w);
            Value::None
        });
    }
    pub fn connect_close_request(&self, f: impl Fn(&Window) -> glib::Propagation + 'static) {
        self.on("close-request", move |w, _| Value::Bool(f(w).is_stop()));
    }
    pub fn set_application(&self, a: Option<&Application>) {
        if let Some(a) = a {
            a.add_window(self);
        }
    }
    pub fn application(&self) -> Option<Application> {
        Application::the().filter(|_| self.flag("in-app"))
    }
    pub fn set_transient_for(&self, w: Option<&impl IsA<Window>>) {
        self.set("over", w.map_or(Value::None, |w| w.upcast_ref::<Window>().to_value()));
    }
    pub fn default_size(&self) -> (i32, i32) {
        (self.number("default-width") as i32, self.number("default-height") as i32)
    }
    pub fn set_default_size(&self, w: i32, h: i32) {
        self.set("default-width", w.to_value());
        self.set("default-height", h.to_value());
    }
    pub fn set_titlebar(&self, w: Option<&impl IsA<Widget>>) {
        self.set_kid("titlebar", w.map(|w| w.upcast_ref::<Widget>()));
    }
    pub fn set_default_widget(&self, w: Option<&impl IsA<Widget>>) {
        self.set("default-widget", w.map_or(Value::None, |w| w.upcast_ref::<Widget>().to_value()));
    }
    pub fn default_widget(&self) -> Option<Widget> {
        self.get("default-widget").get().ok()
    }
    pub fn set_focus(&self, w: Option<&impl IsA<Widget>>) {
        if let Some(w) = w {
            w.upcast_ref::<Widget>().grab_focus();
        }
    }
    pub fn fullscreen(&self) {
        self.set("screen", Value::None);
        self.set("fullscreen", true.to_value());
    }
    pub fn unfullscreen(&self) {
        self.set("fullscreen", false.to_value());
    }
    pub fn fullscreen_on_monitor(&self, m: &gdk::Monitor) {
        self.set("screen", m.id.to_value());
        self.set("fullscreen", true.to_value());
    }
    pub fn is_fullscreen(&self) -> bool {
        self.flag("fullscreen")
    }
    pub fn set_fullscreened(&self, v: bool) {
        self.set("fullscreen", v.to_value());
    }
    pub fn is_active(&self) -> bool {
        LAST.with(|l| l.borrow().upgrade()).is_some_and(|w| w == *self)
    }
    pub fn surface(&self) -> Option<gdk::Surface> {
        Some(gdk::Surface(self.id()))
    }
    pub(crate) fn focus_now(&self) -> Option<Widget> {
        self.attached::<WeakRef<Widget>>("focus").and_then(|w| w.upgrade())
    }
    pub(crate) fn set_focus_now(&self, w: Option<&Widget>) {
        let old = self.focus_now();
        if old.as_ref() == w {
            return;
        }
        self.part::<WeakRef<Widget>>("focus", WeakRef::default).set(w);
        crate::input::focus_moved(old.as_ref(), w);
        self.notify("focus-widget");
    }
    pub(crate) fn became_active(&self) {
        LAST.with(|l| l.borrow().set(Some(self)));
    }
    /// The dialog that lies over the window.
    pub fn visible_dialog(&self) -> Option<crate::dialogs::Dialog> {
        self.kids().into_iter().rev().find_map(|k| k.downcast::<crate::dialogs::Dialog>().ok())
    }
}
impl BreakpointBin {
    pub fn add_breakpoint(&self, b: Breakpoint) {
        self.part("breaks", || RefCell::new(Vec::<Breakpoint>::new())).borrow_mut().push(b);
    }
}
impl ApplicationWindow {
    pub fn add_breakpoint(&self, b: Breakpoint) {
        self.part("breaks", || RefCell::new(Vec::<Breakpoint>::new())).borrow_mut().push(b);
    }
}

/// A window and all parts in it.
pub(crate) fn all_in(w: &impl IsA<Widget>) -> Vec<Widget> {
    let mut out = vec![w.upcast_ref::<Widget>().clone()];
    let mut i = 0;
    while i < out.len() {
        let l = out[i].kids();
        out.extend(l);
        i += 1;
    }
    out
}

/// A part of the program that must not end yet.
pub struct Hold;
thread_local!(static HOLDS: Cell<u32> = const { Cell::new(0) });
impl Drop for Hold {
    fn drop(&mut self) {
        let _ = HOLDS.try_with(|h| h.set(h.get() - 1));
        if let Some(a) = Application::the() {
            a.leave_if_done();
        }
    }
}

impl Application {
    pub(crate) fn the() -> Option<Application> {
        THE.try_with(|t| t.borrow().clone()).ok().flatten()
    }
    pub fn hold(&self) -> Hold {
        HOLDS.with(|h| h.set(h.get() + 1));
        Hold
    }
    pub(crate) fn add_window(&self, w: &Window) {
        w.set("in-app", true.to_value());
        let l = self.part("windows", || RefCell::new(Vec::<WeakRef<Window>>::new()));
        if !l.borrow().iter().any(|x| x.upgrade().as_ref() == Some(w)) {
            l.borrow_mut().push(w.downgrade());
            self.emit("window-added", &[w.to_value()]);
        }
    }
    fn forget_window(&self, w: &Window) {
        self.part("windows", || RefCell::new(Vec::<WeakRef<Window>>::new())).borrow_mut().retain(|x| x.upgrade().is_some_and(|x| x != *w));
    }
    /// The one that was used last comes first.
    pub fn windows(&self) -> Vec<Window> {
        let mut l: Vec<Window> = self.part("windows", || RefCell::new(Vec::<WeakRef<Window>>::new())).borrow().iter().filter_map(WeakRef::upgrade).collect();
        l.sort_by_key(|w| !w.is_active());
        l
    }
    pub fn active_window(&self) -> Option<Window> {
        self.windows().into_iter().find(|w| w.flag("shown"))
    }
    fn leave_if_done(&self) {
        if self.windows().is_empty() && HOLDS.with(Cell::get) == 0 {
            // The next window can come in the same turn.
            let me = self.downgrade();
            glib::idle_add_local_once(move || {
                if me.upgrade().is_some_and(|a| a.windows().is_empty() && HOLDS.with(Cell::get) == 0) {
                    wire::call("quit", json!({}));
                }
            });
        }
    }
    pub fn quit(&self) {
        wire::call("quit", json!({}));
    }
    pub fn connect_startup(&self, f: impl Fn(&Application) + 'static) {
        self.on("startup", move |a, _| {
            f(a);
            Value::None
        });
    }
    pub fn connect_window_added(&self, f: impl Fn(&Application, &Window) + 'static) {
        self.on("window-added", move |a, v| {
            if let Some(Ok(w)) = v.first().map(|v| v.get::<Window>()) {
                f(a, &w);
            }
            Value::None
        });
    }
    pub fn connect_activate(&self, f: impl Fn(&Application) + 'static) {
        self.on("activate", move |a, _| {
            f(a);
            Value::None
        });
    }
    pub fn connect_open(&self, f: impl Fn(&Application, &[gio::File], &str) + 'static) {
        self.on("open", move |a, v| {
            if let Some(Ok(l)) = v.first().map(|v| v.get::<gdk::FileList>()) {
                f(a, l.files(), "");
            }
            Value::None
        });
    }
    /// Starts the program. It goes on as long as somebody turns the loop.
    pub fn register(&self) {
        THE.with(|t| t.replace(Some(self.clone())));
        self.emit("startup", &[]);
    }
    pub fn activate(&self) {
        self.emit("activate", &[]);
    }
    pub fn open(&self, l: &[gio::File]) {
        self.emit("open", &[Value::Any(std::rc::Rc::new(gdk::FileList::new(l.to_vec())))]);
    }
    pub fn set_accels_for_action(&self, a: &str, keys: &[&str]) {
        let l = self.part("accels", || RefCell::new(Vec::<(crate::input::Trigger, String)>::new()));
        l.borrow_mut().retain(|x| x.1 != a);
        l.borrow_mut().extend(keys.iter().filter_map(|k| Some((crate::input::Trigger::parse(k)?, a.to_string()))));
    }
    pub(crate) fn accels(&self) -> Vec<(crate::input::Trigger, String)> {
        self.part("accels", || RefCell::new(Vec::<(crate::input::Trigger, String)>::new())).borrow().clone()
    }
    #[allow(unused)]
    fn _a(_: &SimpleAction) {}
}

impl StyleManager {
    pub fn default() -> StyleManager {
        thread_local!(static S: StyleManager = new());
        S.with(Clone::clone)
    }
    pub fn is_dark(&self) -> bool {
        self.flag("dark")
    }
    pub fn is_high_contrast(&self) -> bool {
        self.flag("high-contrast")
    }
    pub fn set_color_scheme(&self, s: ColorScheme) {
        self.set("scheme", s.to_value());
        wire::call("scheme", json!({ "to": s.to_value().str() }));
        self.look();
    }
    /// The look of the system, as the screens tell it.
    pub fn system(&self, dark: bool, contrast: bool) {
        self.set("system-dark", dark.to_value());
        self.look();
        self.set("high-contrast", contrast.to_value());
    }
    fn look(&self) {
        let dark = match self.get("scheme").str() {
            Some("light") => false,
            Some("dark") => true,
            _ => self.flag("system-dark"),
        };
        self.set("dark", dark.to_value());
    }
}

// ---------------------------------------------------------------- bars, sides and rows

impl WindowTitle {
    pub fn new(t: &str, s: &str) -> WindowTitle {
        let w: WindowTitle = new();
        w.set_title(t);
        w.set_subtitle(s);
        w
    }
}
impl HeaderBar {
    pub fn pack_start(&self, w: &impl IsA<Widget>) {
        self.put_kid("start", w);
    }
    pub fn pack_end(&self, w: &impl IsA<Widget>) {
        self.put_kid("end", w);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
    pub fn set_show_end_title_buttons(&self, v: bool) {
        self.set("end-buttons", v.to_value());
    }
}
impl ToolbarView {
    pub fn add_top_bar(&self, w: &impl IsA<Widget>) {
        self.put_kid("top", w);
    }
    pub fn add_bottom_bar(&self, w: &impl IsA<Widget>) {
        self.put_kid("bottom", w);
    }
}
impl NavigationPage {
    pub fn new(w: &impl IsA<Widget>, title: &str) -> NavigationPage {
        let p: NavigationPage = new();
        p.set_kid("child", Some(w.upcast_ref()));
        p.set("title", title.to_value());
        p
    }
}
impl NavigationSplitView {
    pub fn set_sidebar(&self, p: Option<&NavigationPage>) {
        self.set_kid("side", p.map(|p| p.upcast_ref()));
    }
    pub fn set_content(&self, p: Option<&NavigationPage>) {
        self.set_kid("child", p.map(|p| p.upcast_ref()));
    }
}
impl Banner {
    pub fn connect_button_clicked(&self, f: impl Fn(&Banner) + 'static) {
        self.on("clicked", move |b, _| {
            f(b);
            Value::None
        });
    }
}
impl PreferencesPage {
    pub fn add(&self, g: &impl IsA<Widget>) {
        self.put_kid("item", g);
    }
    pub fn remove(&self, g: &impl IsA<Widget>) {
        g.upcast_ref::<Widget>().leave();
    }
}
impl PreferencesGroup {
    pub fn add(&self, r: &impl IsA<Widget>) {
        self.put_kid("item", r);
    }
    pub fn remove(&self, r: &impl IsA<Widget>) {
        r.upcast_ref::<Widget>().leave();
    }
}
impl ActionRow {
    #[allow(clippy::new_without_default)]
    pub fn new() -> ActionRow {
        new()
    }
    pub fn add_suffix(&self, w: &impl IsA<Widget>) {
        self.put_kid("end", w);
    }
    pub fn add_prefix(&self, w: &impl IsA<Widget>) {
        self.put_kid("start", w);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
}
impl ExpanderRow {
    pub fn add_row(&self, w: &impl IsA<Widget>) {
        self.put_kid("row", w);
    }
    pub fn add_suffix(&self, w: &impl IsA<Widget>) {
        self.put_kid("end", w);
    }
    pub fn add_prefix(&self, w: &impl IsA<Widget>) {
        self.put_kid("start", w);
    }
    pub fn remove(&self, w: &impl IsA<Widget>) {
        w.upcast_ref::<Widget>().leave();
    }
}
impl EntryRow {
    pub fn add_suffix(&self, w: &impl IsA<Widget>) {
        self.put_kid("end", w);
    }
}
impl SpinRow {
    pub fn with_range(min: f64, max: f64, step: f64) -> SpinRow {
        let s: SpinRow = new();
        s.set("min", min.to_value());
        s.set("max", max.to_value());
        s.set("step", step.to_value());
        s.set("value", min.to_value());
        s
    }
    pub fn update(&self) {}
    pub fn set_digits(&self, n: u32) {
        self.set("digits", n.to_value());
    }
    pub fn set_range(&self, min: f64, max: f64) {
        self.set("min", min.to_value());
        self.set("max", max.to_value());
    }
}

// ---------------------------------------------------------------- narrow windows

#[derive(Clone, Copy)]
pub enum BreakpointConditionLengthType {
    MaxWidth,
    MinWidth,
    MaxHeight,
}
#[derive(Clone, Copy)]
pub enum LengthUnit {
    Sp,
    Px,
}
pub struct BreakpointCondition(Vec<(BreakpointConditionLengthType, f64)>);
impl BreakpointCondition {
    pub fn new_length(t: BreakpointConditionLengthType, v: f64, _: LengthUnit) -> BreakpointCondition {
        BreakpointCondition(vec![(t, v)])
    }
    /// Both must be true.
    pub fn new_and(mut a: BreakpointCondition, b: BreakpointCondition) -> BreakpointCondition {
        a.0.extend(b.0);
        a
    }
}
struct Setter {
    on: WeakRef<Object>,
    name: &'static str,
    v: Value,
    /// The value from before.
    old: RefCell<Option<Value>>,
}
impl Breakpoint {
    pub fn new(c: BreakpointCondition) -> Breakpoint {
        let b: Breakpoint = new();
        b.attach("limits", c);
        b
    }
    pub fn add_setter(&self, o: &impl ObjectType, name: &'static str, v: Option<&Value>) {
        // The names of GTK that are other words on the way to the screens.
        let name = match name {
            "width-chars" => "chars",
            "show-sidebar" => "side-shown",
            n => n,
        };
        self.part("setters", || RefCell::new(Vec::<Setter>::new())).borrow_mut().push(Setter { on: o.object().downgrade(), name, v: v.cloned().unwrap_or_default(), old: RefCell::default() });
    }
    /// When it starts to count, and when it stops.
    pub fn connect_apply(&self, f: impl Fn(&Breakpoint) + 'static) {
        self.on("apply", move |b, _| {
            f(b);
            Value::None
        });
    }
    pub fn connect_unapply(&self, f: impl Fn(&Breakpoint) + 'static) {
        self.on("unapply", move |b, _| {
            f(b);
            Value::None
        });
    }
    fn fits(&self, w: f64, h: f64) -> bool {
        use BreakpointConditionLengthType as T;
        self.attached::<BreakpointCondition>("limits").is_some_and(|c| {
            c.0.iter().all(|(t, v)| match t {
                T::MaxWidth => w <= *v,
                T::MinWidth => w >= *v,
                T::MaxHeight => h <= *v,
            })
        })
    }
    fn turn(&self, on: bool) {
        for s in self.part("setters", || RefCell::new(Vec::<Setter>::new())).borrow().iter() {
            let Some(o) = s.on.upgrade() else { continue };
            if on {
                s.old.replace(Some(o.get(s.name)));
                o.set(s.name, s.v.clone());
            } else if let Some(v) = s.old.take() {
                o.set(s.name, v);
            }
        }
        self.emit(if on { "apply" } else { "unapply" }, &[]);
    }
}

/// Only the last breakpoint that fits counts, as in libadwaita.
pub(crate) fn breakpoints(w: &Widget, width: f64, height: f64) {
    let Some(l) = w.attached::<RefCell<Vec<Breakpoint>>>("breaks") else { return };
    let l = l.borrow();
    let now = l.iter().rposition(|b| b.fits(width, height));
    let was = w.get("break").int().map(|i| i as usize);
    if now == was {
        return;
    }
    if let Some(b) = was.and_then(|i| l.get(i)) {
        b.turn(false);
    }
    if let Some(b) = now.and_then(|i| l.get(i)) {
        b.turn(true);
    }
    w.set("break", now.map(|i| i as i32).to_value());
}

impl FileFilter {
    pub fn set_name(&self, n: Option<&str>) {
        self.set("name", n.to_value());
    }
    pub fn add_suffix(&self, e: &str) {
        let old = self.words("suffixes");
        self.set("suffixes", format!("{old} {e}").trim().to_value());
    }
    pub(crate) fn json(&self) -> serde_json::Value {
        json!({ "name": &*self.words("name"), "suffixes": self.words("suffixes").split_whitespace().collect::<Vec<_>>() })
    }
}

// ---------------------------------------------------------------- movement

#[derive(Clone, Copy)]
pub enum Easing {
    Linear,
    EaseOutCubic,
}
pub struct CallbackAnimationTarget(std::rc::Rc<dyn Fn(f64)>);
impl CallbackAnimationTarget {
    pub fn new(f: impl Fn(f64) + 'static) -> CallbackAnimationTarget {
        CallbackAnimationTarget(std::rc::Rc::new(f))
    }
}
/// A value that goes from one number to another.
pub struct TimedAnimation {
    on: Option<WeakRef<Widget>>,
    from: f64,
    to: f64,
    ms: u32,
    easing: Easing,
    target: Option<std::rc::Rc<dyn Fn(f64)>>,
}
impl TimedAnimation {
    pub fn builder() -> TimedAnimation {
        TimedAnimation { on: None, from: 0.0, to: 1.0, ms: 200, easing: Easing::Linear, target: None }
    }
    pub fn widget(mut self, w: &impl IsA<Widget>) -> Self {
        self.on = Some(w.upcast_ref::<Widget>().downgrade());
        self
    }
    pub fn value_from(mut self, v: f64) -> Self {
        self.from = v;
        self
    }
    pub fn value_to(mut self, v: f64) -> Self {
        self.to = v;
        self
    }
    pub fn duration(mut self, ms: u32) -> Self {
        self.ms = ms;
        self
    }
    pub fn easing(mut self, e: Easing) -> Self {
        self.easing = e;
        self
    }
    pub fn target(mut self, t: &CallbackAnimationTarget) -> Self {
        self.target = Some(t.0.clone());
        self
    }
    pub fn build(self) -> Self {
        self
    }
    /// Without movement in the settings of Windows, only the end shows.
    pub fn play(self) {
        let (Some(f), Some(w)) = (self.target, self.on.and_then(|w| w.upgrade())) else { return };
        if !w.settings().is_gtk_enable_animations() || self.ms == 0 {
            return f(self.to);
        }
        let start = Cell::new(None);
        let (from, to, ms, easing) = (self.from, self.to, f64::from(self.ms), self.easing);
        w.add_tick_callback(move |_, c| {
            let t0 = start.get().unwrap_or_else(|| {
                start.set(Some(c.frame_time()));
                c.frame_time()
            });
            let t = ((c.frame_time() - t0) as f64 / 1000.0 / ms).min(1.0);
            let k = match easing {
                Easing::Linear => t,
                Easing::EaseOutCubic => 1.0 - (1.0 - t).powi(3),
            };
            f(from + (to - from) * k);
            if t < 1.0 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
        });
    }
}
