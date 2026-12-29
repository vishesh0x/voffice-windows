//! The start of the program: folders, languages, the log, and the first files.

use gtk::{gio, glib, wire::Json};
use std::cell::RefCell;
use std::path::Path;

thread_local!(static APP: RefCell<Option<adw::Application>> = const { RefCell::new(None) });

fn words(v: &Json) -> Vec<String> {
    v.as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

/// `languages`: the languages of Windows, the first one first. `name`: the name of the person. `dark`, `contrast`: the look
/// of Windows. `files`: paths to open.
pub fn start(v: &Json) {
    log();
    let home = voffice_files::disk::home_dir();
    glib::set_cache_dir(home.join("cache"));
    let l = words(&v["languages"]);
    if let Some(first) = l.first() {
        // The code that comes from Linux finds the language and the usual paper here.
        std::env::set_var("LANG", format!("{}.UTF-8", first.replace('-', "_")));
    }
    glib::set_language_names(l);
    if let Some(n) = v["name"].as_str().filter(|n| !n.is_empty()) {
        glib::set_real_name(n.into());
    }
    #[cfg(windows)]
    {
        glib::set_date_writer(date);
        let _ = voffice_app::spelling::SYSTEM.set(crate::spell::SYSTEM);
        voffice_app::print::PRINTER.set(Some(crate::printer::run));
    }
    voffice_draw::meta::init();
    adw::StyleManager::default().system(v["dark"] == true, v["contrast"] == true);
    voffice_app::set_clock();
    let app = voffice_app::app(Default::default());
    app.register();
    APP.with(|a| a.replace(Some(app)));
    open(&v["files"]);
}

pub fn open(files: &Json) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    let l: Vec<gio::File> = words(files).iter().map(|p| gio::File::for_path(Path::new(p))).collect();
    if l.is_empty() { app.activate() } else { app.open(&l) }
}

/// A panic writes its text and its place to a file, because a program with windows has no console.
fn log() {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        old(i);
        let p = voffice_files::disk::state_dir().join("faults.txt");
        let _ = std::fs::create_dir_all(p.parent().unwrap_or(&p));
        let full = std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000);
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).write(true).append(!full).truncate(full).open(&p) {
            use std::io::Write;
            let _ = writeln!(f, "{} {i}", env!("CARGO_PKG_VERSION"));
        }
    }));
}

/// Dates and times as Windows writes them for this person.
#[cfg(windows)]
fn date(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, what: char) -> String {
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, TIME_NOSECONDS};
    let t = SYSTEMTIME { wYear: year as u16, wMonth: month as u16, wDay: day as u16, wHour: hour as u16, wMinute: minute as u16, wSecond: second as u16, ..Default::default() };
    let mut b = [0u16; 128];
    let form = match what {
        'B' => w!("MMMM"),
        'b' => w!("MMM"),
        'A' => w!("dddd"),
        'a' => w!("ddd"),
        _ => PCWSTR::null(),
    };
    // SAFETY: the buffer and the time live through the calls.
    let n = unsafe {
        match what {
            'X' => GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&t), PCWSTR::null(), Some(&mut b)),
            'x' => GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&t), form, Some(&mut b), PCWSTR::null()),
            _ => GetDateFormatEx(PCWSTR::null(), Default::default(), Some(&t), form, Some(&mut b), PCWSTR::null()),
        }
    };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
