//! The fonts: which file shows which letter, and the sizes of its lines.

use crate::spent::Spent;
use crate::{FontDescription, Style};
use cairo::Font;
use fontique::{Attributes, Blob, Collection, CollectionOptions, FallbackKey, FontStyle, FontWeight, FontWidth, GenericFamily, QueryFamily, QueryFont, QueryStatus, Script, SourceCache};
use harfrust::font::Font as Outline;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Sizes of a font for a size of one point. Up is positive for all but `descent`, which is the depth under the line.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Sizes {
    pub ascent: f64,
    pub descent: f64,
    pub gap: f64,
    pub under_at: f64,
    pub under_thick: f64,
    pub strike_at: f64,
    pub strike_thick: f64,
}

/// One font of a family, ready to shape letters.
pub struct Face {
    pub font: Rc<Font>,
    pub(crate) shaper: Outline,
    pub(crate) sizes: Sizes,
    pub(crate) upem: f64,
    known: RefCell<HashMap<char, bool>>,
    pub(crate) small_caps: OnceLock<bool>,
    pub(crate) plans: RefCell<Vec<((bool, [u8; 4], Vec<harfrust::Feature>), Rc<harfrust::ShapePlan>)>>,
    emoji: bool,
}

impl Face {
    /// The name of the family that the font file gives.
    pub(crate) fn family(&self) -> String {
        use skrifa::MetadataProvider;
        let name = |f: skrifa::FontRef<'_>| f.localized_strings(skrifa::string::StringId::FAMILY_NAME).english_or_first().map(|n| n.to_string());
        skrifa::FontRef::from_index((*self.font.data).as_ref(), self.font.index).ok().and_then(name).unwrap_or_default()
    }
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Face {}", self.font.id)
    }
}

impl Face {
    pub fn has(&self, c: char) -> bool {
        *self.known.borrow_mut().entry(c).or_insert_with(|| self.shaper.charmap().map_unicode(c).is_some_and(|g| g.to_u32() != 0))
    }
}

/// The heights of a font at a size, in units.
#[derive(Debug, Clone, Copy)]
pub struct FontMetrics {
    pub(crate) ascent: i32,
    pub(crate) descent: i32,
    pub(crate) height: i32,
}

impl FontMetrics {
    pub fn ascent(&self) -> i32 {
        self.ascent
    }
    pub fn descent(&self) -> i32 {
        self.descent
    }
    /// From one line to the next.
    pub fn height(&self) -> i32 {
        self.height
    }
}

/// The fonts that all threads share. The number goes up when a font is added.
static ALL: Mutex<Option<Collection>> = Mutex::new(None);
static AGE: AtomicU64 = AtomicU64::new(1);

fn with_all<T>(f: impl FnOnce(&mut Collection) -> T) -> T {
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    f(all.get_or_insert_with(|| {
        // Tests set this, so that they see the same fonts on every computer.
        let system_fonts = std::env::var_os("VOFFICE_ONLY_OWN_FONTS").is_none();
        Collection::new(CollectionOptions { shared: true, system_fonts })
    }))
}

/// Adds the fonts of a file for this run of the program. Gives false when there are none in it.
pub fn add_font_data(data: Vec<u8>) -> bool {
    let n = with_all(|c| c.register_fonts(Blob::new(Arc::new(data)), None).len());
    AGE.fetch_add(1, Ordering::Relaxed);
    n > 0
}

pub fn add_font_file(p: &Path) -> bool {
    std::fs::read(p).is_ok_and(add_font_data)
}

/// The names of all families, in order.
pub fn families() -> Vec<String> {
    let mut v: Vec<String> = with_all(|c| c.family_names().map(str::to_string).collect());
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
    // Names with an @ are for text that runs down.
    v.retain(|n| !n.starts_with(['@', '.']));
    v
}

pub fn has_family(name: &str) -> bool {
    with_all(|c| c.family_id(name).is_some())
}

/// The first font for a description that can show a letter.
pub fn font_with(d: &FontDescription, c: char) -> Option<Rc<Face>> {
    set_of(d).face_for(c, None)
}

type FaceKey = (u64, u32, u32, bool, bool);

#[derive(Default)]
struct Mine {
    age: u64,
    all: Option<Collection>,
    source: Option<SourceCache>,
    sets: HashMap<(Rc<str>, crate::Weight, Style), Rc<FontSet>>,
    faces: HashMap<FaceKey, Rc<Face>>,
}

thread_local! {
    static MINE: RefCell<Mine> = RefCell::default();
}

impl Mine {
    fn fresh(&mut self) {
        let age = AGE.load(Ordering::Relaxed);
        if self.age != age {
            self.age = age;
            self.all = Some(with_all(|c| c.clone()));
            self.sets.clear();
        }
    }

