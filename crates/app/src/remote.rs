//! Files on another computer. Windows gives a folder for each of them, so Voffice opens and saves them in place. What does not
//! work without a copy on other systems has an empty answer here, so that the windows are the same everywhere.

use crate::{library, ui, window};
use gtk::{gio, glib};
use std::path::{Path, PathBuf};

/// The folder of a file as a person knows it, when it is not the folder on the disk.
pub fn shown_folder(_: &Path) -> Option<String> {
    None
}

/// Opens a file from a dialog, the command line or another program.
pub fn open(app: &adw::Application, f: &gio::File) {
    if let Some(p) = f.path() {
        return window::open_path(app, &p);
    }
    let (app, what) = (app.clone(), f.uri().to_string());
    glib::spawn_future_local(async move {
        ui::tell(&library::parent(&app), "This address is not a file", &what).await;
    });
}

/// Opens a file of the list of recent files that needs more than its path.
pub fn open_again(_: &adw::Application, _: &Path) -> bool {
    false
}

/// The copy for a new file that has no path.
pub fn new_copy(_: &gio::File) -> Option<PathBuf> {
    None
}

/// What became of a file that went back.
pub enum Sent {
    Done,
    /// Someone changed the file there since we read it.
    Changed,
    Failed(String),
}

/// Sends a copy to its place. Here each save goes to its place at once.
pub async fn send(_: &Path, _over: bool, _: &gtk::Window) -> Sent {
    Sent::Done
}
