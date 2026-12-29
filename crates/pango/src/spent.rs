//! Where the time of a layout goes, for developers.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static ALL: [(AtomicU64, AtomicU64); 6] = [const { (AtomicU64::new(0), AtomicU64::new(0)) }; 6];
const NAMES: [&str; 6] = ["fonts of a description", "search of families", "a font of Windows for a letter", "opening a font", "shaping", "places to break"];

/// Adds the time until it goes away to one of the sums.
pub(crate) struct Spent(usize, Instant);
impl Spent {
    pub fn on(what: usize) -> Spent {
        Spent(what, Instant::now())
    }
}
impl Drop for Spent {
    fn drop(&mut self) {
        if let Some((ms, n)) = ALL.get(self.0) {
            ms.fetch_add(self.1.elapsed().as_micros() as u64, Ordering::Relaxed);
            n.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The sums since the last call.
pub fn spent() -> String {
    let l = ALL.iter().zip(NAMES).map(|((t, n), name)| format!("{name}: {} ms, {} times", t.swap(0, Ordering::Relaxed) / 1000, n.swap(0, Ordering::Relaxed)));
    l.collect::<Vec<_>>().join("; ")
}
