//! Desktop integration: the system recent-files list and lock files of
//! other office programs.
//!
//! Voffice keeps its own recent list for the start window. It also tells
//! Windows about each file it opens or saves, so the jump list on the
//! taskbar can offer the same files.
//!
//! Lock files: LibreOffice writes `.~lock.NAME#` beside an open file and
//! Microsoft Office writes `~$NAME`. Voffice does not take those locks
//! itself (its save path already asks before writing over a file another
//! program changed), but it warns when one is present, so two programs do
//! not edit the same file in silence.

use std::path::Path;

/// Tell the system that this file was used. Best effort: a failure here
/// must never stop a file from opening or saving.
pub fn note_recent(path: &Path) {
    gtk::wire::call("recent", gtk::wire::json!({ "path": path.to_string_lossy() }));
}

/// Take the files out of the jump list. Windows clears only what Voffice added.
pub fn forget_recents<'a>(paths: impl IntoIterator<Item = &'a Path>) {
    if paths.into_iter().next().is_some() {
        gtk::wire::call("recent-clear", gtk::wire::json!({}));
    }
}

/// Who has the file open in another program, from the file that the program put beside it.
pub fn foreign_lock(path: &Path) -> Option<String> {
    use documents_core::file::lock;
    let (dir, name) = (path.parent()?, path.file_name()?.to_string_lossy());
    lock::names(&name).into_iter().find_map(|(n, program)| Some(lock::owner(program, &std::fs::read(dir.join(n)).ok()?)))
}
