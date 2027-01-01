//! The spell check of Windows, for the languages that the person has there.

use documents_core::spell::Checker;
use std::cell::RefCell;
use std::collections::HashMap;
use voffice_app::spelling::System;
use windows::core::{Result, HSTRING, PWSTR};
use windows::Win32::Globalization::{IEnumSpellingError, ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IEnumString, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

pub const SYSTEM: System = System {
    languages: || languages().unwrap_or_default(),
    checker: |code| of(code).map(|_| Box::new(Words(code.to_string())) as Box<dyn Checker>),
    help: "Add a language in Windows, in Settings, Time & language, Language & region. You can also put .aff and .dic files here:",
};

fn factory() -> Result<ISpellCheckerFactory> {
    // SAFETY: plain COM calls. A thread that has COM in another form keeps it, and the first call then only says so.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER)
    }
}

/// All texts of a list of Windows.
fn all(l: &IEnumString) -> Vec<String> {
    let mut out = Vec::new();
    loop {
        let mut one = [PWSTR::null()];
        let mut n = 0;
        // SAFETY: there is room for one text, and Windows says if it gave one. The text is ours to free.
        unsafe {
            if l.Next(&mut one, Some(&mut n)).is_err() || n == 0 || one[0].is_null() {
                return out;
            }
            out.push(one[0].to_string().unwrap_or_default());
            CoTaskMemFree(Some(one[0].as_ptr().cast()));
        }
    }
}

fn languages() -> Result<Vec<String>> {
    // SAFETY: a plain COM call.
    let l = unsafe { factory()?.SupportedLanguages()? };
    Ok(all(&l).into_iter().map(|c| c.replace('-', "_")).collect())
}

/// The check for a language, one for each thread.
fn of(code: &str) -> Option<ISpellChecker> {
    thread_local!(static MINE: RefCell<HashMap<String, Option<ISpellChecker>>> = RefCell::default());
    MINE.with(|m| {
        m.borrow_mut()
            .entry(code.to_string())
            .or_insert_with(|| {
                // SAFETY: a plain COM call.
                unsafe { factory().ok()?.CreateSpellChecker(&HSTRING::from(code.replace('_', "-"))).ok() }
            })
            .clone()
    })
}

struct Words(String);
impl Checker for Words {
    fn right(&self, word: &str) -> bool {
        let first = |e: &IEnumSpellingError| {
            let mut one = None;
            // SAFETY: Windows writes one object or nothing.
            unsafe { e.Next(&mut one).is_ok() && one.is_some() }
        };
        // SAFETY: a plain COM call.
        of(&self.0).and_then(|c| unsafe { c.Check(&HSTRING::from(word)) }.ok()).is_none_or(|e| !first(&e))
    }
    fn near(&self, word: &str) -> Vec<String> {
        // SAFETY: a plain COM call.
        of(&self.0).and_then(|c| unsafe { c.Suggest(&HSTRING::from(word)) }.ok()).map(|l| all(&l)).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_knows_the_words() {
        let l = (super::SYSTEM.languages)();
        println!("languages for spelling: {l:?}");
        if l.iter().any(|c| c == "en_US") {
            let c = (super::SYSTEM.checker)("en_US").unwrap();
            assert!(c.right("letter") && !c.right("leter"));
            // Each version of Windows puts the words in an order of its own, and leaves out some.
            assert!(c.near("recieve").iter().any(|w| w == "receive"), "{:?}", c.near("recieve"));
        }
        assert!((super::SYSTEM.checker)("xx_YY").is_none());
    }
}
