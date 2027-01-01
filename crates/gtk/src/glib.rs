//! The main loop with its timers and tasks, dates, bytes and small things of the system.

pub use crate::object::{Object, SignalHandlerId, WeakRef};
pub use crate::value::{GString, Value};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ffi::OsString;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

pub type Variant = Value;

pub struct VariantTy;
impl VariantTy {
    pub const STRING: &'static VariantTy = &VariantTy;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    Stop,
    Proceed,
}
impl From<bool> for Propagation {
    fn from(b: bool) -> Propagation {
        if b { Propagation::Stop } else { Propagation::Proceed }
    }
}
impl Propagation {
    pub fn is_stop(self) -> bool {
        self == Propagation::Stop
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlFlow {
    Continue,
    Break,
}

pub struct Priority;
impl Priority {
    pub const DEFAULT: Priority = Priority;
}

// ---------------------------------------------------------------- the loop

type Task = Pin<Box<dyn Future<Output = ()>>>;
type Timer = Box<dyn FnMut() -> ControlFlow>;

#[derive(Default)]
struct Loop {
    tasks: RefCell<HashMap<u64, Task>>,
    timers: RefCell<BTreeMap<(Instant, u64), (Duration, Timer)>>,
    idle: RefCell<VecDeque<Box<dyn FnOnce()>>>,
    ticks: RefCell<Vec<(u64, Timer)>>,
    /// Timers that ended while they ran.
    ended: RefCell<Vec<u64>>,
    busy: Cell<bool>,
}

thread_local!(static LOOP: Loop = Loop::default());

/// The tasks that can go on.
static READY: Mutex<VecDeque<u64>> = Mutex::new(VecDeque::new());
/// Work from other threads.
static MAIN: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(Vec::new());
static BELL: OnceLock<fn()> = OnceLock::new();

/// `f` runs on any thread when there is work for the loop.
pub fn set_bell(f: fn()) {
    let _ = BELL.set(f);
}

fn ring() {
    if let Some(f) = BELL.get() {
        f();
    }
}

struct Call(u64);

impl Wake for Call {
    fn wake(self: Arc<Self>) {
        READY.lock().unwrap_or_else(|e| e.into_inner()).push_back(self.0);
        ring();
    }
}

/// The end of a task.
pub struct JoinHandle<T>(Rc<RefCell<Outcome<T>>>);

struct Outcome<T> {
    done: Option<T>,
    wait: Option<Waker>,
}

impl<T> Future for JoinHandle<T> {
    type Output = Result<T, String>;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut o = self.0.borrow_mut();
        match o.done.take() {
            Some(v) => Poll::Ready(Ok(v)),
            None => {
                o.wait = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

pub fn spawn_future_local<T: 'static>(f: impl Future<Output = T> + 'static) -> JoinHandle<T> {
    let out = Rc::new(RefCell::new(Outcome { done: None, wait: None }));
    let to = out.clone();
    let id = crate::object::number();
    let task: Task = Box::pin(async move {
        let v = f.await;
        let mut o = to.borrow_mut();
        o.done = Some(v);
        if let Some(w) = o.wait.take() {
            w.wake();
        }
    });
    LOOP.with(|l| l.tasks.borrow_mut().insert(id, task));
    READY.lock().unwrap_or_else(|e| e.into_inner()).push_back(id);
    ring();
    JoinHandle(out)
}

/// One wait for an answer from somewhere else.
pub struct Reply<T>(Arc<Mutex<(Option<T>, Option<Waker>)>>);
pub struct Asked<T>(Arc<Mutex<(Option<T>, Option<Waker>)>>);

pub fn reply<T>() -> (Asked<T>, Reply<T>) {
    let a = Arc::new(Mutex::new((None, None)));
    (Asked(a.clone()), Reply(a))
}
impl<T> Asked<T> {
    pub fn answer(self, v: T) {
        let w = {
            let mut a = self.0.lock().unwrap_or_else(|e| e.into_inner());
            a.0 = Some(v);
            a.1.take()
        };
        if let Some(w) = w {
            w.wake();
        }
    }
}
impl<T> Future for Reply<T> {
    type Output = T;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut a = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match a.0.take() {
            Some(v) => Poll::Ready(v),
            None => {
                a.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

#[derive(Debug)]
pub struct SourceId(u64);

impl SourceId {
    pub fn remove(self) {
        LOOP.with(|l| {
            let mut t = l.timers.borrow_mut();
            let at = t.keys().find(|k| k.1 == self.0).copied();
            let old = at.and_then(|k| t.remove(&k));
            drop(t);
            if old.is_none() {
                l.ended.borrow_mut().push(self.0);
            }
        });
    }
}

fn timer(every: Duration, f: Timer) -> SourceId {
    let id = crate::object::number();
    LOOP.with(|l| l.timers.borrow_mut().insert((Instant::now() + every, id), (every, f)));
    ring();
    SourceId(id)
}

pub fn timeout_add_local(every: Duration, f: impl FnMut() -> ControlFlow + 'static) -> SourceId {
    timer(every, Box::new(f))
}

pub fn timeout_add_seconds_local(every: u32, f: impl FnMut() -> ControlFlow + 'static) -> SourceId {
    timer(Duration::from_secs(every.into()), Box::new(f))
}

pub fn timeout_add_local_once(after: Duration, f: impl FnOnce() + 'static) -> SourceId {
    let mut f = Some(f);
    timer(
        after,
        Box::new(move || {
            if let Some(f) = f.take() {
                f();
            }
            ControlFlow::Break
        }),
    )
}

/// From any thread: `f` runs in the thread of the screens.
pub fn idle_add_once(f: impl FnOnce() + Send + 'static) {
    MAIN.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(f));
    ring();
}

pub fn idle_add_local_once(f: impl FnOnce() + 'static) {
    // At the end of a thread the loop is gone, and so is all that could wait for it.
    let _ = LOOP.try_with(|l| l.idle.borrow_mut().push_back(Box::new(f)));
    ring();
}

pub async fn timeout_future(d: Duration) {
    let (a, r) = reply();
    timeout_add_local_once(d, move || a.answer(()));
    r.await
}

/// `f` runs before each picture of the screen.
pub(crate) fn tick(f: impl FnMut() -> ControlFlow + 'static) {
    LOOP.with(|l| l.ticks.borrow_mut().push((crate::object::number(), Box::new(f))));
    ring();
}

pub fn moves() -> bool {
    LOOP.with(|l| !l.ticks.borrow().is_empty())
}

pub fn run_ticks() {
    let l = LOOP.with(|l| std::mem::take(&mut *l.ticks.borrow_mut()));
    for (id, mut f) in l {
        if f() == ControlFlow::Continue {
            LOOP.with(|l| l.ticks.borrow_mut().push((id, f)));
        }
    }
}

/// Does the work that waits. Gives true when there was some.
pub fn run_ready() -> bool {
    // A call from inside a task: the outer one goes on with the rest.
    if LOOP.with(|l| l.busy.replace(true)) {
        return false;
    }
    // Also when a task ends in a panic.
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            LOOP.with(|l| l.busy.set(false));
        }
    }
    let _done = Done;
    let mut any = false;
    for _ in 0..200 {
        let mut now = false;
        let n = READY.lock().unwrap_or_else(|e| e.into_inner()).len();
        for _ in 0..n {
            let Some(id) = READY.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else { break };
            let Some(mut t) = LOOP.with(|l| l.tasks.borrow_mut().remove(&id)) else { continue };
            now = true;
            let w = Waker::from(Arc::new(Call(id)));
            if t.as_mut().poll(&mut Context::from_waker(&w)).is_pending() {
                LOOP.with(|l| l.tasks.borrow_mut().insert(id, t));
            }
        }
        loop {
            let at = Instant::now();
            let Some(((due, id), (every, mut f))) = LOOP.with(|l| {
                let mut t = l.timers.borrow_mut();
                let k = *t.keys().next().filter(|k| k.0 <= at)?;
                t.remove(&k).map(|v| (k, v))
            }) else {
                break;
            };
            now = true;
            let go = f() == ControlFlow::Continue;
            LOOP.with(|l| {
                let mut e = l.ended.borrow_mut();
                let ended = e.iter().position(|x| *x == id).map(|i| e.swap_remove(i)).is_some();
                if go && !ended {
                    l.timers.borrow_mut().insert(((due + every).max(Instant::now()), id), (every, f));
                }
            });
            if every.is_zero() {
                break;
            }
        }
        LOOP.with(|l| l.ended.borrow_mut().clear());
        let far = std::mem::take(&mut *MAIN.lock().unwrap_or_else(|e| e.into_inner()));
        for f in far {
            now = true;
            f();
        }
        let idle = LOOP.with(|l| std::mem::take(&mut *l.idle.borrow_mut()));
        for f in idle {
            now = true;
            f();
        }
        any |= now;
        if !now {
            break;
        }
    }
    any
}

/// How long the loop can sleep: None until something rings the bell.
pub fn next_wake() -> Option<Duration> {
    if LOOP.with(|l| !l.idle.borrow().is_empty()) || !READY.lock().unwrap_or_else(|e| e.into_inner()).is_empty() || !MAIN.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return Some(Duration::ZERO);
    }
    LOOP.with(|l| l.timers.borrow().keys().next().map(|k| k.0.saturating_duration_since(Instant::now())))
}

pub struct MainContext;
impl MainContext {
    pub fn default() -> MainContext {
        MainContext
    }
    /// One turn of the loop, for the tests: nobody shows the screens there.
    pub fn iteration(&self, _: bool) -> bool {
        let a = run_ready();
        let moved = moves();
        run_ticks();
        crate::wire::alone();
        a || moved
    }
}

// ---------------------------------------------------------------- data

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bytes(Arc<Vec<u8>>);
impl Bytes {
    pub fn from_owned(v: impl Into<Vec<u8>>) -> Bytes {
        Bytes(Arc::new(v.into()))
    }
    pub fn from(v: &[u8]) -> Bytes {
        Bytes(Arc::new(v.to_vec()))
    }
}
impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

/// An INI file.
#[derive(Default)]
pub struct KeyFile(RefCell<Vec<String>>);

pub enum KeyFileFlags {}
#[allow(non_upper_case_globals)]
impl KeyFileFlags {
    pub const NONE: u8 = 0;
    pub const KEEP_COMMENTS: u8 = 1;
}

impl KeyFile {
    pub fn new() -> KeyFile {
        KeyFile::default()
    }
    pub fn load_from_file(&self, p: impl AsRef<Path>, _: u8) -> Result<(), Error> {
        let t = std::fs::read_to_string(p).map_err(Error::of)?;
        self.0.replace(t.lines().map(String::from).collect());
        Ok(())
    }
    fn at(&self, group: &str, key: &str) -> Option<usize> {
        let mut inside = false;
        for (i, l) in self.0.borrow().iter().enumerate() {
            let l = l.trim();
            if l.starts_with('[') {
                inside = l.trim_matches(['[', ']']) == group;
            } else if inside && l.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
                return Some(i);
            }
        }
        None
    }
    pub fn string(&self, group: &str, key: &str) -> Result<GString, Error> {
        let i = self.at(group, key).ok_or_else(|| Error::new("no such key"))?;
        let l = self.0.borrow()[i].clone();
        let v = l.split_once('=').map_or("", |x| x.1).trim();
        let (mut out, mut it) = (String::new(), v.chars());
        while let Some(c) = it.next() {
            match (c, c == '\\') {
                (_, false) => out.push(c),
                _ => match it.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('s') => out.push(' '),
                    Some(k) => out.push(k),
                    None => {}
                },
            }
        }
        Ok(out.into())
    }
    pub fn set_string(&self, group: &str, key: &str, v: &str) {
        let mut v = v.replace('\\', "\\\\").replace('\n', "\\n");
        if v.starts_with(' ') {
            v = format!("\\s{}", &v[1..]);
        }
        let line = format!("{key}={v}");
        if let Some(i) = self.at(group, key) {
            self.0.borrow_mut()[i] = line;
            return;
        }
        let mut l = self.0.borrow_mut();
        let head = format!("[{group}]");
        match l.iter().position(|x| x.trim() == head) {
            Some(i) => {
                let end = l[i + 1..].iter().position(|x| x.trim().starts_with('[')).map_or(l.len(), |k| i + 1 + k);
                l.insert(end, line);
            }
            None => l.extend([head, line]),
        }
    }
    pub fn remove_key(&self, group: &str, key: &str) -> Result<(), Error> {
        let i = self.at(group, key).ok_or_else(|| Error::new("no such key"))?;
        self.0.borrow_mut().remove(i);
        Ok(())
    }
    pub fn save_to_file(&self, p: impl AsRef<Path>) -> Result<(), Error> {
        std::fs::write(p, self.0.borrow().join("\n") + "\n").map_err(Error::of)
    }
}

#[derive(Debug, Clone)]
pub struct Error {
    text: String,
    pub(crate) kind: Option<crate::gio::IOErrorEnum>,
}
impl Error {
    pub fn new(t: &str) -> Error {
        Error { text: t.into(), kind: None }
    }
    pub(crate) fn of(e: impl std::fmt::Display) -> Error {
        Error { text: e.to_string(), kind: None }
    }
    pub fn message(&self) -> &str {
        &self.text
    }
    pub fn matches(&self, k: crate::gio::IOErrorEnum) -> bool {
        self.kind == Some(k)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}
impl std::error::Error for Error {}

// ---------------------------------------------------------------- dates

/// How far the local time is from the time of the world at a moment, in seconds.
#[cfg(windows)]
fn local(at: i64) -> i64 {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let (y, m, d) = civil(at.div_euclid(86400));
    let s = at.rem_euclid(86400);
    let u = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDayOfWeek: 0, wDay: d as u16, wHour: (s / 3600) as u16, wMinute: (s / 60 % 60) as u16, wSecond: (s % 60) as u16, wMilliseconds: 0 };
    let mut l = u;
    // SAFETY: both times live through the call; a null zone is the one of the computer.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l) } == 0 {
        return 0;
    }
    days(l.wYear.into(), l.wMonth.into(), l.wDay.into()) * 86400 + i64::from(l.wHour) * 3600 + i64::from(l.wMinute) * 60 + i64::from(l.wSecond) - at
}

