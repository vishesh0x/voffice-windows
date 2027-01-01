//! Files that an earlier version protected with a password: they open from the disk, and a save on the disk keeps the password.

use std::path::{Path, PathBuf};
use voffice_files::{disk, open, prepare, Problem};

const PASSWORD: &str = "Voffice-pässword 1";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../core/rust/core/tests/fixtures/encrypted")
}

fn refused(p: &Path, password: Option<&str>) -> Option<Problem> {
    open(p, password).err()
}

#[test]
fn a_save_on_the_disk_keeps_the_password() {
    let d = tempfile::tempdir().unwrap();
    let mut n = 0;
    for f in std::fs::read_dir(fixtures()).unwrap().map(|f| f.unwrap().path()) {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        // A PDF with a password opens in its own view.
        if !name.starts_with("v252-") || name.ends_with(".pdf") {
            continue;
        }
        n += 1;
        let copy = d.path().join(&name);
        std::fs::copy(&f, &copy).unwrap();
        for _ in 0..2 {
            assert_eq!(refused(&copy, None), Some(Problem::PasswordNeeded), "{name}");
            assert_eq!(refused(&copy, Some("other")), Some(Problem::WrongPassword), "{name}");
            let (mut content, origin) = open(&copy, Some(PASSWORD)).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let made = prepare(&mut content, &origin.core, &name).unwrap();
            disk::write(&copy, &made.bytes).unwrap();
        }
        assert_ne!(std::fs::read(&copy).unwrap(), std::fs::read(&f).unwrap(), "{name}: nothing was saved");
    }
    assert_eq!(n, 9);
}
