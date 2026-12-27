//! Reading and writing on the disk. A save writes a new file next to the old one, makes sure that it is on the disk,
//! and then puts it in the place of the old one in one step. Until that step the old file is untouched.

use crate::words;
use documents_core::file::{short_hash, Problem, MAX_BYTES};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// What a file was like at one moment. When it is different later, another program changed the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
    hash: [u8; 32],
}

fn stamp_of(meta: &fs::Metadata, bytes: &[u8]) -> Stamp {
    Stamp { size: meta.len(), modified: meta.modified().ok(), hash: Sha256::digest(bytes).into() }
}

pub fn io_problem(e: &io::Error, path: &Path, doing: &str) -> Problem {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let why = match e.kind() {
        io::ErrorKind::NotFound => "It is not there any more. It was moved, renamed or deleted.",
        io::ErrorKind::PermissionDenied => "You do not have permission.",
        io::ErrorKind::StorageFull => "The disk is full.",
        io::ErrorKind::ReadOnlyFilesystem => "The disk is read-only.",
        // Word and Excel hold a file that they show, and Windows then refuses everybody else.
        _ if matches!(e.raw_os_error(), Some(32 | 33)) => "Another program has it open. Close it there, then try again.",
        _ => &e.to_string(),
    };
    // The words of the operating system have no full stop.
    let why = words(why).trim_end_matches('.').to_string() + ".";
    Problem::Message(words("Voffice cannot {doing} “{name}”. {why}").replace("{doing}", &words(doing)).replace("{why}", &why).replace("{name}", &name))
}

/// The bytes of a file and its state.
pub fn read(path: &Path) -> Result<(Vec<u8>, Stamp), Problem> {
    let err = |e: io::Error| io_problem(&e, path, "open");
    let mut f = File::open(path).map_err(err)?;
    let meta = f.metadata().map_err(err)?;
    if !meta.is_file() {
        return Err(Problem::new("This is not a file."));
    }
    if meta.len() > MAX_BYTES {
        return Err(Problem::new("This file is too large to open."));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    Read::by_ref(&mut f).take(MAX_BYTES + 1).read_to_end(&mut bytes).map_err(err)?;
    let stamp = stamp_of(&meta, &bytes);
    Ok((bytes, stamp))
}

/// True when another program changed the file after `stamp`. A file with only a new date and the same content did not change.
pub fn changed_since(path: &Path, stamp: &Stamp) -> bool {
    let Ok(meta) = fs::metadata(path) else { return false };
    if meta.len() == stamp.size && stamp.modified.is_some() && meta.modified().ok() == stamp.modified {
        return false;
    }
    match read(path) {
        Ok((_, now)) => now.hash != stamp.hash,
        Err(_) => true,
    }
}

/// Writes `bytes` to `path` so that the file is always either the whole old one or the whole new one.
/// A symbolic link stays a link: its target is written. The permissions, the owner and the marks of the old file stay.
pub fn write(path: &Path, bytes: &[u8]) -> Result<Stamp, Problem> {
    let real = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    write_real(&real, bytes).map_err(|e| io_problem(&e, path, "save"))
}

fn write_real(path: &Path, bytes: &[u8]) -> io::Result<Stamp> {
    let old = fs::metadata(path).ok();
    if old.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (tmp, mut f) = match new_neighbour(&dir, &name) {
        Ok(t) => t,
        // A folder where the user can change this file but cannot make a new one (some shared folders): the file is
        // written in place, after a copy goes to the user's own state folder.
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied && old.is_some() => return write_in_place(path, bytes),
        Err(e) => return Err(e),
    };
    // The steps that some network folders cannot do: there the old file is written in place.
    let cannot = std::cell::Cell::new(false);
    let refused = |e: io::Error| {
        let full = matches!(e.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded);
        cannot.set(!full);
        e
    };
    let done = (|| {
        f.write_all(bytes)?;
        synced(&f)?;
        let len = f.metadata()?.len();
        drop(f);
        if len != bytes.len() as u64 {
            return Err(io::ErrorKind::StorageFull.into());
        }
        put_in_place(&tmp, path, old.is_some()).map_err(refused)?;
        Ok(stamp_of(&fs::metadata(path)?, bytes))
    })();
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
        if cannot.get() && old.is_some() {
            return write_in_place(path, bytes);
        }
    }
    done
}

