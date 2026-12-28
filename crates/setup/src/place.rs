//! What an installation is: files, a line in the Start menu, and keys in the part of the registry of this person.

use crate::kinds::KINDS;
use crate::pack;
use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Seek, SeekFrom};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE};
use windows::Win32::UI::Shell::{IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

/// The names of all files of the installation, one in a line. Only these go away again.
const LIST: &str = "installed.txt";
const REMOVE: &str = "Uninstall.exe";
const CLASSES: &str = "Software\\Classes";
const UNINSTALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Voffice";
const APP_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\Voffice.exe";
const OWN: &str = "Software\\Voffice";
const REGISTERED: &str = "Software\\RegisteredApplications";

fn var(n: &str) -> Result<PathBuf, String> {
    std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(|| format!("Windows gives no folder for {n}."))
}

/// `%LOCALAPPDATA%\Programs\Voffice`: where Windows wants programs of one person.
pub fn folder() -> Result<PathBuf, String> {
    Ok(var("LOCALAPPDATA")?.join("Programs").join("Voffice"))
}

/// The settings, the recent files and the unsaved work.
pub fn data() -> Result<PathBuf, String> {
    Ok(var("LOCALAPPDATA")?.join("Voffice"))
}

fn start_menu() -> Result<PathBuf, String> {
    Ok(var("APPDATA")?.join("Microsoft\\Windows\\Start Menu\\Programs\\Voffice.lnk"))
}

fn desktop() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    // SAFETY: the text that comes back is copied and then freed.
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let t = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0.cast()));
        Some(PathBuf::from(t?).join("Voffice.lnk"))
    }
}

/// True while Voffice runs from this folder: Windows does not let anybody write to its files then.
pub fn runs(folder: &Path) -> bool {
    ["Voffice.exe", "voffice_native.dll"].iter().any(|n| {
        let r = std::fs::OpenOptions::new().write(true).share_mode(0).open(folder.join(n));
        r.is_err_and(|e| matches!(e.raw_os_error(), Some(5 | 32)))
    })
}

fn list(folder: &Path) -> BTreeSet<String> {
    let t = std::fs::read_to_string(folder.join(LIST)).unwrap_or_default();
    t.lines().filter(|n| pack::inside(n).is_ok()).map(str::to_string).collect()
}

pub fn install(desktop_icon: bool, far: impl FnMut(f64)) -> Result<PathBuf, String> {
    let say = |what: &str, e: std::io::Error| format!("{what}: {e}");
    let me = std::env::current_exe().map_err(|e| say("The setup file", e))?;
    let mut f = File::open(&me).map_err(|e| say("The setup file", e))?;
    let (at, len) = pack::find(&mut f).map_err(|e| say("The setup file", e))?.ok_or("There are no files in this setup program.")?;
    let to = folder()?;
    std::fs::create_dir_all(&to).map_err(|e| say(&to.display().to_string(), e))?;
    if runs(&to) {
        return Err("Voffice is open. Close it, and start the setup again.".into());
    }
    let old = list(&to);
    let mut now = BTreeSet::from([LIST.to_string(), REMOVE.to_string()]);
    let mut size = 0;
    f.seek(SeekFrom::Start(at)).map_err(|e| say("The setup file", e))?;
    // The list grows first: a setup that stops in the middle can be removed all the same.
    let write_list = |l: &BTreeSet<String>| std::fs::write(to.join(LIST), l.iter().map(|n| format!("{n}\n")).collect::<String>());
    write_list(&old.iter().chain(&now).cloned().collect()).map_err(|e| say(LIST, e))?;
    pack::unpack(
        &mut f,
        len,
        |n, b| {
            let p = to.join(n);
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d)?;
            }
            std::fs::write(&p, b)?;
            size += b.len();
            now.insert(n.to_string_lossy().replace('\\', "/"));
            Ok(())
        },
        far,
    )
    .map_err(|e| say("The files", e))?;
    // The same program without the files behind it removes Voffice later.
    let all = std::fs::read(&me).map_err(|e| say("The setup file", e))?;
    std::fs::write(to.join(REMOVE), &all[..at as usize]).map_err(|e| say(REMOVE, e))?;
    write_list(&now).map_err(|e| say(LIST, e))?;
    delete(&to, old.difference(&now));
    let exe = to.join("Voffice.exe");
    keys(&to, &exe, size)?;
    let link = |p: &Path| shortcut(p, &exe).map_err(|e| format!("{}: {}", p.display(), e.message()));
    link(&start_menu()?)?;
    if let Some(p) = desktop().filter(|p| desktop_icon || p.exists()) {
        link(&p)?;
    }
    tell();
    Ok(exe)
}

/// Deletes files of the installation, and the folders that are empty after it.
fn delete<'a>(folder: &Path, names: impl Iterator<Item = &'a String>) {
    let mut folders = BTreeSet::new();
    for n in names {
        let Ok(n) = pack::inside(n) else { continue };
        let _ = std::fs::remove_file(folder.join(&n));
        folders.extend(n.ancestors().skip(1).filter(|a| !a.as_os_str().is_empty()).map(Path::to_path_buf));
    }
    // The deepest first. A folder with a file in it stays.
    for d in folders.iter().rev() {
        let _ = std::fs::remove_dir(folder.join(d));
    }
}

