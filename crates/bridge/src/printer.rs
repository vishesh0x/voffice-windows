//! The print dialog of Windows. Direct2D sends the pages to the printer as lines and letters.

use crate::screen::with_gpu;
use gtk::wire::{self, json};
use voffice_draw::export::Pages;
use windows::Win32::Foundation::{GlobalFree, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::{DEVMODEW, DM_PAPERLENGTH, DM_PAPERWIDTH};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Controls::Dialogs::*;

/// A free block of memory of the system.
struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: nobody else has the block.
            let _ = unsafe { GlobalFree(Some(self.0)) };
        }
    }
}

pub fn run(win: &adw::ApplicationWindow, mut pages: Box<dyn Pages>, name: &str) -> Result<(), String> {
    use adw::prelude::*;
    let count = pages.count();
    if count == 0 {
        return Ok(());
    }
    let owner = wire::query("hwnd", json!({ "id": win.object().id() })).and_then(|v| v.as_i64()).unwrap_or(0);
    let mut ranges = [PRINTPAGERANGE { nFromPage: 1, nToPage: count as u32 }; 16];
    let mut d = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: HWND(owner as *mut _),
        Flags: PD_NOCURRENTPAGE | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE,
        nMaxPageRanges: ranges.len() as u32,
        lpPageRanges: ranges.as_mut_ptr(),
        nMinPage: 1,
        nMaxPage: count as u32,
        nCopies: 1,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    // SAFETY: the structure and the list live through the call.
    unsafe { PrintDlgExW(&mut d) }.map_err(|e| e.to_string())?;
    let (mode, names) = (Block(d.hDevMode), Block(d.hDevNames));
    if d.dwResultAction != PD_RESULT_PRINT {
        return Ok(());
    }
    let printer = device(&names).ok_or("Windows gave no printer.")?;
    let paper = size(&mode);
    let picked: Vec<usize> = if d.Flags.contains(PD_PAGENUMS) {
        ranges[..(d.nPageRanges as usize).min(ranges.len())].iter().flat_map(|r| r.nFromPage.min(r.nToPage)..=r.nFromPage.max(r.nToPage)).filter(|p| (1..=count as u32).contains(p)).map(|p| p as usize - 1).collect()
    } else {
        (0..count).collect()
    };
    let mut out = Vec::new();
    for p in picked {
        let (w, h) = pages.size(p);
        let cr = cairo::Context::recording();
        pages.draw(&cr, p);
        out.push((w, h, cr.take()));
    }
    // A driver that cannot make copies leaves them to us.
    let copies = d.nCopies.clamp(1, 999) as usize;
    let n = out.len();
    let all: Vec<_> = out.into_iter().cycle().take(n * copies).collect();
    with_gpu(|g| voffice_gpu::print(g, &printer, name, &all, paper, None))
}

/// The name of the printer.
fn device(b: &Block) -> Option<String> {
    if b.0.is_invalid() {
        return None;
    }
    // SAFETY: the dialog filled the block, and its texts end with a zero.
    unsafe {
        let p = GlobalLock(b.0).cast::<u16>();
        if p.is_null() {
            return None;
        }
        let at = p.add((*p.cast::<DEVNAMES>()).wDeviceOffset as usize);
        let n = (0..1024).find(|i| *at.add(*i) == 0)?;
        let t = String::from_utf16_lossy(std::slice::from_raw_parts(at, n));
        let _ = GlobalUnlock(b.0);
        Some(t)
    }
}

/// The paper in points, when the printer says it.
fn size(b: &Block) -> Option<(f64, f64)> {
    if b.0.is_invalid() {
        return None;
    }
    // SAFETY: the dialog filled the block.
    unsafe {
        let p = GlobalLock(b.0).cast::<DEVMODEW>();
        if p.is_null() {
            return None;
        }
        let m = &*p;
        let f = m.Anonymous1.Anonymous1;
        let r = (m.dmFields.contains(DM_PAPERWIDTH) && m.dmFields.contains(DM_PAPERLENGTH) && f.dmPaperWidth > 0 && f.dmPaperLength > 0).then(|| {
            // Tenths of a millimetre.
            let k = 72.0 / 254.0;
            (f64::from(f.dmPaperWidth) * k, f64::from(f.dmPaperLength) * k)
        });
        let _ = GlobalUnlock(b.0);
        r
    }
}
