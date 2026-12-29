//! Keys, colours, pictures, the clipboard and the screens.

use crate::glib::{self, Bytes, Error, Type};
use crate::object::Class;
use crate::value::{FromValue, GString, ToValue, Value};
use crate::wire;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

pub const BUTTON_PRIMARY: u32 = 1;
pub const BUTTON_MIDDLE: u32 = 2;
pub const BUTTON_SECONDARY: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key(pub u32);

macro_rules! keys {
    ($($n:ident $v:literal)*) => {
        #[allow(non_upper_case_globals)]
        impl Key { $(pub const $n: Key = Key($v);)* }
        const NAMED: &[(&str, u32)] = &[$((stringify!($n), $v)),*];
    };
}
keys! {
    BackSpace 0xff08 Tab 0xff09 Return 0xff0d Escape 0xff1b Home 0xff50 Left 0xff51 Up 0xff52 Right 0xff53 Down 0xff54
    Page_Up 0xff55 Page_Down 0xff56 End 0xff57 Insert 0xff63 Menu 0xff67 KP_Enter 0xff8d KP_Add 0xffab KP_Subtract 0xffad
    ISO_Left_Tab 0xfe20 Delete 0xffff space 0x20 F1 0xffbe F2 0xffbf F3 0xffc0 F4 0xffc1 F5 0xffc2 F6 0xffc3 F7 0xffc4 F8 0xffc5
    F9 0xffc6 F10 0xffc7 F11 0xffc8 F12 0xffc9 plus 0x2b minus 0x2d equal 0x3d period 0x2e comma 0x2c semicolon 0x3b
    bracketleft 0x5b bracketright 0x5d backslash 0x5c slash 0x2f apostrophe 0x27 grave 0x60 asterisk 0x2a underscore 0x5f
    KP_Left 0xff96 KP_Up 0xff97 KP_Right 0xff98 KP_Down 0xff99 KP_Page_Up 0xff9a KP_Page_Down 0xff9b KP_Home 0xff95 KP_End 0xff9c KP_Delete 0xff9f KP_Insert 0xff9e
    KP_Tab 0xff89 KP_Space 0xff80 ISO_Enter 0xfe34 a 0x61 b 0x62 n 0x6e p 0x70 q 0x71 w 0x77 A 0x41 B 0x42 N 0x4e P 0x50 Q 0x51 W 0x57
    Shift_L 0xffe1 Shift_R 0xffe2 Control_L 0xffe3 Control_R 0xffe4 Alt_L 0xffe9 Alt_R 0xffea Caps_Lock 0xffe5
}

