//! Actions, menus, files and lists.

use crate::glib::{self, Error, Priority};
use crate::object::{new, IsA, Object, ObjectType, SignalHandlerId};
use crate::value::{GString, ToValue, Value};
use crate::{wire, Window};
use serde_json::json;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub fn spawn_blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Result<T, String>> {
    let (a, r) = glib::reply();
    let go = move || {
        let v = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|_| "the work failed".to_string());
        a.answer(v);
    };
    // Reading a hard file can go deep.
    if let Err(e) = std::thread::Builder::new().stack_size(16 << 20).spawn(go) {
        eprintln!("no thread: {e}");
    }
    r
}

crate::class! {
    SimpleAction: Object;
    SimpleActionGroup: Object;
    Menu: Object;
    MenuItem: Object;
}

pub use crate::ActionMap;

impl SimpleAction {
    pub fn new(name: &str, kind: Option<&glib::VariantTy>) -> SimpleAction {
        let a: SimpleAction = new();
        a.set("name", name.to_value());
        a.set("enabled", true.to_value());
        a.set("takes", kind.is_some().to_value());
        a
    }
    pub fn new_stateful(name: &str, kind: Option<&glib::VariantTy>, first: &Value) -> SimpleAction {
        let a = SimpleAction::new(name, kind);
        a.set("state", first.clone());
        a
    }
    pub fn name(&self) -> GString {
        self.words("name")
    }
    pub fn is_enabled(&self) -> bool {
        self.flag("enabled")
    }
    pub fn set_enabled(&self, on: bool) {
        if self.set("enabled", on.to_value()) {
            wire::acts();
        }
    }
    pub fn state(&self) -> Option<Value> {
        Some(self.get("state")).filter(|v| *v != Value::None)
    }
    pub fn set_state(&self, v: &Value) {
        if self.set("state", v.clone()) {
            wire::acts();
        }
    }
    pub fn connect_activate(&self, f: impl Fn(&SimpleAction, Option<&Value>) + 'static) -> SignalHandlerId {
        use crate::object::ObjectExt;
        self.on("activate", move |a, v| {
            f(a, v.first().filter(|v| **v != Value::None));
            Value::None
        })
    }
    pub fn activate(&self, v: Option<&Value>) {
        if self.is_enabled() {
            self.emit("activate", &[v.cloned().unwrap_or_default()]);
        }
    }
}

type Actions = RefCell<Vec<SimpleAction>>;

/// What holds actions by their names.
pub trait ActionMapExt: IsA<ActionMap> {
    fn add_action(&self, a: &SimpleAction) {
        let l = self.object().part::<Actions>("actions", Actions::default);
        l.borrow_mut().retain(|x| x.name() != a.name());
        l.borrow_mut().push(a.clone());
        wire::acts();
    }
    fn lookup_action(&self, name: &str) -> Option<SimpleAction> {
        self.object().attached::<Actions>("actions")?.borrow().iter().find(|a| a.name() == name).cloned()
    }
    fn list_actions(&self) -> Vec<GString> {
        self.object().attached::<Actions>("actions").map(|l| l.borrow().iter().map(SimpleAction::name).collect()).unwrap_or_default()
    }
    fn activate_action(&self, name: &str, v: Option<&Value>) {
        if let Some(a) = self.lookup_action(name) {
            a.activate(v);
        }
    }
    fn action_parameter_type(&self, name: &str) -> Option<glib::VariantTy> {
        self.lookup_action(name).filter(|a| a.flag("takes")).map(|_| glib::VariantTy)
    }
}
impl<T: IsA<ActionMap>> ActionMapExt for T {}
impl IsA<ActionMap> for SimpleActionGroup {}

impl SimpleActionGroup {
    #[allow(clippy::new_without_default)]
    pub fn new() -> SimpleActionGroup {
        new()
    }
}

// ---------------------------------------------------------------- menus

#[derive(Clone)]
pub(crate) enum Entry {
    Item { label: String, action: String, target: Value },
    Part { title: Option<String>, menu: Menu, sub: bool },
}

type Entries = RefCell<Vec<Entry>>;

impl Menu {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Menu {
        new()
    }
    pub(crate) fn entries(&self) -> Rc<Entries> {
        self.part("entries", Entries::default)
    }
    pub fn n_items(&self) -> i32 {
        self.entries().borrow().len() as i32
    }
    pub fn append(&self, label: Option<&str>, action: Option<&str>) {
        self.append_item(&MenuItem::new(label, action));
    }
    pub fn append_item(&self, i: &MenuItem) {
        self.entries().borrow_mut().push(Entry::Item { label: i.words("label").to_string(), action: i.words("action").to_string(), target: i.get("target") });
    }
    pub fn append_section(&self, title: Option<&str>, m: &Menu) {
        self.entries().borrow_mut().push(Entry::Part { title: title.map(String::from), menu: m.clone(), sub: false });
    }
    pub fn prepend_section(&self, title: Option<&str>, m: &Menu) {
        self.entries().borrow_mut().insert(0, Entry::Part { title: title.map(String::from), menu: m.clone(), sub: false });
    }
    pub fn append_submenu(&self, title: Option<&str>, m: &Menu) {
        self.entries().borrow_mut().push(Entry::Part { title: title.map(String::from), menu: m.clone(), sub: true });
    }
    pub fn remove_all(&self) {
        self.entries().borrow_mut().clear();
    }
}

