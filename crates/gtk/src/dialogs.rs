//! Dialogs over a window, and the dialogs of the system for files and colours.

use crate::controls::{FileFilter, PreferencesPage, Window};
use crate::gdk::RGBA;
use crate::gio::{File, Files, ListStore};
use crate::glib::{self, Error};
use crate::object::{new, Builder, Cast, IsA, Object, ObjectExt, ObjectType};
use crate::value::{GString, ToValue, Value};
use crate::widget::{words, Widget};
use crate::wire;
use serde_json::json;
use std::cell::RefCell;

crate::class! {
    Dialog: Widget;
    AlertDialog: Dialog, Widget;
    PreferencesDialog: Dialog, Widget;
    AboutDialog: Dialog, Widget;
    Answer: Widget;
}

words! {
    ResponseAppearance { Default "default", Suggested "suggested", Destructive "destructive" }
}

impl Dialog {
    pub fn builder() -> Builder<Dialog> {
        Builder(new())
    }
    #[allow(clippy::new_without_default)]
    pub fn new() -> Dialog {
        new()
    }
    pub fn add_breakpoint(&self, b: crate::controls::Breakpoint) {
        self.part("breaks", || RefCell::new(Vec::<crate::controls::Breakpoint>::new())).borrow_mut().push(b);
    }
    pub fn set_child(&self, w: Option<&impl IsA<Widget>>) {
        self.set_kid("child", w.map(|w| w.upcast_ref::<Widget>()));
    }
    pub fn title(&self) -> GString {
        self.get("title").str().unwrap_or_default().into()
    }
    pub fn set_title(&self, t: &str) {
        self.set("title", t.to_value());
    }
    pub fn set_content_width(&self, v: i32) {
        self.set("width", v.to_value());
    }
    pub fn set_content_height(&self, v: i32) {
        self.set("height", v.to_value());
    }
    pub fn set_can_close(&self, v: bool) {
        self.set("can-close", v.to_value());
    }
    pub fn set_focus(&self, w: Option<&impl IsA<Widget>>) {
        self.set("first-focus", w.map_or(Value::None, |w| w.upcast_ref::<Widget>().to_value()));
    }
    pub fn set_default_widget(&self, w: Option<&impl IsA<Widget>>) {
        self.set("default-widget", w.map_or(Value::None, |w| w.upcast_ref::<Widget>().to_value()));
    }
    /// The one that Enter presses.
    pub fn default_widget(&self) -> Option<Widget> {
        if self.is::<AlertDialog>() {
            let id = self.words("default");
            return self.kids().into_iter().find(|k| k.is::<Answer>() && *k.words("answer") == *id);
        }
        self.get("default-widget").get().ok()
    }
    pub fn present(&self, over: Option<&impl IsA<Widget>>) {
        let win = over.and_then(|w| w.upcast_ref::<Widget>().window()).or_else(|| crate::controls::Application::the().and_then(|a| a.active_window()));
        let Some(win) = win else { return };
        win.put_kid("dialog", self);
        win.set_focus_now(None);
        crate::front::mapped(self);
        win.notify("dialog");
        self.emit("show", &[]);
        if let Ok(w) = self.get("first-focus").get::<Widget>() {
            w.grab_focus();
        }
    }
    pub fn close(&self) -> bool {
        if self.get("can-close") == Value::Bool(false) {
            self.emit("close-attempt", &[]);
            return false;
        }
        self.force_close();
        true
    }
    pub fn force_close(&self) {
        let me = self.clone();
        let Some(win) = self.window() else { return };
        self.upcast_ref::<Widget>().leave();
        win.set_focus_now(None);
        me.emit("closed", &[]);
        if let Some(a) = me.downcast_ref::<AlertDialog>() {
            a.answered(&a.words("close"));
        }
        win.notify("dialog");
    }
    pub fn connect_closed(&self, f: impl Fn(&Dialog) + 'static) {
        self.on("closed", move |d, _| {
            f(d);
            Value::None
        });
    }
    pub fn connect_close_attempt(&self, f: impl Fn(&Dialog) + 'static) {
        self.on("close-attempt", move |d, _| {
            f(d);
            Value::None
        });
    }
}

type Wait = RefCell<Option<glib::Asked<GString>>>;

