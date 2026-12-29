//! `voffice-cli`: Voffice in a console, with no window.
//!
//! It answers `--convert-to`, `--help` and `--version`. With file names it starts the window program that is beside it,
//! because a window program on Windows cannot write to the console it was started from.

use std::process::ExitCode;
use voffice_files::cli::{self, Action};
use voffice_files::Content;

fn main() -> ExitCode {
    voffice_draw::meta::init();
    voffice_app::set_clock();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    match cli::parse(&args) {
        Ok(Action::Help) => {
            print!("{}", cli::HELP);
            ExitCode::SUCCESS
        }
        Ok(Action::Version) => {
            println!("voffice {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Action::Convert(c)) => ExitCode::from(cli::convert_all(&c, &pdf_bytes) as u8),
        Ok(Action::Gui) => {
            let exe = std::env::current_exe().unwrap_or_default().with_file_name("Voffice.exe");
            match std::process::Command::new(&exe).args(&args).spawn() {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{}: {e}", exe.display());
                    ExitCode::FAILURE
                }
            }
        }
        Err(e) => {
            eprint!("{e}");
            ExitCode::from(cli::EXIT_USAGE as u8)
        }
    }
}

/// PDF bytes for `--convert-to pdf`: the same pages the printer and the
/// Export as PDF command use. No window and no display are needed; Cairo
/// draws into memory.
fn pdf_bytes(content: &mut Content, title: &str, file: &std::path::Path) -> Result<Vec<u8>, String> {
    use voffice_draw::export::{DeckPages, DocPages, Pages, SheetPages};
    voffice_app::brand::document_fonts();
    voffice_draw::fonts::add_embedded(content.fonts(), &voffice_files::disk::home_dir().join("cache/embedded"));
    let mut pages: Box<dyn Pages> = match content {
        Content::Word(d) => Box::new(DocPages::new(d)),
        Content::Sheet(w) => {
            let sheets: Vec<usize> = (0..w.book.sheets.len()).collect();
            Box::new(SheetPages::new(w.book.clone(), &sheets))
        }
        Content::Slides(d) => Box::new(DeckPages::new(d.deck(), false)),
        Content::Pdf(_) | Content::Picture(_) => return Err("this file cannot become a PDF here".into()),
    };
    let text = |t: Option<&std::ffi::OsStr>| t.map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
    pages.named(&text(file.file_name()), &text(file.parent().map(|p| p.as_os_str())));
    voffice_draw::export::pdf(pages.as_mut(), title)
}
