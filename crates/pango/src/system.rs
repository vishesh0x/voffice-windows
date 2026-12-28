//! Asks Windows which font has a letter. To look into every font file would take many seconds.

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use windows::core::{implement, Interface, Result, HSTRING, PCWSTR};
use windows::Win32::Graphics::DirectWrite::*;

/// The letter, as DirectWrite wants to read it.
#[implement(IDWriteTextAnalysisSource)]
struct Text {
    units: Vec<u16>,
    language: HSTRING,
}

impl IDWriteTextAnalysisSource_Impl for Text_Impl {
    fn GetTextAtPosition(&self, at: u32, text: *mut *mut u16, len: *mut u32) -> Result<()> {
        let rest = self.units.get(at as usize..).filter(|r| !r.is_empty());
        // SAFETY: the pointers are to places of the caller; the text lives as long as this object.
        unsafe {
            *text = rest.map_or(std::ptr::null_mut(), |r| r.as_ptr().cast_mut());
            *len = rest.map_or(0, |r| r.len() as u32);
        }
        Ok(())
    }
    fn GetTextBeforePosition(&self, at: u32, text: *mut *mut u16, len: *mut u32) -> Result<()> {
        let before = self.units.get(..at as usize).filter(|r| !r.is_empty());
        // SAFETY: as above.
        unsafe {
            *text = before.map_or(std::ptr::null_mut(), |r| r.as_ptr().cast_mut());
            *len = before.map_or(0, |r| r.len() as u32);
        }
        Ok(())
    }
    fn GetParagraphReadingDirection(&self) -> DWRITE_READING_DIRECTION {
        DWRITE_READING_DIRECTION_LEFT_TO_RIGHT
    }
    fn GetLocaleName(&self, at: u32, len: *mut u32, name: *mut *mut u16) -> Result<()> {
        // SAFETY: as above.
        unsafe {
            *len = (self.units.len() as u32).saturating_sub(at);
            *name = self.language.as_ptr().cast_mut();
        }
        Ok(())
    }
    fn GetNumberSubstitution(&self, at: u32, len: *mut u32, how: windows::core::OutRef<'_, IDWriteNumberSubstitution>) -> Result<()> {
        // SAFETY: as above.
        unsafe { *len = (self.units.len() as u32).saturating_sub(at) };
        how.write(None)
    }
}

struct Ways {
    fallback: IDWriteFontFallback,
    all: IDWriteFontCollection,
}

fn ways() -> Result<Ways> {
    // SAFETY: plain COM calls with live objects.
    unsafe {
        let w: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut all = None;
        w.GetSystemFontCollection(&mut all, false)?;
        Ok(Ways { fallback: w.cast::<IDWriteFactory2>()?.GetSystemFontFallback()?, all: all.ok_or_else(windows::core::Error::empty)? })
    }
}

fn ask(w: &Ways, c: char) -> Result<Option<String>> {
    let mut b = [0; 2];
    let units = c.encode_utf16(&mut b).to_vec();
    let n = units.len() as u32;
    let text: IDWriteTextAnalysisSource = Text { units, language: HSTRING::from("en-us") }.into();
    // SAFETY: the pointers are to live places, and the name is read with the length that Windows gives.
    unsafe {
        let (mut len, mut font, mut scale) = (0, None, 0.0);
        w.fallback.MapCharacters(&text, 0, n, &w.all, PCWSTR::null(), DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, &mut len, &mut font, &mut scale)?;
        let Some(font) = font else { return Ok(None) };
        let names = font.GetFontFamily()?.GetFamilyNames()?;
        let mut name = vec![0; names.GetStringLength(0)? as usize + 1];
        names.GetString(0, &mut name)?;
        name.pop();
        Ok(Some(String::from_utf16_lossy(&name)))
    }
}

/// The family that Windows uses for a letter, when the fonts of the text do not have it.
pub fn family_for(c: char) -> Option<String> {
    thread_local! {
        static WAYS: OnceCell<Option<Ways>> = const { OnceCell::new() };
        static KNOWN: RefCell<HashMap<char, Option<String>>> = RefCell::default();
    }
    if let Some(k) = KNOWN.with(|k| k.borrow().get(&c).cloned()) {
        return k;
    }
    let f = WAYS.with(|w| ask(w.get_or_init(|| ways().ok()).as_ref()?, c).ok().flatten());
    KNOWN.with(|k| k.borrow_mut().insert(c, f.clone()));
    f
}
