//! Services of Windows: the dialogs for files, the recycle bin, the folder of a file, and the list of recent files.

use gtk::wire::{json, Json};
use std::path::Path;
use windows::core::{w, Interface, Result, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HWND, RPC_E_CHANGED_MODE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;

/// COM for as long as this lives. The thread of the windows has it already.
struct Com(bool);
impl Com {
    fn new() -> Com {
        // SAFETY: each start that went well has its end in `drop`.
        let r = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Com(r != RPC_E_CHANGED_MODE && r.is_ok())
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: see `new`.
            unsafe { CoUninitialize() };
        }
    }
}

pub fn call(what: &str, v: &Json) -> Json {
    let _com = Com::new();
    let path = v["path"].as_str().unwrap_or("");
    match what {
        "files" => files(v).unwrap_or(Json::Null),
        "trash" => match trash(path) {
            Ok(()) => json!(true),
            Err(e) => json!(e.message()),
        },
        "show-in-folder" => json!(show(path).is_ok()),
        "recent" => {
            // SAFETY: the text lives through the call.
            unsafe { SHAddToRecentDocs(SHARD_PATHW.0 as u32, Some(HSTRING::from(path).as_ptr().cast())) };
            Json::Null
        }
        "recent-clear" => {
            let _ = forget();
            Json::Null
        }
        _ => Json::Null,
    }
}

fn text(p: PWSTR) -> String {
    // SAFETY: Windows gave the text, and it is ours to free.
    unsafe {
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.as_ptr().cast()));
        t
    }
}

/// `how`: open, open-many, save or folder. Gives the paths, or nothing when the person went back.
fn files(v: &Json) -> Result<Json> {
    let how = v["how"].as_str().unwrap_or("open");
    let owner = HWND(v["hwnd"].as_i64().unwrap_or(0) as *mut _);
    // The texts and the lists must live until the dialog is gone.
    let filters: Vec<(HSTRING, HSTRING, String)> = v["filters"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| {
            let ends: Vec<&str> = f["suffixes"].as_array().into_iter().flatten().filter_map(|s| s.as_str()).collect();
            let what = if ends.is_empty() { "*.*".to_string() } else { ends.iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";") };
            (HSTRING::from(f["name"].as_str().unwrap_or("")), HSTRING::from(what), ends.first().map(|e| e.to_string()).unwrap_or_default())
        })
        .collect();
    let specs: Vec<COMDLG_FILTERSPEC> = filters.iter().map(|f| COMDLG_FILTERSPEC { pszName: PCWSTR(f.0.as_ptr()), pszSpec: PCWSTR(f.1.as_ptr()) }).collect();
    // SAFETY: COM calls with live objects and texts.
    unsafe {
        let d: IFileDialog = if how == "save" { CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)? } else { CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)? };
        let mut o = d.GetOptions()? | FOS_FORCEFILESYSTEM;
        match how {
            "folder" => o |= FOS_PICKFOLDERS,
            "open-many" => o |= FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST,
            // Voffice asks by itself before it writes over a file that it did not open.
            "save" => o |= FOS_OVERWRITEPROMPT,
            _ => o |= FOS_FILEMUSTEXIST,
        }
        d.SetOptions(o)?;
        if let Some(t) = v["title"].as_str() {
            d.SetTitle(&HSTRING::from(t))?;
        }
        let at = v["filter"].as_u64().unwrap_or(0) as usize;
        if !specs.is_empty() && how != "folder" {
            d.SetFileTypes(&specs)?;
            d.SetFileTypeIndex(at as u32 + 1)?;
            if let Some(f) = filters.get(at).filter(|f| how == "save" && !f.2.is_empty()) {
                d.SetDefaultExtension(&HSTRING::from(f.2.as_str()))?;
            }
        }
        if let Some(n) = v["name"].as_str() {
            d.SetFileName(&HSTRING::from(n))?;
        }
        if let Some(f) = v["folder"].as_str() {
            if let Ok(i) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(f), None) {
                let _ = d.SetFolder(&i);
            }
        }
        if d.Show(Some(owner)).is_err() {
            return Ok(Json::Null);
        }
        let one = |i: IShellItem| i.GetDisplayName(SIGDN_FILESYSPATH).map(text);
        if how == "open-many" {
            let l = d.cast::<IFileOpenDialog>()?.GetResults()?;
            return Ok((0..l.GetCount()?).filter_map(|i| l.GetItemAt(i).and_then(one).ok()).collect::<Vec<_>>().into());
        }
        let p = one(d.GetResult()?)?;
        Ok(json!([p]))
    }
}

/// Moves a file to the recycle bin.
fn trash(p: &str) -> Result<()> {
    // SAFETY: COM calls with live objects and texts.
    unsafe {
        let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        o.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOFX_RECYCLEONDELETE)?;
        let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p), None)?;
        o.DeleteItem(&i, None)?;
        o.PerformOperations()?;
        if o.GetAnyOperationsAborted()?.as_bool() {
            return Err(windows::Win32::Foundation::E_ABORT.into());
        }
    }
    Ok(())
}

/// Opens the folder with the file marked in it.
fn show(p: &str) -> Result<()> {
    // SAFETY: the list of Windows is freed once.
    unsafe {
        let l = ILCreateFromPathW(&HSTRING::from(Path::new(p)));
        if l.is_null() {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        let r = SHOpenFolderAndSelectItems(l, None, 0);
        ILFree(Some(l));
        r
    }
}

/// Clears what Voffice put on its jump list. The recent files of other programs stay.
fn forget() -> Result<()> {
    // SAFETY: COM calls with live objects.
    unsafe {
        let d: IApplicationDestinations = CoCreateInstance(&ApplicationDestinations, None, CLSCTX_ALL)?;
        d.SetAppID(w!("in.visheshraghuvanshi.Voffice"))?;
        d.RemoveAllDestinations()
    }
}