    fn face(&mut self, q: &QueryFont) -> Option<Rc<Face>> {
        let _t = Spent::on(3);
        let (bold, lean) = (q.synthesis.embolden(), q.synthesis.skew().is_some());
        let axes: Vec<([u8; 4], f32)> = q.synthesis.variation_settings().map(|(t, v)| (t.to_bytes(), v)).collect();
        let heavy = axes.iter().find(|a| &a.0 == b"wght").map_or(0, |a| a.1 as u32);
        let key = (q.blob.id(), q.index, heavy, bold, lean);
        if let Some(f) = self.faces.get(&key) {
            return Some(f.clone());
        }
        static NEXT: AtomicU64 = AtomicU64::new(1);
        // The same file with the same settings has one number in all threads, so that pictures of letters can be kept.
        static NUMBERS: Mutex<Option<HashMap<FaceKey, u64>>> = Mutex::new(None);
        let id = *NUMBERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).entry(key).or_insert_with(|| NEXT.fetch_add(1, Ordering::Relaxed));
        let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(q.blob.clone());
        let shaper = Outline::new(data.clone(), q.index)?;
        let shaper = if axes.is_empty() { shaper } else { shaper.instance_builder().variations(axes.iter().map(|(t, v)| (harfrust::Tag::new(t), *v))).build() };
        let sizes = sizes(&data, q.index, &axes)?;
        let upem = f64::from(shaper.units_per_em().max(1));
        let emoji = shaper.charmap().map_unicode('\u{1F600}').is_some();
        let font = Rc::new(Font { id, data, index: q.index, axes, embolden: bold, lean });
        let f = Rc::new(Face { font, shaper, sizes, upem, known: RefCell::default(), small_caps: OnceLock::new(), plans: RefCell::default(), emoji });
        self.faces.insert(key, f.clone());
        Some(f)
    }

    /// The fonts of some families, one of each, that `ok` takes; it says true to stop.
    fn query<'a>(&mut self, names: impl IntoIterator<Item = QueryFamily<'a>>, at: Attributes, back: Option<Script>, mut ok: impl FnMut(&QueryFont) -> bool) {
        let _t = Spent::on(1);
        self.fresh();
        let (Some(all), source) = (self.all.as_mut(), self.source.get_or_insert_with(SourceCache::new_shared)) else { return };
        let mut q = all.query(source);
        q.set_families(names);
        q.set_attributes(at);
        if let Some(s) = back {
            q.set_fallbacks(FallbackKey::new(s, None));
        }
        q.matches_with(|f| if ok(f) { QueryStatus::Stop } else { QueryStatus::Continue });
    }
}

fn sizes(data: &Arc<dyn AsRef<[u8]> + Send + Sync>, index: u32, axes: &[([u8; 4], f32)]) -> Option<Sizes> {
    use skrifa::prelude::{LocationRef, Size};
    use skrifa::MetadataProvider;
    let f = skrifa::FontRef::from_index((**data).as_ref(), index).ok()?;
    let at = f.axes().location(axes.iter().map(|(t, v)| (skrifa::Tag::new(t), *v)));
    let m = f.metrics(Size::new(1.0), LocationRef::from(&at));
    let line = |d: Option<skrifa::metrics::Decoration>, at: f64| d.map_or((at, 0.05), |d| (f64::from(d.offset), f64::from(d.thickness)));
    let (under_at, under_thick) = line(m.underline, -0.1);
    let (strike_at, strike_thick) = line(m.strikeout, 0.3);
    let (mut ascent, mut descent) = (f64::from(m.ascent), -f64::from(m.descent));
    if ascent + descent < 0.05 {
        (ascent, descent) = (0.8, 0.2);
    }
    Some(Sizes { ascent, descent, gap: f64::from(m.leading).max(0.0), under_at, under_thick: under_thick.max(0.01), strike_at, strike_thick: strike_thick.max(0.01) })
}

/// The fonts of one description, in the order of its families.
pub(crate) struct FontSet {
    at: Attributes,
    own: Vec<Rc<Face>>,
    found: RefCell<HashMap<(char, Option<[u8; 4]>), Option<Rc<Face>>>>,
}

pub(crate) fn attributes(d: &FontDescription) -> Attributes {
    let style = if d.style == Style::Italic { FontStyle::Italic } else { FontStyle::Normal };
    Attributes::new(FontWidth::NORMAL, style, FontWeight::new(d.weight.number()))
}

fn family(n: &str) -> QueryFamily<'_> {
    match n {
        "sans-serif" | "sans" | "Sans" => GenericFamily::SansSerif.into(),
        "serif" | "Serif" => GenericFamily::Serif.into(),
        "monospace" | "Monospace" => GenericFamily::Monospace.into(),
        n => n.into(),
    }
}