#[cfg(not(windows))]
fn local(_: i64) -> i64 {
    0
}

fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

/// Writes a date or a time as this computer shows it: `long` for "27 December 2026".
type Write = fn(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, what: char) -> String;
static WRITE: OnceLock<Write> = OnceLock::new();

pub fn set_date_writer(f: Write) {
    let _ = WRITE.set(f);
}

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/// A moment in local time.
#[derive(Clone, Copy, Debug)]
pub struct DateTime(i64, i64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeSpan(i64);
impl TimeSpan {
    pub fn as_seconds(&self) -> i64 {
        self.0
    }
}

impl DateTime {
    pub fn now_local() -> Result<DateTime, Error> {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        DateTime::from_unix_local(t)
    }
    pub fn from_unix_local(t: i64) -> Result<DateTime, Error> {
        let more = local(t);
        Ok(DateTime(t + more, more))
    }
    pub fn add_days(&self, n: i32) -> Result<DateTime, Error> {
        Ok(DateTime(self.0 + i64::from(n) * 86400, self.1))
    }
    /// How far the clock here is from UTC.
    pub fn utc_offset(&self) -> TimeSpan {
        TimeSpan(self.1)
    }
    fn date(&self) -> (i64, i64, i64) {
        civil(self.0.div_euclid(86400))
    }
    pub fn year(&self) -> i32 {
        self.date().0 as i32
    }
    pub fn day_of_year(&self) -> i32 {
        (self.0.div_euclid(86400) - days(self.date().0, 1, 1) + 1) as i32
    }
    pub fn hour(&self) -> i32 {
        (self.0.rem_euclid(86400) / 3600) as i32
    }
    pub fn minute(&self) -> i32 {
        (self.0.rem_euclid(3600) / 60) as i32
    }
    pub fn format(&self, f: &str) -> Result<GString, Error> {
        let (y, m, d) = self.date();
        let (h, min, s) = (i64::from(self.hour()), i64::from(self.minute()), self.0.rem_euclid(60));
        let own = |c: char| WRITE.get().map(|w| w(y, m, d, h, min, s, c)).filter(|t| !t.is_empty());
        let mut out = String::new();
        let mut it = f.chars().peekable();
        while let Some(c) = it.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let bare = it.next_if_eq(&'-').is_some();
            let two = |v: i64| if bare { v.to_string() } else { format!("{v:02}") };
            match it.next() {
                Some('Y') => out += &format!("{y:04}"),
                Some('y') => out += &two(y % 100),
                Some('m') => out += &two(m),
                Some('d') => out += &two(d),
                Some('e') => out += &if bare { d.to_string() } else { format!("{d:2}") },
                Some('H') => out += &two(h),
                Some('I') => out += &two((h + 11) % 12 + 1),
                Some('M') => out += &two(min),
                Some('S') => out += &two(s),
                Some('p') => out += if h < 12 { "AM" } else { "PM" },
                Some('B') => out += &own('B').unwrap_or_else(|| MONTHS[(m - 1) as usize].into()),
                Some('b') => out += &own('b').unwrap_or_else(|| MONTHS[(m - 1) as usize][..3].into()),
                Some('A') => out += &own('A').unwrap_or_else(|| DAYS[(self.0.div_euclid(86400) + 3).rem_euclid(7) as usize].into()),
                Some('a') => out += &own('a').unwrap_or_else(|| DAYS[(self.0.div_euclid(86400) + 3).rem_euclid(7) as usize][..3].into()),
                Some('x') => out += &own('x').unwrap_or_else(|| format!("{m:02}/{d:02}/{y:04}")),
                Some('X') => out += &own('X').unwrap_or_else(|| format!("{h:02}:{min:02}:{s:02}")),
                Some('F') => out += &format!("{y:04}-{m:02}-{d:02}"),
                Some('T') => out += &format!("{h:02}:{min:02}:{s:02}"),
                Some(c) => out.push(c),
                None => {}
            }
        }
        Ok(out.into())
    }
}

