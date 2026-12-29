//! The C interface of Voffice for the WinUI 3 program. All calls come from the thread of the windows.
//!
//! Text goes both ways as UTF-8 with a length. The other side gives back what it got from here with `vo_free`.
//! A panic never goes over the edge: the call then gives nothing, and the text of the panic is in the log.

#![allow(clippy::missing_safety_doc)]

pub mod start;
#[cfg(windows)]
mod printer;
#[cfg(windows)]
mod shell;
#[cfg(windows)]
mod spell;

use gtk::{front, glib, wire};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// Some bytes of Rust that the other side reads and gives back.
#[repr(C)]
pub struct Bytes {
    at: *mut u8,
    len: usize,
}

impl Bytes {
    const NONE: Bytes = Bytes { at: std::ptr::null_mut(), len: 0 };
    fn of(v: impl Into<Vec<u8>>) -> Bytes {
        let b = v.into().into_boxed_slice();
        let len = b.len();
        Bytes { at: Box::into_raw(b).cast(), len }
    }
}

/// Pixels: blue, green, red, alpha; the colours hold their alpha already.
#[repr(C)]
pub struct Pixels {
    data: Bytes,
    w: i32,
    h: i32,
}

type Ask = extern "C" fn(at: *const u8, len: usize) -> bool;
type Ring = extern "C" fn();

thread_local! {
    static ASK: Cell<Option<Ask>> = const { Cell::new(None) };
    /// The answer to a question, put here by the other side.
    static SAID: RefCell<Option<String>> = const { RefCell::new(None) };
}
static RING: std::sync::OnceLock<Ring> = std::sync::OnceLock::new();

fn safe<T>(none: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(none)
}

unsafe fn text<'a>(at: *const u8, len: usize) -> &'a str {
    if at.is_null() || len == 0 {
        return "";
    }
    // SAFETY: the caller gives UTF-8 that lives through the call.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(at, len) }).unwrap_or("")
}

fn json(t: &str) -> wire::Json {
    serde_json::from_str(t).unwrap_or(wire::Json::Null)
}

fn ask(q: &str) -> Option<String> {
    let f = ASK.get()?;
    if f(q.as_ptr(), q.len()) { SAID.with(|s| s.take()) } else { None }
}

/// Starts the program. `with`: what `start::Start` reads.
#[no_mangle]
pub unsafe extern "C" fn vo_start(ask_fn: Ask, ring: Ring, at: *const u8, len: usize) {
    ASK.set(Some(ask_fn));
    let _ = RING.set(ring);
    glib::set_bell(|| {
        if let Some(f) = RING.get() {
            f();
        }
    });
    wire::set_query(ask);
    // SAFETY: see `text`.
    let v = json(unsafe { text(at, len) });
    safe((), || start::start(&v));
}

/// Opens files in the program that runs: a list of paths. With none, the start window comes.
#[no_mangle]
pub unsafe extern "C" fn vo_open(at: *const u8, len: usize) {
    // SAFETY: see `text`.
    let v = json(unsafe { text(at, len) });
    safe((), || start::open(&v));
}

/// Does the work that waits and gives the changes for the screens. `wake`: milliseconds until the next work, or -1.
/// `moves`: something moves, so call again before the next picture of the screen.
#[no_mangle]
pub unsafe extern "C" fn vo_pump(tick: bool, wake: *mut i32, moves: *mut bool) -> Bytes {
    if tick {
        safe((), glib::run_ticks);
    }
    safe(false, glib::run_ready);
    let out = safe(None, wire::changes).map_or(Bytes::NONE, Bytes::of);
    // SAFETY: the caller gives two places to write to.
    unsafe {
        *wake = glib::next_wake().map_or(-1, |d| i32::try_from(d.as_millis()).unwrap_or(i32::MAX).saturating_add(i32::from(d.subsec_nanos() % 1_000_000 != 0)));
        *moves = glib::moves();
    }
    out
}

/// An event of a control. True: it is used, and the control must not use it too.
#[no_mangle]
pub unsafe extern "C" fn vo_event(id: u64, name: *const u8, name_len: usize, at: *const u8, len: usize) -> bool {
    // SAFETY: see `text`.
    let (n, v) = unsafe { (text(name, name_len), json(text(at, len))) };
    safe(false, || front::event(id, n, &v))
}

/// Asks something about a widget: `menu`, `place` or `text`.
#[no_mangle]
pub unsafe extern "C" fn vo_ask(id: u64, what: *const u8, what_len: usize, at: *const u8, len: usize) -> Bytes {
    // SAFETY: see `text`.
    let (n, v) = unsafe { (text(what, what_len), json(text(at, len))) };
    safe(Bytes::NONE, || Bytes::of(front::answer(id, n, &v).to_string()))
}

/// The answer to the question that `ask` gets now.
#[no_mangle]
pub unsafe extern "C" fn vo_say(at: *const u8, len: usize) {
    // SAFETY: see `text`.
    let t = unsafe { text(at, len) }.to_string();
    SAID.with(|s| s.replace(Some(t)));
}

/// The answer to a call that had a number.
#[no_mangle]
pub unsafe extern "C" fn vo_answer(id: u64, at: *const u8, len: usize) {
    // SAFETY: see `text`.
    let v = json(unsafe { text(at, len) });
    safe((), || wire::answer(id, Some(v)));
}

/// The look of Windows: dark, and more contrast.
#[no_mangle]
pub extern "C" fn vo_system(dark: bool, contrast: bool) {
    safe((), || adw::StyleManager::default().system(dark, contrast));
}