impl AlertDialog {
    pub fn builder() -> Builder<AlertDialog> {
        Builder(new())
    }
    pub fn add_response(&self, id: &str, label: &str) {
        let a: Answer = new();
        a.set("answer", id.to_value());
        a.set("label", label.to_value());
        self.put_kid("answer", &a);
    }
    pub fn add_responses(&self, l: &[(&str, &str)]) {
        l.iter().for_each(|(i, t)| self.add_response(i, t));
    }
    fn response(&self, id: &str) -> Option<Widget> {
        self.kids().into_iter().find(|k| k.is::<Answer>() && *k.words("answer") == *id)
    }
    pub fn set_response_appearance(&self, id: &str, a: ResponseAppearance) {
        if let Some(r) = self.response(id) {
            r.set("look", a.to_value());
        }
    }
    pub fn set_response_enabled(&self, id: &str, v: bool) {
        if let Some(r) = self.response(id) {
            r.set_sensitive(v);
        }
    }
    pub fn set_default_response(&self, id: Option<&str>) {
        self.set("default", id.to_value());
    }
    pub fn set_extra_child(&self, w: Option<&impl IsA<Widget>>) {
        self.set_kid("extra", w.map(|w| w.upcast_ref::<Widget>()));
    }
    pub fn extra_child(&self) -> Option<Widget> {
        self.kid("extra")
    }
    pub fn set_body(&self, t: &str) {
        self.set("body", t.to_value());
    }
    pub fn set_heading(&self, t: Option<&str>) {
        self.set("heading", t.to_value());
    }
    /// Shows it and waits for an answer.
    pub async fn choose_future(self, over: Option<&impl IsA<Widget>>) -> GString {
        let (a, r) = glib::reply();
        self.part::<Wait>("wait", Wait::default).replace(Some(a));
        self.present(over);
        // Without a window nobody can answer.
        if self.window().is_none() {
            return self.words("close");
        }
        r.await
    }
    fn answered(&self, id: &str) {
        let a = self.attached::<Wait>("wait").and_then(|w| w.borrow_mut().take());
        if let Some(a) = a {
            a.answer(id.into());
        }
        self.emit("response", &[id.to_value()]);
    }
    /// The person pressed a button.
    pub(crate) fn respond(&self, id: &str) {
        self.set("close", id.to_value());
        self.force_close();
    }
    pub fn connect_response(&self, _: Option<&str>, f: impl Fn(&AlertDialog, &str) + 'static) {
        self.on("response", move |d, a| {
            f(d, a.first().and_then(Value::str).unwrap_or(""));
            Value::None
        });
    }
}
impl Answer {
    pub fn label(&self) -> GString {
        self.words("label").into()
    }
    pub(crate) fn press(&self) {
        if !self.is_sensitive() {
            return;
        }
        if let Some(d) = self.parent().and_then(|p| p.downcast::<AlertDialog>().ok()) {
            d.respond(&self.words("answer"));
        }
    }
}

impl PreferencesDialog {
    pub fn builder() -> Builder<PreferencesDialog> {
        Builder(new())
    }
    pub fn add(&self, p: &PreferencesPage) {
        self.put_kid("page", p);
    }
}

#[derive(Clone, Copy)]
pub enum License {
    Apache20,
    Custom,
}
impl ToValue for License {
    fn to_value(&self) -> Value {
        match self {
            License::Apache20 => "Apache License 2.0".to_value(),
            License::Custom => Value::None,
        }
    }
}
impl AboutDialog {
    pub fn builder() -> Builder<AboutDialog> {
        Builder(new())
    }
    pub fn add_legal_section(&self, title: &str, copyright: Option<&str>, _: License, text: Option<&str>) {
        let mut l = match self.get("legal") {
            Value::List(l) => (*l).clone(),
            _ => Vec::new(),
        };
        l.push(Value::List(vec![title.to_value(), copyright.to_value(), text.to_value()].into()));
        self.set("legal", Value::List(l.into()));
    }
}
impl Builder<AboutDialog> {
    pub fn license_type(self, l: License) -> Self {
        self.with("license", l)
    }
}

// ---------------------------------------------------------------- the dialogs of the system

crate::class! {
    FileDialog: Object;
    ColorDialog: Object;
}

fn window_id(w: Option<&impl IsA<Window>>) -> u64 {
    w.map_or(0, |w| w.object().id())
}

