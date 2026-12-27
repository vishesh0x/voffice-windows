//! Printing with the system's print dialog. The pages are drawn by the same code as on the screen.

use std::cell::Cell;
use voffice_draw::export::Pages;

/// Shows the print dialog over a window and sends the pages that the user picks to the printer.
pub type Printer = fn(&adw::ApplicationWindow, Box<dyn Pages>, &str) -> Result<(), String>;

thread_local! {
    /// The code of the system that prints. A test has none.
    pub static PRINTER: Cell<Option<Printer>> = const { Cell::new(None) };
}

pub fn run(win: &adw::ApplicationWindow, pages: Box<dyn Pages>, name: &str) {
    let r = PRINTER.get().map_or(Ok(()), |p| p(win, pages, name));
    if let Err(e) = r {
        let win = win.clone();
        gtk::glib::spawn_future_local(async move {
            crate::ui::tell(&win, "The document did not print", &e).await;
        });
    }
}