// ---------------------------------------------------------------- the system

fn var(n: &str) -> Option<PathBuf> {
    std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute())
}

pub fn home_dir() -> PathBuf {
    var("USERPROFILE").or_else(|| var("HOME")).unwrap_or_default()
}

/// The folder for what can be made again. The app gives its own.
pub fn user_cache_dir() -> PathBuf {
    CACHE.get().cloned().unwrap_or_else(std::env::temp_dir)
}
static CACHE: OnceLock<PathBuf> = OnceLock::new();
pub fn set_cache_dir(p: PathBuf) {
    let _ = CACHE.set(p);
}

pub fn user_name() -> OsString {
    std::env::var_os("USERNAME").or_else(|| std::env::var_os("USER")).unwrap_or_default()
}

static REAL: OnceLock<String> = OnceLock::new();
pub fn set_real_name(n: String) {
    let _ = REAL.set(n);
}
pub fn real_name() -> OsString {
    REAL.get().cloned().unwrap_or_default().into()
}

pub fn set_application_name(_: &str) {}

pub fn format_size(n: u64) -> GString {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let (mut v, mut i) = (n as f64, 0);
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 { format!("{n} bytes") } else { format!("{v:.1} {}", units[i]) }.into()
}

pub fn markup_escape_text(t: &str) -> GString {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\'', "&#39;").replace('"', "&quot;").into()
}