impl FileDialog {
    pub fn builder() -> Builder<FileDialog> {
        Builder(new())
    }
    pub fn set_default_filter(&self, f: Option<&FileFilter>) {
        if let Some(f) = f {
            self.attach("first", f.clone());
        }
    }
    pub fn set_initial_folder(&self, f: Option<&File>) {
        self.set("folder", f.and_then(File::path).map(|p| p.to_string_lossy().into_owned()).to_value());
    }
    pub fn set_filters(&self, l: Option<&ListStore>) {
        if let Some(l) = l {
            let v: Vec<FileFilter> = l.all().iter().filter_map(|v| v.get().ok()).collect();
            self.attach("filters", v);
        }
    }
    async fn run(&self, how: &str, win: Option<&impl IsA<Window>>) -> Result<Vec<File>, Error> {
        let filters = self.attached::<Vec<FileFilter>>("filters");
        let first = self.attached::<FileFilter>("first");
        let at = filters.as_ref().and_then(|l| l.iter().position(|f| first.as_ref().is_some_and(|x| **x == *f))).unwrap_or(0);
        let l: Vec<_> = filters.map(|l| l.iter().map(FileFilter::json).collect()).unwrap_or_default();
        let s = |n: &str| self.get(n).str().map(String::from);
        let r = wire::ask("files", json!({ "how": how, "window": window_id(win), "title": s("title"), "filters": l, "filter": at, "name": s("initial-name"), "folder": s("folder") })).await;
        let l: Vec<File> = r.and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(File::for_path)).collect())).unwrap_or_default();
        if l.is_empty() { Err(Error::new("stopped")) } else { Ok(l) }
    }
    pub async fn open_future(&self, w: Option<&impl IsA<Window>>) -> Result<File, Error> {
        self.run("open", w).await.map(|mut l| l.remove(0))
    }
    pub async fn open_multiple_future(&self, w: Option<&impl IsA<Window>>) -> Result<Files, Error> {
        self.run("open-many", w).await.map(Files)
    }
    pub async fn save_future(&self, w: Option<&impl IsA<Window>>) -> Result<File, Error> {
        self.run("save", w).await.map(|mut l| l.remove(0))
    }
    pub async fn select_folder_future(&self, w: Option<&impl IsA<Window>>) -> Result<File, Error> {
        self.run("folder", w).await.map(|mut l| l.remove(0))
    }
}

impl ColorDialog {
    pub fn builder() -> Builder<ColorDialog> {
        Builder(new())
    }
    pub async fn choose_rgba_future(&self, w: Option<&impl IsA<Window>>, first: Option<&RGBA>) -> Result<RGBA, Error> {
        let r = wire::ask("color", json!({ "window": window_id(w), "title": self.get("title").str(), "alpha": self.flag("alpha"), "first": first.map(RGBA::hex) })).await;
        let c = r.and_then(|v| v.as_u64()).ok_or_else(|| Error::new("stopped"))? as u32;
        let f = |k: u32| (c >> k & 255) as f32 / 255.0;
        Ok(RGBA::new(f(16), f(8), f(0), f(24)))
    }
}

/// Opens an address with the program that the person has for it.
pub struct UriLauncher(String);
impl UriLauncher {
    pub fn new(u: &str) -> UriLauncher {
        UriLauncher(u.into())
    }
    pub async fn launch_future(&self, _: Option<&impl IsA<Window>>) -> Result<(), Error> {
        match wire::ask("open-link", json!({ "to": self.0 })).await {
            Some(v) if v == true => Ok(()),
            _ => Err(Error::new("Windows did not open it.")),
        }
    }
}

pub struct FileLauncher(Option<File>);
impl FileLauncher {
    pub fn new(f: Option<&File>) -> FileLauncher {
        FileLauncher(f.cloned())
    }
    async fn go(&self, how: &str) -> Result<(), Error> {
        let p = self.0.as_ref().and_then(File::path).unwrap_or_default();
        match wire::ask(how, json!({ "path": p.to_string_lossy() })).await {
            Some(v) if v == true => Ok(()),
            _ => Err(Error::new("Windows did not open it.")),
        }
    }
    pub async fn open_containing_folder_future(&self, _: Option<&impl IsA<Window>>) -> Result<(), Error> {
        self.go("show-in-folder").await
    }
    pub async fn launch_future(&self, _: Option<&impl IsA<Window>>) -> Result<(), Error> {
        self.go("open-file").await
    }
}

#[allow(unused)]
fn _t<T: ObjectType>(_: T) {}