/// "win.zoom::50" is the action "win.zoom" with the text "50".
pub(crate) fn detailed(a: &str) -> (String, Value) {
    match a.split_once("::") {
        Some((a, t)) => (a.into(), t.to_value()),
        None => (a.into(), Value::None),
    }
}

impl MenuItem {
    pub fn new(label: Option<&str>, action: Option<&str>) -> MenuItem {
        let i: MenuItem = new();
        i.set("label", label.to_value());
        let (a, t) = detailed(action.unwrap_or(""));
        i.set("action", a.to_value());
        i.set("target", t);
        i
    }
    pub fn set_action_and_target_value(&self, a: Option<&str>, t: Option<&Value>) {
        self.set("action", a.unwrap_or("").to_value());
        self.set("target", t.cloned().unwrap_or_default());
    }
}

// ---------------------------------------------------------------- lists

/// A list of things of one type.
pub struct ListStore(Rc<RefCell<Vec<Value>>>);
impl Clone for ListStore {
    fn clone(&self) -> Self {
        ListStore(self.0.clone())
    }
}
impl ListStore {
    #[allow(clippy::new_ret_no_self)]
    pub fn new<T>() -> ListStore {
        ListStore(Rc::default())
    }
    pub fn append(&self, v: &impl ToValue) {
        self.0.borrow_mut().push(v.to_value());
    }
    pub(crate) fn all(&self) -> Vec<Value> {
        self.0.borrow().clone()
    }
}

/// The files that a dialog gave.
pub struct Files(pub(crate) Vec<File>);
impl Files {
    pub fn iter<T>(&self) -> impl Iterator<Item = Result<File, Error>> + '_ {
        self.0.iter().cloned().map(Ok)
    }
}

// ---------------------------------------------------------------- files

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IOErrorEnum {
    NotMounted,
    WrongEtag,
    Cancelled,
}

pub struct FileCreateFlags;
impl FileCreateFlags {
    pub const NONE: FileCreateFlags = FileCreateFlags;
}
pub struct MountMountFlags;
impl MountMountFlags {
    pub const NONE: MountMountFlags = MountMountFlags;
}

/// A file or a folder of this computer or of the network. Windows gives a folder for both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File(PathBuf);

impl File {
    pub fn for_path(p: impl AsRef<Path>) -> File {
        File(p.as_ref().to_path_buf())
    }
    pub fn for_uri(u: &str) -> File {
        let p = u.strip_prefix("file:///").map(|p| if cfg!(windows) { p.to_string() } else { format!("/{p}") }).or_else(|| u.strip_prefix("file://").map(|p| format!("//{p}")));
        File(PathBuf::from(p.map_or_else(|| u.to_string(), |p| unescape(&p))))
    }
    pub fn path(&self) -> Option<PathBuf> {
        Some(self.0.clone())
    }
    pub fn uri(&self) -> GString {
        let p = self.0.to_string_lossy().replace('\\', "/");
        let e: String = p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/:-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
        if let Some(net) = e.strip_prefix("//") { format!("file://{net}") } else { format!("file:///{}", e.trim_start_matches('/')) }.into()
    }
    pub fn basename(&self) -> Option<PathBuf> {
        self.0.file_name().map(PathBuf::from)
    }
    pub fn parent(&self) -> Option<File> {
        self.0.parent().map(File::for_path)
    }
    pub fn parse_name(&self) -> GString {
        self.0.to_string_lossy().into_owned().into()
    }
    pub async fn trash_future(&self, _: Priority) -> Result<(), Error> {
        let r = wire::ask("trash", json!({ "path": self.0.to_string_lossy() })).await;
        match r {
            Some(v) if v == true => Ok(()),
            Some(v) => Err(Error::new(v.as_str().unwrap_or("Windows did not move the file."))),
            None => Err(Error::new("Windows did not move the file.")),
        }
    }
}

fn unescape(t: &str) -> String {
    let b = t.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| t.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Bytes that came whole.
pub struct InputStream(Vec<u8>);
impl InputStream {
    pub(crate) fn new(v: Vec<u8>) -> InputStream {
        InputStream(v)
    }
    pub async fn read_bytes_future(&self, n: usize, _: Priority) -> Result<glib::Bytes, Error> {
        Ok(glib::Bytes::from(&self.0[..n.min(self.0.len())]))
    }
}

// ---------------------------------------------------------------- the program

#[derive(Clone, Copy, Default)]
pub struct ApplicationFlags(u32);
impl ApplicationFlags {
    pub const HANDLES_OPEN: ApplicationFlags = ApplicationFlags(4);
    pub const NON_UNIQUE: ApplicationFlags = ApplicationFlags(32);
}
impl std::ops::BitOr for ApplicationFlags {
    type Output = ApplicationFlags;
    fn bitor(self, o: Self) -> Self {
        ApplicationFlags(self.0 | o.0)
    }
}

#[allow(unused)]
fn _uses(_: &Window) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_of_files() {
        assert_eq!(unescape("a%20b%C3%A9%"), "a bé%");
        #[cfg(unix)]
        {
            let f = File::for_path("/a b/é.docx");
            assert_eq!(f.uri(), "file:///a%20b/%C3%A9.docx");
            assert_eq!(File::for_uri(&f.uri()), f);
        }
    }
}
