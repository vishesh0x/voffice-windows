//! Saves on the disk, and the list of recent files.

use std::path::Path;
use voffice_files::{disk, recent::Recent};

#[cfg(windows)]
#[test]
fn a_save_replaces_the_whole_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.txt");
    std::fs::write(&p, "old").unwrap();
    let (_, before) = disk::read(&p).unwrap();
    let stamp = disk::write(&p, b"new text").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"new text");
    assert!(disk::changed_since(&p, &before));
    assert!(!disk::changed_since(&p, &stamp));
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    // A program that has the file open, as Word does, refuses the save, and the old text stays.
    use std::os::windows::fs::OpenOptionsExt;
    let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
    assert!(disk::write(&p, b"third").is_err());
    assert_eq!(std::fs::read(&p).unwrap(), b"new text");
    drop(held);
    disk::write(&p, b"third").unwrap();
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn a_save_replaces_the_whole_file_and_keeps_its_permissions_and_links() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.txt");
    std::fs::write(&p, "old").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = d.path().join("link.txt");
    std::os::unix::fs::symlink(&p, &link).unwrap();
    let (_, before) = disk::read(&p).unwrap();
    let stamp = disk::write(&link, b"new text").unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"new text");
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o640);
    assert!(disk::changed_since(&p, &before));
    assert!(!disk::changed_since(&p, &stamp));
    // Nothing is left next to the file.
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 2);
    // A file that another program changed is seen, and one with only a new date is not.
    std::fs::write(&p, "new text").unwrap();
    assert!(!disk::changed_since(&p, &stamp));
    std::fs::write(&p, "other").unwrap();
    assert!(disk::changed_since(&p, &stamp));
}

#[test]
fn a_failed_save_leaves_the_old_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("folder");
    std::fs::create_dir(&p).unwrap();
    std::fs::write(p.join("x"), "1").unwrap();
    // The target is a folder: the rename fails, and no temporary file stays.
    assert!(disk::write(&p, b"data").is_err());
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
    assert!(disk::write(&d.path().join("no/such/a.txt"), b"x").is_err());
}

#[test]
fn recent_files_keep_their_star_and_order() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("s/recent");
    // Only whole paths come back, and those of Windows start with a drive.
    let root = if cfg!(windows) { "C:/a" } else { "/a" };
    let (one, two) = (format!("{root}/one.docx"), format!("{root}/new\nline.xlsx"));
    let mut r = Recent::load_from(f.clone());
    r.add(Path::new(&one), 10);
    r.add(Path::new(&two), 20);
    r.star(Path::new(&one), true);
    r.add(Path::new(&one), 30);
    let again = Recent::load_from(f);
    assert_eq!(again.entries.len(), 2);
    assert_eq!(again.entries[0].path, Path::new(&one));
    assert!(again.entries[0].starred);
    assert_eq!(again.entries[1].path, Path::new(&two));
}
