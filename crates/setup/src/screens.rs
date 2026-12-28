//! The questions of the setup, as dialogs of Windows.

use crate::{pack, place};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{Result, BOOL, HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SendMessageW, IDCANCEL};

const YES: i32 = 100;

struct Ask<'a> {
    title: &'a str,
    words: &'a str,
    yes: Option<&'a str>,
    no: &'a str,
    tick: Option<&'a str>,
    bad: bool,
}

/// Shows a dialog. Gives whether the person said yes, and whether the box has its tick.
fn ask(a: &Ask) -> Result<(bool, bool)> {
    let t = |s: &str| HSTRING::from(s);
    let (name, title, words, yes, no, tick) = (t("Voffice"), t(a.title), t(a.words), t(a.yes.unwrap_or("")), t(a.no), t(a.tick.unwrap_or("")));
    let mut buttons = vec![TASKDIALOG_BUTTON { nButtonID: YES, pszButtonText: PCWSTR(yes.as_ptr()) }, TASKDIALOG_BUTTON { nButtonID: IDCANCEL.0, pszButtonText: PCWSTR(no.as_ptr()) }];
    if a.yes.is_none() {
        buttons.remove(0);
    }
    let c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: own(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: PCWSTR(name.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: if a.bad { TD_WARNING_ICON } else { PCWSTR(1 as _) } },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(words.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: if a.yes.is_some() { YES } else { IDCANCEL.0 },
        pszVerificationText: if a.tick.is_some() { PCWSTR(tick.as_ptr()) } else { PCWSTR::null() },
        ..Default::default()
    };
    let (mut pressed, mut ticked) = (0, BOOL(0));
    // SAFETY: all texts and buttons live through the call.
    unsafe { TaskDialogIndirect(&c, Some(&mut pressed), None, Some(&mut ticked))? };
    Ok((pressed == YES, ticked.as_bool()))
}

fn own() -> windows::Win32::Foundation::HINSTANCE {
    // SAFETY: the program itself is always there.
    unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default().into() }
}

/// What a dialog that shows progress and the work beside it share.
struct Work {
    /// From 0 to 1000; more when the work is over.
    far: AtomicI32,
}

unsafe extern "system" fn turn(w: HWND, what: TASKDIALOG_NOTIFICATIONS, p: WPARAM, _: LPARAM, data: isize) -> HRESULT {
    // SAFETY: `data` is the `Work` that `busy` holds until the dialog is gone.
    let work = unsafe { &*(data as *const Work) };
    let far = work.far.load(Ordering::Relaxed);
    let send = |m: TASKDIALOG_MESSAGES, a: usize, b: isize| {
        // SAFETY: a message to the dialog that called.
        unsafe { SendMessageW(w, m.0 as u32, Some(WPARAM(a)), Some(LPARAM(b))) };
    };
    match what {
        TDN_CREATED => {
            send(TDM_SET_PROGRESS_BAR_RANGE, 0, 1000 << 16);
            send(TDM_ENABLE_BUTTON, YES as usize, 0);
        }
        TDN_TIMER if far > 1000 => {
            send(TDM_ENABLE_BUTTON, YES as usize, 1);
            // SAFETY: as above.
            let _ = unsafe { PostMessageW(Some(w), TDM_CLICK_BUTTON.0 as u32, WPARAM(YES as usize), LPARAM(0)) };
        }
        TDN_TIMER => send(TDM_SET_PROGRESS_BAR_POS, far as usize, 0),
        // Half of the files is no program, so nobody stops this in the middle.
        TDN_BUTTON_CLICKED if far <= 1000 && p.0 != 0 => return S_FALSE,
        _ => {}
    }
    S_OK
}

/// Shows a bar while `f` works in a thread of its own.
fn busy<T: Send + 'static>(title: &str, f: impl FnOnce(&dyn Fn(f64)) -> T + Send + 'static) -> Option<T> {
    let work = Arc::new(Work { far: AtomicI32::new(0) });
    let out = Arc::new(Mutex::new(None));
    let (w2, o2) = (work.clone(), out.clone());
    let t = std::thread::spawn(move || {
        let r = f(&|x| w2.far.store((x * 1000.0) as i32, Ordering::Relaxed));
        *o2.lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
        w2.far.store(1001, Ordering::Relaxed);
    });
    let (name, title, ok) = (HSTRING::from("Voffice"), HSTRING::from(title), HSTRING::from("OK"));
    let button = TASKDIALOG_BUTTON { nButtonID: YES, pszButtonText: PCWSTR(ok.as_ptr()) };
    let c = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: own(),
        dwFlags: TDF_SHOW_PROGRESS_BAR | TDF_CALLBACK_TIMER,
        pszWindowTitle: PCWSTR(name.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: PCWSTR(1 as _) },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        cButtons: 1,
        pButtons: &button,
        pfCallback: Some(turn),
        lpCallbackData: Arc::as_ptr(&work) as isize,
        ..Default::default()
    };
    // SAFETY: the texts, the button and `work` live through the call.
    let _ = unsafe { TaskDialogIndirect(&c, None, None, None) };
    let _ = t.join();
    let r = out.lock().unwrap_or_else(|e| e.into_inner()).take();
    r
}