/// Takes the program away. Files that somebody else put into its folder stay.
pub fn remove(folder: &Path, with_data: bool) -> Result<(), String> {
    let names = list(folder);
    if names.is_empty() {
        return Err(format!("Voffice is not in {}.", folder.display()));
    }
    if runs(folder) {
        return Err("Voffice is open. Close it, and try again.".into());
    }
    // The program that started this one is still on its way out.
    for _ in 0..50 {
        if std::fs::remove_file(folder.join(REMOVE)).is_ok() || !folder.join(REMOVE).exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    delete(folder, names.iter());
    let _ = std::fs::remove_dir(folder);
    for p in [start_menu().ok(), desktop()].into_iter().flatten() {
        let _ = std::fs::remove_file(p);
    }
    for k in KINDS {
        gone(&format!("{CLASSES}\\{}", k.id));
        for e in k.ends {
            unset(&format!("{CLASSES}\\.{e}\\OpenWithProgids"), k.id);
        }
    }
    gone(&format!("{CLASSES}\\Applications\\Voffice.exe"));
    unset(REGISTERED, "Voffice");
    for k in [OWN, APP_PATH, UNINSTALL] {
        gone(k);
    }
    tell();
    if with_data {
        let d = data()?;
        if d.exists() {
            std::fs::remove_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- the registry

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key is open, and nobody uses it after this.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn key(path: &str) -> Result<Key, String> {
    let mut k = HKEY::default();
    // SAFETY: the texts live through the call, and `k` gets the key.
    let r = unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None) };
    if r == ERROR_SUCCESS { Ok(Key(k)) } else { Err(format!("The registry did not take {path}: {}", r.to_hresult().message())) }
}

fn put(k: &Key, name: &str, kind: REG_VALUE_TYPE, b: &[u8]) -> Result<(), String> {
    // SAFETY: the bytes live through the call.
    let r = unsafe { RegSetValueExW(k.0, &HSTRING::from(name), None, kind, Some(b)) };
    if r == ERROR_SUCCESS { Ok(()) } else { Err(format!("The registry did not take {name}: {}", r.to_hresult().message())) }
}

/// Texts of one key. The name "" is the value of the key itself.
fn set(path: &str, values: &[(&str, &str)]) -> Result<(), String> {
    let k = key(path)?;
    for (n, v) in values {
        let b: Vec<u8> = v.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        put(&k, n, REG_SZ, &b)?;
    }
    Ok(())
}

fn gone(path: &str) {
    // SAFETY: the text lives through the call. A key that is not there is fine.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(path)) };
}

fn unset(path: &str, name: &str) {
    // SAFETY: as above.
    let r = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(path), &HSTRING::from(name)) };
    debug_assert!(r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND);
}

fn keys(folder: &Path, exe: &Path, size: usize) -> Result<(), String> {
    let exe = exe.display().to_string();
    let open = format!("\"{exe}\" \"%1\"");
    let icon = format!("{exe},0");
    let apps = format!("{CLASSES}\\Applications\\Voffice.exe");
    set(&apps, &[("FriendlyAppName", "Voffice")])?;
    set(&format!("{apps}\\shell\\open\\command"), &[("", &open)])?;
    set(&format!("{apps}\\DefaultIcon"), &[("", &icon)])?;
    let can = format!("{OWN}\\Capabilities");
    set(&can, &[("ApplicationName", "Voffice"), ("ApplicationDescription", "Documents, sheets, slides and PDF files, offline"), ("ApplicationIcon", &icon)])?;
    for k in &KINDS {
        let c = format!("{CLASSES}\\{}", k.id);
        set(&c, &[("", k.words), ("FriendlyTypeName", k.words)])?;
        set(&format!("{c}\\DefaultIcon"), &[("", &folder.join("icons").join(k.icon).display().to_string())])?;
        set(&format!("{c}\\shell\\open"), &[("FriendlyAppName", "Voffice")])?;
        set(&format!("{c}\\shell\\open\\command"), &[("", &open)])?;
        for e in k.ends {
            // Voffice comes into the Open with menu. The program that opens the file with two clicks stays as the person chose it.
            set(&format!("{CLASSES}\\.{e}\\OpenWithProgids"), &[(k.id, "")])?;
            set(&format!("{can}\\FileAssociations"), &[(&format!(".{e}"), k.id)])?;
            set(&format!("{apps}\\SupportedTypes"), &[(&format!(".{e}"), "")])?;
        }
    }
    set(REGISTERED, &[("Voffice", &can)])?;
    set(APP_PATH, &[("", &exe)])?;
    let out = folder.join(REMOVE).display().to_string();
    set(
        UNINSTALL,
        &[
            ("DisplayName", "Voffice"),
            ("DisplayVersion", env!("CARGO_PKG_VERSION")),
            ("Publisher", "Virek Studio"),
            ("DisplayIcon", &icon),
            ("InstallLocation", &folder.display().to_string()),
            ("UninstallString", &format!("\"{out}\"")),
            ("QuietUninstallString", &format!("\"{out}\" /S")),
        ],
    )?;
    let k = key(UNINSTALL)?;
    for (n, v) in [("EstimatedSize", (size / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)] {
        put(&k, n, REG_DWORD, &v.to_le_bytes())?;
    }
    Ok(())
}

// ---------------------------------------------------------------- the shell

fn shortcut(at: &Path, exe: &Path) -> windows::core::Result<()> {
    // SAFETY: the texts live through the calls.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_ALL)?;
        l.SetPath(&HSTRING::from(exe))?;
        if let Some(d) = exe.parent() {
            l.SetWorkingDirectory(&HSTRING::from(d))?;
        }
        l.SetDescription(w!("Documents, sheets, slides and PDF files"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
    }
}

/// Explorer reads the kinds of files again.
fn tell() {
    // SAFETY: a call with no pointers.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}
