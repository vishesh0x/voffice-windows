//! Voffice-Setup: puts Voffice into the folder of the person who runs it. It needs no administrator.
//!
//! - `Voffice-Setup.exe`: asks, and installs. With `/S` it asks nothing; with `/D` too it puts an icon on the desktop.
//! - `Uninstall.exe`, the same program without the files behind it: asks, and removes. `/S` asks nothing.
//! - `voffice-setup --pack EMPTY FOLDER OUT`: makes a setup program from the empty one and a folder.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
mod kinds;
#[cfg_attr(not(windows), allow(dead_code))]
mod pack;
#[cfg(windows)]
mod place;
#[cfg(windows)]
mod screens;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--pack") {
        let [_, empty, folder, out] = &args[..] else {
            eprintln!("voffice-setup --pack EMPTY FOLDER OUT");
            return ExitCode::from(2);
        };
        return match pack::pack(empty.as_ref(), folder.as_ref(), out.as_ref()) {
            Ok(n) => {
                println!("{n} bytes of files");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(windows)]
    return screens::run(&args);
    #[cfg(not(windows))]
    {
        eprintln!("This program installs Voffice on Windows.");
        ExitCode::FAILURE
    }
}