/// The fonts for a description (its size does not matter).
pub(crate) fn set_of(d: &FontDescription) -> Rc<FontSet> {
    MINE.with(|m| {
        let mut m = m.borrow_mut();
        m.fresh();
        let key = (d.family.clone(), d.weight, d.style);
        if let Some(s) = m.sets.get(&key) {
            return s.clone();
        }
        let _t = Spent::on(0);
        let at = attributes(d);
        let mut found: Vec<QueryFont> = Vec::new();
        m.query(d.family.split(',').map(str::trim).filter(|n| !n.is_empty()).map(family), at, None, |f| {
            if found.last().is_none_or(|l| l.family.0 != f.family.0) {
                found.push(f.clone());
            }
            false
        });
        let mut own: Vec<Rc<Face>> = found.iter().filter_map(|f| m.face(f)).collect();
        if own.is_empty() {
            // Any font is better than none.
            let mut any = None;
            let names: Vec<String> = m.all.as_mut().map(|c| c.family_names().map(str::to_string).collect()).unwrap_or_default();
            m.query(names.iter().map(|n| n.as_str().into()), at, None, |f| {
                any = Some(f.clone());
                f.charmap().is_some_and(|c| c.map('a').is_some())
            });
            own.extend(any.and_then(|f| m.face(&f)));
        }
        let s = Rc::new(FontSet { at, own, found: RefCell::default() });
        m.sets.insert(key, s.clone());
        s
    })
}

/// The families that can have a letter which the fonts of its script do not have.
#[cfg(windows)]
fn others(c: char, _: Option<&mut Collection>) -> Vec<String> {
    let _t = Spent::on(2);
    crate::system::family_for(c).into_iter().collect()
}
#[cfg(not(windows))]
fn others(_: char, all: Option<&mut Collection>) -> Vec<String> {
    all.map(|c| c.family_names().map(str::to_string).collect()).unwrap_or_default()
}

impl FontSet {
    /// The font that gives the lines their height where there is no letter.
    pub fn first(&self) -> Option<Rc<Face>> {
        self.own.first().cloned()
    }

    /// The font that shows a letter: from the families of the description, then from the ones that the system uses for its
    /// script, then from any.
    pub fn face_for(&self, c: char, script: Option<[u8; 4]>) -> Option<Rc<Face>> {
        if let Some(f) = self.own.iter().find(|f| f.has(c)) {
            return Some(f.clone());
        }
        let key = (c, script);
        if let Some(f) = self.found.borrow().get(&key) {
            return f.clone();
        }
        let f = MINE.with(|m| {
            let mut m = m.borrow_mut();
            let mut hit = None;
            let mut look = |f: &QueryFont| {
                let has = f.charmap().is_some_and(|m| m.map(c).is_some_and(|g| g != 0));
                if has {
                    hit = Some(f.clone());
                }
                has
            };
            if is_emoji(c) {
                m.query([GenericFamily::Emoji.into(), "Segoe UI Emoji".into(), "Segoe UI Symbol".into(), "Noto Color Emoji".into()], self.at, None, &mut look);
            }
            if hit.is_none() {
                let mut look = |f: &QueryFont| {
                    let has = f.charmap().is_some_and(|m| m.map(c).is_some_and(|g| g != 0));
                    if has {
                        hit = Some(f.clone());
                    }
                    has
                };
                m.query([], self.at, script.map(Script::from_bytes), &mut look);
            }
            if hit.is_none() && !c.is_control() && !matches!(c, '\u{E000}'..='\u{F8FF}') {
                for name in others(c, m.all.as_mut()) {
                    m.query([name.as_str().into()], self.at, None, |f| {
                        let has = f.charmap().is_some_and(|m| m.map(c).is_some_and(|g| g != 0));
                        if has {
                            hit = Some(f.clone());
                        }
                        has
                    });
                    if hit.is_some() {
                        break;
                    }
                }
            }
            hit.and_then(|f| m.face(&f))
        });
        let f = f.or_else(|| self.first());
        self.found.borrow_mut().insert(key, f.clone());
        f
    }

    /// The font for a picture sign, even when a font of the text has a plain sign for it.
    pub fn emoji(&self, c: char) -> Option<Rc<Face>> {
        let d = FontDescription { family: "Segoe UI Emoji, Noto Color Emoji".into(), size: 0, weight: crate::Weight::Normal, style: Style::Normal };
        let s = set_of(&d);
        s.own.iter().find(|f| f.emoji && f.has(c)).cloned()
    }
}

pub(crate) fn is_emoji(c: char) -> bool {
    matches!(c, '\u{1F000}'..='\u{1FAFF}' | '\u{2600}'..='\u{27BF}' | '\u{2B00}'..='\u{2BFF}' | '\u{231A}'..='\u{231B}' | '\u{23E9}'..='\u{23FA}')
}