pub fn run(args: &[OsString]) -> ExitCode {
    // SAFETY: the main thread, once.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let has = |n: &str| args.iter().any(|a| a.eq_ignore_ascii_case(n));
    let quiet = has("/S") || has("--silent");
    let at = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let r = if let Some(folder) = at("--remove") {
        take_away(&folder, has("--data"), quiet)
    } else if std::env::current_exe().and_then(std::fs::File::open).ok().and_then(|mut f| pack::find(&mut f).ok().flatten()).is_some() {
        install(quiet, has("/D"))
    } else {
        ask_remove(quiet)
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if !quiet {
                let _ = ask(&Ask { title: "That did not work", words: &e, yes: None, no: "Close", tick: None, bad: true });
            }
            ExitCode::FAILURE
        }
    }
}

fn install(quiet: bool, desktop: bool) -> std::result::Result<(), String> {
    if quiet {
        return place::install(desktop, |_| ()).map(|_| ());
    }
    let to = place::folder()?;
    let again = to.join("Voffice.exe").exists();
    let words = format!("Documents, sheets, slides and PDF files, offline.\n\nIt goes into {}, for you only. It needs no administrator.", to.display());
    let title = format!("{} Voffice {}", if again { "Update to" } else { "Install" }, env!("CARGO_PKG_VERSION"));
    let (yes, desktop) = ask(&Ask { title: &title, words: &words, yes: Some(if again { "Update" } else { "Install" }), no: "Cancel", tick: Some("Put an icon on the desktop"), bad: false }).map_err(|e| e.message())?;
    if !yes {
        return Ok(());
    }
    while place::runs(&to) {
        let a = Ask { title: "Voffice is open", words: "Save your work and close Voffice. Then go on.", yes: Some("Go on"), no: "Cancel", tick: None, bad: true };
        if !ask(&a).map_err(|e| e.message())?.0 {
            return Ok(());
        }
    }
    let exe = busy("Voffice goes on this computer", move |far| place::install(desktop, far)).ok_or("The setup stopped.")??;
    let done = Ask { title: "Voffice is ready", words: "You find it in the Start menu, and in the Open with menu of your files.", yes: Some("Open Voffice"), no: "Close", tick: None, bad: false };
    if ask(&done).map_err(|e| e.message())?.0 {
        Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Runs in the folder of Voffice, which it cannot delete, so a copy in the folder for temporary files does the work.
fn ask_remove(quiet: bool) -> std::result::Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let folder = me.parent().ok_or("no folder")?.to_path_buf();
    let mut data = false;
    if !quiet {
        let a = Ask { title: "Remove Voffice?", words: "Your documents stay where they are.", yes: Some("Remove"), no: "Cancel", tick: Some("Also delete my settings, the recent files and work that was never saved"), bad: false };
        let (yes, tick) = ask(&a).map_err(|e| e.message())?;
        if !yes {
            return Ok(());
        }
        data = tick;
        while place::runs(&folder) {
            let a = Ask { title: "Voffice is open", words: "Save your work and close Voffice. Then go on.", yes: Some("Go on"), no: "Cancel", tick: None, bad: true };
            if !ask(&a).map_err(|e| e.message())?.0 {
                return Ok(());
            }
        }
    }
    let copy = std::env::temp_dir().join(format!("Voffice-remove-{}.exe", std::process::id()));
    std::fs::copy(&me, &copy).map_err(|e| format!("{}: {e}", copy.display()))?;
    let mut c = Command::new(&copy);
    c.current_dir(std::env::temp_dir()).arg("--remove").arg(&folder);
    if data {
        c.arg("--data");
    }
    if quiet {
        c.arg("/S");
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

fn take_away(folder: &Path, data: bool, quiet: bool) -> std::result::Result<(), String> {
    place::remove(folder, data)?;
    if !quiet {
        let a = Ask { title: "Voffice is gone", words: if data { "Your settings are gone too." } else { "Your settings stay, for the next time." }, yes: None, no: "Close", tick: None, bad: false };
        let _ = ask(&a);
    }
    Ok(())
}