impl Key {
    pub fn to_unicode(self) -> Option<char> {
        match self.0 {
            0x20..=0x7e | 0xa0..=0xff => char::from_u32(self.0),
            v if v & 0xff00_0000 == 0x0100_0000 => char::from_u32(v & 0xff_ffff),
            _ => None,
        }
    }
    pub fn from_char(c: char) -> Key {
        let v = c as u32;
        Key(if v < 0x100 { v } else { v | 0x0100_0000 })
    }
    pub fn from_name(n: &str) -> Option<Key> {
        let mut it = n.chars();
        if let (Some(c), None) = (it.next(), it.next()) {
            return Some(Key::from_char(c));
        }
        NAMED.iter().find(|k| k.0 == n).map(|k| Key(k.1))
    }
    pub fn name(self) -> Option<GString> {
        NAMED.iter().find(|k| k.1 == self.0).map(|k| k.0.into())
    }
    pub fn to_lower(self) -> Key {
        self.to_unicode().and_then(|c| c.to_lowercase().next()).map_or(self, Key::from_char)
    }
    /// How a person reads it in a menu.
    pub fn label(self) -> String {
        match self {
            Key::Return => "Enter".into(),
            Key::Escape => "Esc".into(),
            Key::Page_Up => "PgUp".into(),
            Key::Page_Down => "PgDn".into(),
            Key::space => "Space".into(),
            Key::Delete => "Del".into(),
            Key::BackSpace => "Backspace".into(),
            k => match k.to_unicode() {
                Some(c) => c.to_uppercase().collect(),
                None => NAMED.iter().find(|n| n.1 == k.0).map_or(String::new(), |n| n.0.replace('_', " ")),
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ModifierType(pub u32);
impl ModifierType {
    pub const SHIFT_MASK: ModifierType = ModifierType(1);
    pub const CONTROL_MASK: ModifierType = ModifierType(4);
    pub const ALT_MASK: ModifierType = ModifierType(8);
    pub const SUPER_MASK: ModifierType = ModifierType(64);
    pub fn empty() -> ModifierType {
        ModifierType(0)
    }
    pub fn contains(self, o: ModifierType) -> bool {
        self.0 & o.0 == o.0
    }
    pub fn intersects(self, o: ModifierType) -> bool {
        self.0 & o.0 != 0
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}
impl BitOr for ModifierType {
    type Output = ModifierType;
    fn bitor(self, o: ModifierType) -> ModifierType {
        ModifierType(self.0 | o.0)
    }
}
impl BitOrAssign for ModifierType {
    fn bitor_assign(&mut self, o: ModifierType) {
        self.0 |= o.0;
    }
}
impl BitAnd for ModifierType {
    type Output = ModifierType;
    fn bitand(self, o: ModifierType) -> ModifierType {
        ModifierType(self.0 & o.0)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RGBA([f32; 4]);
impl RGBA {
    pub const WHITE: RGBA = RGBA([1.0; 4]);
    pub const BLACK: RGBA = RGBA([0.0, 0.0, 0.0, 1.0]);
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> RGBA {
        RGBA([r, g, b, a])
    }
    pub fn red(&self) -> f32 {
        self.0[0]
    }
    pub fn green(&self) -> f32 {
        self.0[1]
    }
    pub fn blue(&self) -> f32 {
        self.0[2]
    }
    pub fn alpha(&self) -> f32 {
        self.0[3]
    }
    pub fn set_alpha(&mut self, a: f32) {
        self.0[3] = a;
    }
    pub fn with_alpha(self, a: f32) -> RGBA {
        RGBA([self.0[0], self.0[1], self.0[2], a])
    }
    pub(crate) fn hex(&self) -> String {
        let f = |v: f32| (v * 255.0).round() as u8;
        format!("#{:02X}{:02X}{:02X}{:02X}", f(self.0[3]), f(self.0[0]), f(self.0[1]), f(self.0[2]))
    }
}
impl ToValue for RGBA {
    fn to_value(&self) -> Value {
        Value::Str(self.hex().into())
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rectangle(i32, i32, i32, i32);
impl Rectangle {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rectangle {
        Rectangle(x, y, w, h)
    }
    pub fn x(&self) -> i32 {
        self.0
    }
    pub fn y(&self) -> i32 {
        self.1
    }
    pub fn width(&self) -> i32 {
        self.2
    }
    pub fn height(&self) -> i32 {
        self.3
    }
}

// ---------------------------------------------------------------- pictures

struct Pixels {
    id: u64,
    w: i32,
    h: i32,
    /// Blue, green, red, alpha, multiplied by the alpha.
    data: Vec<u8>,
}

/// A picture that any thread can make and hold.
#[derive(Clone)]
pub struct Texture(Arc<Pixels>, Option<(f32, f32)>);
pub type Paintable = Texture;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MemoryFormat {
    B8g8r8a8Premultiplied,
    R8g8b8a8Premultiplied,
    R8g8b8a8,
}

pub struct MemoryTexture;
impl MemoryTexture {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(w: i32, h: i32, f: MemoryFormat, b: &Bytes, stride: usize) -> Texture {
        let (uw, uh) = (w.max(0) as usize, h.max(0) as usize);
        let mut data = Vec::with_capacity(uw * uh * 4);
        for y in 0..uh {
            let row = b.get(y * stride..y * stride + uw * 4).unwrap_or(&[]);
            match f {
                MemoryFormat::B8g8r8a8Premultiplied => data.extend_from_slice(row),
                _ => data.extend(row.as_chunks::<4>().0.iter().flat_map(|p| {
                    let m = |v: u8| if f == MemoryFormat::R8g8b8a8 { ((u32::from(v) * u32::from(p[3]) + 127) / 255) as u8 } else { v };
                    [m(p[2]), m(p[1]), m(p[0]), p[3]]
                })),
            }
            data.resize((y + 1) * uw * 4, 0);
        }
        Texture::make(w, h, data)
    }
}

impl PartialEq for Texture {
    fn eq(&self, o: &Texture) -> bool {
        self.0.id == o.0.id
    }
}

impl Texture {
    pub(crate) fn make(w: i32, h: i32, data: Vec<u8>) -> Texture {
        static N: AtomicU64 = AtomicU64::new(1);
        Texture(Arc::new(Pixels { id: N.fetch_add(1, Ordering::Relaxed), w, h, data }), None)
    }
    /// The same picture, that asks for this much room on the screen.
    pub(crate) fn with_size(&self, w: f32, h: f32) -> Texture {
        Texture(self.0.clone(), Some((w, h)))
    }
    /// The room that it asks for.
    pub(crate) fn natural(&self) -> (f32, f32) {
        self.1.unwrap_or((self.0.w as f32, self.0.h as f32))
    }
    pub fn static_type() -> Type {
        Type("picture")
    }
    pub fn upcast<T: From<Texture>>(self) -> T {
        self.into()
    }
    pub fn from_bytes(b: &Bytes) -> Result<Texture, Error> {
        if let Some(t) = svg(b) {
            return Ok(t);
        }
        let i = image::load_from_memory(b).map_err(Error::of)?.into_rgba8();
        Ok(MemoryTexture::new(i.width() as i32, i.height() as i32, MemoryFormat::R8g8b8a8, &Bytes::from(i.as_raw()), i.width() as usize * 4))
    }
    pub fn from_filename(p: impl AsRef<Path>) -> Result<Texture, Error> {
        Texture::from_bytes(&Bytes::from_owned(std::fs::read(p).map_err(Error::of)?))
    }
    pub fn width(&self) -> i32 {
        self.0.w
    }
    pub fn height(&self) -> i32 {
        self.0.h
    }
    pub fn id(&self) -> u64 {
        self.0.id
    }
    /// Blue, green, red and alpha, multiplied by the alpha, in rows without gaps.
    pub fn pixels(&self) -> &[u8] {
        &self.0.data
    }
    pub fn save_to_png_bytes(&self) -> Bytes {
        let mut out = std::io::Cursor::new(Vec::new());
        let _ = self.rgba().write_to(&mut out, image::ImageFormat::Png);
        Bytes::from_owned(out.into_inner())
    }
    pub fn save_to_png(&self, p: impl AsRef<Path>) -> Result<(), Error> {
        std::fs::write(p, &*self.save_to_png_bytes()).map_err(Error::of)
    }
    /// Its pixels: blue, green, red, alpha, with the alpha in the colours already.
    pub fn premultiplied(&self) -> Vec<u8> {
        self.0.data.clone()
    }
    fn rgba(&self) -> image::RgbaImage {
        let data = self.0.data.as_chunks::<4>().0.iter().flat_map(|p| {
            let c = |v: u8| (u32::from(v) * 255 + u32::from(p[3]) / 2).checked_div(p[3].into()).unwrap_or(0).min(255) as u8;
            [c(p[2]), c(p[1]), c(p[0]), p[3]]
        });
        image::RgbaImage::from_raw(self.0.w as u32, self.0.h as u32, data.collect()).unwrap_or_default()
    }
    /// The picture for the drawing code. The same picture comes back as the same surface, so its pixels stay on the graphics card.
    pub(crate) fn surface(&self) -> Option<cairo::ImageSurface> {
        thread_local!(static KEPT: RefCell<HashMap<u64, (cairo::ImageSurface, std::sync::Weak<Pixels>)>> = RefCell::default());
        KEPT.with(|k| {
            let mut k = k.borrow_mut();
            if let Some((s, _)) = k.get(&self.0.id) {
                return Some(s.clone());
            }
            k.retain(|_, v| v.1.strong_count() > 0);
            let mut s = cairo::ImageSurface::create(cairo::Format::ARgb32, self.0.w, self.0.h).ok()?;
            s.data().ok()?.copy_from_slice(&self.0.data);
            k.insert(self.0.id, (s.clone(), Arc::downgrade(&self.0)));
            Some(s)
        })
    }
}
impl ToValue for Texture {
    fn to_value(&self) -> Value {
        Value::Any(Rc::new(self.clone()))
    }
}
impl FromValue for Texture {
    fn from_value(v: &Value) -> Option<Texture> {
        match v {
            Value::Any(a) => a.downcast_ref::<Texture>().cloned(),
            _ => None,
        }
    }
}

/// An SVG file at its own size.
fn svg(b: &[u8]) -> Option<Texture> {
    let head = String::from_utf8_lossy(b.get(..b.len().min(600))?);
    if !head.contains("<svg") {
        return None;
    }
    let tree = resvg::usvg::Tree::from_data(b, &Default::default(), &Default::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = (8192.0 / w.max(h)).min(1.0);
    let mut p = resvg::tiny_skia::Pixmap::new((w * k).ceil() as u32, (h * k).ceil() as u32)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut p.as_mut());
    let mut data = p.data().to_vec();
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|c| c.swap(0, 2));
    Some(Texture::make(p.width() as i32, p.height() as i32, data))
}

// ---------------------------------------------------------------- the clipboard

/// What an app puts on the clipboard, in one or more forms.
#[derive(Clone, Default)]
pub struct ContentProvider(Vec<(String, Content)>);

#[derive(Clone)]
enum Content {
    Text(String),
    Bytes(Bytes),
    Picture(Texture),
}

impl ContentProvider {
    pub fn for_value(v: &Value) -> ContentProvider {
        ContentProvider(match v {
            Value::Str(s) => vec![("text".into(), Content::Text(s.to_string()))],
            v => v.get::<Texture>().map(|t| vec![("picture".into(), Content::Picture(t))]).unwrap_or_default(),
        })
    }
    pub fn for_bytes(kind: &str, b: &Bytes) -> ContentProvider {
        ContentProvider(vec![(kind.into(), Content::Bytes(b.clone()))])
    }
    pub fn new_union(l: &[ContentProvider]) -> ContentProvider {
        ContentProvider(l.iter().flat_map(|p| p.0.clone()).collect())
    }
}

/// The forms that the clipboard has now.
pub struct ContentFormats(Vec<String>);
impl ContentFormats {
    pub fn contains_type(&self, t: Type) -> bool {
        self.0.iter().any(|f| f == t.0)
    }
    pub fn contain_mime_type(&self, t: &str) -> bool {
        self.0.iter().any(|f| f == t)
    }
}

thread_local!(static OWN: RefCell<Option<ContentProvider>> = const { RefCell::new(None) });

/// What this app put on the clipboard, one form of it, as bytes: UTF-8 text, or a PNG picture.
pub fn clipboard_bytes(kind: &str) -> Option<Vec<u8>> {
    OWN.with(|o| {
        o.borrow().as_ref()?.0.iter().find(|c| c.0 == kind).map(|c| match &c.1 {
            Content::Text(t) => t.clone().into_bytes(),
            Content::Bytes(b) => b.to_vec(),
            Content::Picture(t) => t.save_to_png_bytes().to_vec(),
        })
    })
}

#[derive(Clone)]
pub struct Clipboard {
    primary: bool,
}

impl Clipboard {
    pub(crate) fn new(primary: bool) -> Clipboard {
        Clipboard { primary }
    }
    /// What is on it came from this program.
    pub fn is_local(&self) -> bool {
        wire::query("clipboard-own", json!({})).map_or_else(|| OWN.with(|o| o.borrow().is_some()), |v| v == true)
    }
    pub fn set_text(&self, t: &str) {
        let _ = self.set_content(Some(&ContentProvider::for_value(&t.to_value())));
    }
    pub fn set_texture(&self, t: &Texture) {
        let _ = self.set_content(Some(&ContentProvider::for_value(&t.to_value())));
    }
    pub fn set_content(&self, c: Option<&ContentProvider>) -> Result<(), Error> {
        // Windows has no clipboard for what is only selected.
        if self.primary {
            return Ok(());
        }
        let c = c.cloned().unwrap_or_default();
        let kinds: Vec<&String> = c.0.iter().map(|x| &x.0).collect();
        wire::call("clipboard", json!({ "forms": kinds }));
        OWN.with(|o| o.replace(Some(c)));
        Ok(())
    }
    pub fn formats(&self) -> ContentFormats {
        if self.primary {
            return ContentFormats(Vec::new());
        }
        let l = wire::query("clipboard-forms", json!({})).and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()));
        ContentFormats(l.unwrap_or_else(|| OWN.with(|o| o.borrow().as_ref().map(|c| c.0.iter().map(|x| x.0.clone()).collect()).unwrap_or_default())))
    }
    async fn read(&self, kind: &str) -> Result<Vec<u8>, Error> {
        if self.primary {
            return Err(Error::new("nothing"));
        }
        match wire::ask("clipboard-read", json!({ "form": kind })).await {
            Some(v) => {
                let t = v.as_str().ok_or_else(|| Error::new("nothing"))?;
                if kind == "picture" { wire::from_base64(t).ok_or_else(|| Error::new("nothing")) } else { Ok(t.as_bytes().to_vec()) }
            }
            None => clipboard_bytes(kind).ok_or_else(|| Error::new("nothing")),
        }
    }
    pub async fn read_text_future(&self) -> Result<Option<GString>, Error> {
        let b = self.read("text").await?;
        Ok(Some(String::from_utf8_lossy(&b).into_owned().into()))
    }
    pub async fn read_texture_future(&self) -> Result<Option<Texture>, Error> {
        let b = self.read("picture").await?;
        Texture::from_bytes(&Bytes::from_owned(b)).map(Some)
    }
    /// The bytes of one form, such as "text/html".
    pub async fn read_bytes_of(&self, kind: &str) -> Result<Bytes, Error> {
        self.read(kind).await.map(Bytes::from_owned)
    }
    pub async fn read_future(&self, kinds: &[&str], _: glib::Priority) -> Result<(crate::gio::InputStream, GString), Error> {
        for k in kinds {
            if let Ok(b) = self.read(k).await {
                return Ok((crate::gio::InputStream::new(b), (*k).into()));
            }
        }
        Err(Error::new("nothing"))
    }
}

// ---------------------------------------------------------------- the screens

#[derive(Clone, PartialEq, Debug)]
pub struct Monitor {
    pub(crate) id: String,
    pub(crate) rect: (i32, i32, i32, i32),
}
impl Monitor {
    pub fn geometry(&self) -> Rectangle {
        Rectangle(self.rect.0, self.rect.1, self.rect.2, self.rect.3)
    }
}
impl FromValue for Monitor {
    fn from_value(_: &Value) -> Option<Monitor> {
        None
    }
}

pub struct Monitors(Vec<Monitor>);
impl Monitors {
    pub fn n_items(&self) -> u32 {
        self.0.len() as u32
    }
    pub fn iter<T>(&self) -> impl Iterator<Item = Result<Monitor, Error>> + '_ {
        self.0.iter().cloned().map(Ok)
    }
}

#[derive(Clone)]
pub struct Surface(pub(crate) u64);

#[derive(Clone)]
pub struct Display;
impl Display {
    pub fn default() -> Option<Display> {
        Some(Display)
    }
    /// Asks each time: people plug screens in and out.
    pub fn monitors(&self) -> Monitors {
        Monitors(monitors(&wire::query("screens", json!({})).unwrap_or_default()))
    }
    pub fn monitor_at_surface(&self, s: &Surface) -> Option<Monitor> {
        monitors(&wire::query("screen-of", json!({ "id": s.0 })).unwrap_or_default()).into_iter().next()
    }
}

fn monitors(v: &serde_json::Value) -> Vec<Monitor> {
    let n = |m: &serde_json::Value, k: &str| m[k].as_f64().unwrap_or(0.0) as i32;
    v.as_array().map(|a| a.iter().map(|m| Monitor { id: m["id"].as_str().unwrap_or("").into(), rect: (n(m, "x"), n(m, "y"), n(m, "w"), n(m, "h")) }).collect()).unwrap_or_default()
}

pub struct FileList(Vec<crate::gio::File>);
impl FileList {
    pub fn static_type() -> Type {
        Type("files")
    }
    pub fn files(&self) -> &[crate::gio::File] {
        &self.0
    }
    pub(crate) fn new(l: Vec<crate::gio::File>) -> FileList {
        FileList(l)
    }
}
impl FromValue for FileList {
    fn from_value(v: &Value) -> Option<FileList> {
        match v {
            Value::Any(a) => a.downcast_ref::<FileList>().map(|l| FileList(l.0.clone())),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DragAction(pub u32);
impl DragAction {
    pub const COPY: DragAction = DragAction(1);
    pub const MOVE: DragAction = DragAction(2);
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ScrollUnit {
    Wheel,
    Surface,
}

pub struct Cursor;
impl Cursor {
    pub fn from_name(n: &str, _: Option<&Cursor>) -> Option<crate::CursorName> {
        Some(crate::CursorName(n.into()))
    }
}

#[allow(unused)]
fn _class(_: &Class) {}