/// Puts the new file in the place of the old one, in one step.
#[cfg(windows)]
fn put_in_place(from: &Path, to: &Path, replace: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, ReplaceFileW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, REPLACEFILE_IGNORE_ACL_ERRORS, REPLACEFILE_IGNORE_MERGE_ERRORS};
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let (a, b) = (wide(from), wide(to));
    // A virus scanner or a sync program can hold a file for a moment.
    let mut last = io::Error::last_os_error();
    for wait in [0u64, 40, 120, 300, 600] {
        std::thread::sleep(std::time::Duration::from_millis(wait));
        // SAFETY: both names end with a zero and live through the calls.
        let ok = unsafe {
            // This one keeps the permissions, the marks and the date of birth of the old file.
            replace && ReplaceFileW(b.as_ptr(), a.as_ptr(), std::ptr::null(), REPLACEFILE_IGNORE_MERGE_ERRORS | REPLACEFILE_IGNORE_ACL_ERRORS, std::ptr::null(), std::ptr::null()) != 0
        };
        if ok {
            return Ok(());
        }
        // SAFETY: as above.
        if from.exists() && unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH) } != 0 {
            return Ok(());
        }
        last = io::Error::last_os_error();
        if !matches!(last.raw_os_error(), Some(5 | 32 | 33 | 1175 | 1176 | 1177)) {
            break;
        }
    }
    Err(last)
}

#[cfg(not(windows))]
fn put_in_place(from: &Path, to: &Path, _: bool) -> io::Result<()> {
    if let Ok(m) = fs::metadata(to) {
        fs::set_permissions(from, m.permissions())?;
    }
    fs::rename(from, to)
}

/// Puts the bytes on the disk. Some network folders have no such step, and the bytes are there already.
fn synced(f: &File) -> io::Result<()> {
    match f.sync_all() {
        Err(e) if matches!(e.kind(), io::ErrorKind::Unsupported | io::ErrorKind::InvalidInput) => Ok(()),
        r => r,
    }
}

fn new_neighbour(dir: &Path, name: &str) -> io::Result<(PathBuf, File)> {
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    // File names have a limit of 255 bytes.
    let short: String = name.chars().take(40).collect();
    for k in 0..100u32 {
        let tag = short_hash(format!("{seed}{k}{}", std::process::id()).as_bytes());
        let p = dir.join(format!(".{short}.{tag}.voffice-tmp"));
        match OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(f) => return Ok((p, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

fn write_in_place(path: &Path, bytes: &[u8]) -> io::Result<Stamp> {
    let old = fs::read(path)?;
    let dir = state_dir().join("backups");
    fs::create_dir_all(&dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let backup = dir.join(format!("{}-{name}", short_hash(path.to_string_lossy().as_bytes())));
    let mut b = File::create(&backup)?;
    b.write_all(&old)?;
    b.sync_all()?;
    let put = |data: &[u8]| -> io::Result<Stamp> {
        let mut f = OpenOptions::new().write(true).truncate(true).open(path)?;
        f.write_all(data)?;
        synced(&f)?;
        Ok(stamp_of(&f.metadata()?, data))
    };
    match put(bytes) {
        Ok(s) => {
            let _ = fs::remove_file(&backup);
            Ok(s)
        }
        Err(e) => {
            // Put the old content back. When that works too, the copy is not needed any more.
            if put(&old).is_ok() {
                let _ = fs::remove_file(&backup);
            }
            Err(e)
        }
    }
}

/// The folder of Voffice for what belongs to this person on this computer: `%LOCALAPPDATA%\Voffice`. `VOFFICE_HOME` names
/// another one, for the tests and for a Voffice that lives on a stick.
pub fn home_dir() -> PathBuf {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(p) = var("VOFFICE_HOME") {
        return p;
    }
    // A folder "data" beside the program makes it portable.
    if let Some(p) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("data"))).filter(|p| p.join("portable").is_file()) {
        return p;
    }
    let base = var("LOCALAPPDATA").or_else(|| Some(var("USERPROFILE")?.join("AppData").join("Local"))).or_else(|| Some(var("HOME")?.join(".local").join("share")));
    base.unwrap_or_else(std::env::temp_dir).join("Voffice")
}

/// Recent files and unsaved work.
pub fn state_dir() -> PathBuf {
    home_dir().join("state")
}