fn pixels(s: Option<cairo::ImageSurface>) -> Option<Pixels> {
    let mut s = s?;
    let data = s.data().ok()?.to_vec();
    Some(Pixels { data: Bytes::of(data), w: s.width(), h: s.height() })
}
const NO_PIXELS: Pixels = Pixels { data: Bytes::NONE, w: 0, h: 0 };

/// The pixels of a small drawing.
#[no_mangle]
pub extern "C" fn vo_pixels(id: u64, w: f64, h: f64, scale: f64) -> Pixels {
    safe(None, || pixels(front::pixels(id, w, h, scale))).unwrap_or(NO_PIXELS)
}

/// The pixels of a picture that a change named. They are here only once.
#[no_mangle]
pub extern "C" fn vo_picture(id: u64) -> Pixels {
    let get = || {
        let t = wire::picture(id)?;
        Some(Pixels { data: Bytes::of(t.premultiplied()), w: t.width(), h: t.height() })
    };
    safe(None, get).unwrap_or(NO_PIXELS)
}

/// The pixels of a canvas without the graphics card: for the tests, and when Direct3D does not work.
#[no_mangle]
pub extern "C" fn vo_canvas(id: u64, scale: f64) -> Pixels {
    safe(None, || pixels(front::frame(id, scale).and_then(|f| voffice_gpu::picture(&f, scale)))).unwrap_or(NO_PIXELS)
}

/// What Voffice put on the clipboard, in one form.
#[no_mangle]
pub unsafe extern "C" fn vo_clipboard(form: *const u8, len: usize) -> Bytes {
    // SAFETY: see `text`.
    let f = unsafe { text(form, len) };
    safe(None, || gtk::gdk::clipboard_bytes(f)).map_or(Bytes::NONE, Bytes::of)
}

/// A service of Windows: `files`, `trash`, `show-in-folder`, `recent` or `recent-clear`.
#[no_mangle]
pub unsafe extern "C" fn vo_shell(what: *const u8, what_len: usize, at: *const u8, len: usize) -> Bytes {
    // SAFETY: see `text`.
    let (n, v) = unsafe { (text(what, what_len), json(text(at, len))) };
    #[cfg(windows)]
    return safe(Bytes::NONE, || Bytes::of(shell::call(n, &v).to_string()));
    #[cfg(not(windows))]
    {
        let _ = (n, v);
        Bytes::NONE
    }
}

#[no_mangle]
pub unsafe extern "C" fn vo_free(b: Bytes) {
    if !b.at.is_null() {
        // SAFETY: the bytes come from `Bytes::of`, and the caller gives them back once.
        drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(b.at, b.len)) });
    }
}

#[cfg(windows)]
pub(crate) mod screen {
    use super::*;
    use std::collections::HashMap;
    use voffice_gpu::{Gpu, Panel};

    thread_local! {
        static GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
        static PANELS: RefCell<HashMap<u64, Panel>> = RefCell::default();
    }

    pub fn with_gpu<T>(f: impl FnOnce(&mut Gpu) -> windows::core::Result<T>) -> Result<T, String> {
        GPU.with(|g| {
            let mut g = g.borrow_mut();
            if g.is_none() {
                *g = Some(Gpu::new(false).or_else(|_| Gpu::new(true)).map_err(|e| e.to_string())?);
            }
            f(g.as_mut().ok_or("no graphics")?).map_err(|e| e.to_string())
        })
    }

    pub unsafe fn show(id: u64, panel: *mut c_void, scale: f64) -> bool {
        let mut slow = voffice_gpu::Slow::new();
        let Some(frame) = front::frame(id, scale) else { return true };
        let spent = gtk::pango::spent();
        slow.say(|| format!("what the view shows ({spent})"));
        let go = || {
            with_gpu(|gpu| {
                PANELS.with(|p| {
                    let mut p = p.borrow_mut();
                    if let std::collections::hash_map::Entry::Vacant(e) = p.entry(id) {
                        // SAFETY: the caller gives the panel that is on the screen now.
                        e.insert(unsafe { Panel::new(gpu, panel)? });
                    }
                    p.get_mut(&id).map_or(Ok(()), |p| p.show(gpu, &frame, scale))
                })
            })
        };
        if let Err(e) = go() {
            // The graphics card can go away: a new driver, another card, a remote session.
            eprintln!("voffice-draw: {e}");
            PANELS.with(|p| p.borrow_mut().clear());
            GPU.with(|g| g.replace(None));
            return go().map_err(|e| eprintln!("voffice-draw: {e}")).is_ok();
        }
        true
    }

    pub fn forget(id: u64) {
        let _ = PANELS.try_with(|p| p.borrow_mut().remove(&id));
    }
}

/// Draws a canvas on a SwapChainPanel of WinUI 3, given as its COM pointer. False: there is no graphics card that can do it.
#[no_mangle]
pub unsafe extern "C" fn vo_show(id: u64, panel: *mut c_void, scale: f64) -> bool {
    #[cfg(windows)]
    // SAFETY: the caller promises a live panel.
    return safe(false, || unsafe { screen::show(id, panel, scale) });
    #[cfg(not(windows))]
    {
        let _ = (id, panel, scale);
        false
    }
}

/// The panel of a canvas is gone.
#[no_mangle]
pub extern "C" fn vo_forget(id: u64) {
    #[cfg(windows)]
    safe((), || screen::forget(id));
    #[cfg(not(windows))]
    let _ = id;
}