pub fn language_names() -> Vec<GString> {
    LANGUAGES.get().cloned().unwrap_or_default().into_iter().map(GString::from).collect()
}
static LANGUAGES: OnceLock<Vec<String>> = OnceLock::new();
pub fn set_language_names(l: Vec<String>) {
    let _ = LANGUAGES.set(l);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Type(pub(crate) &'static str);
impl Type {
    pub const STRING: Type = Type("text");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        let d = DateTime(days(2026, 12, 27) * 86400 + 13 * 3600 + 5 * 60 + 9, 0);
        assert_eq!(d.format("%Y-%m-%d %-d %B %H:%M:%S %a %I%p").unwrap(), "2026-12-27 27 December 13:05:09 Sun 01PM");
        assert_eq!((d.year(), d.day_of_year()), (2026, 361));
        assert_eq!(civil(days(2000, 2, 29)), (2000, 2, 29));
        assert_eq!(civil(0), (1970, 1, 1));
    }

    #[test]
    fn a_settings_file_keeps_what_it_has() {
        let p = std::env::temp_dir().join(format!("voffice-keys-{}", std::process::id()));
        std::fs::write(&p, "# mine\n[Voffice]\nlook=dark\n[Other]\nx=1\n").unwrap();
        let k = KeyFile::new();
        k.load_from_file(&p, 0).unwrap();
        k.set_string("Voffice", "author", " A\\B\nC");
        k.set_string("Voffice", "look", "light");
        k.save_to_file(&p).unwrap();
        let k = KeyFile::new();
        k.load_from_file(&p, 0).unwrap();
        assert_eq!(k.string("Voffice", "author").unwrap(), " A\\B\nC");
        assert_eq!(k.string("Other", "x").unwrap(), "1");
        k.remove_key("Voffice", "look").unwrap();
        assert!(k.string("Voffice", "look").is_err());
        assert!(k.0.borrow()[0].starts_with("# mine"));
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn timers_tasks_and_stops() {
        let n = Rc::new(Cell::new(0));
        let (a, b, c) = (n.clone(), n.clone(), n.clone());
        timeout_add_local_once(Duration::ZERO, move || a.set(a.get() + 1));
        let id = timeout_add_local_once(Duration::from_millis(1), move || b.set(100));
        id.remove();
        spawn_future_local(async move {
            timeout_future(Duration::from_millis(5)).await;
            let v = spawn_future_local(async { 10 }).await.unwrap();
            c.set(c.get() + v);
        });
        let end = Instant::now() + Duration::from_millis(500);
        while n.get() < 11 && Instant::now() < end {
            run_ready();
        }
        assert_eq!(n.get(), 11);
    }
}
