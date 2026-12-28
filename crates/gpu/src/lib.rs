//! Shows scenes of voffice-cairo with Direct2D. Everything here is for Windows; on other systems the crate has only the
//! description of a frame, so that the views can be tested there.

mod frame;
#[cfg(windows)]
mod device;
#[cfg(windows)]
mod fonts;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod print;
#[cfg(windows)]
mod show;

pub use frame::{Frame, Item, Sheet};
#[cfg(windows)]
pub use device::Gpu;
#[cfg(windows)]
pub use panel::Panel;
#[cfg(windows)]
pub use print::print;

/// Times that are longer than they should be, in the file for developers that `VOFFICE_TRACE=1` starts.
pub struct Slow(std::time::Instant);
impl Slow {
    pub fn new() -> Slow {
        Slow(std::time::Instant::now())
    }
    /// Says what took this long, and starts again.
    pub fn say(&mut self, what: impl Fn() -> String) {
        let ms = self.0.elapsed().as_millis();
        if ms > 60 && std::env::var_os("VOFFICE_TRACE").is_some() {
            if let Some(h) = std::env::var_os("VOFFICE_HOME") {
                use std::io::Write;
                let at = std::path::Path::new(&h).join("state").join("trace.txt");
                if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(at) {
                    let _ = writeln!(f, "slow: {ms} ms for {}", what());
                }
            }
        }
        self.0 = std::time::Instant::now();
    }
}
impl Default for Slow {
    fn default() -> Self {
        Slow::new()
    }
}

/// The pixels of a frame without a graphics card: for tests, and for small pictures.
pub fn picture(f: &Frame, scale: f64) -> Option<cairo::ImageSurface> {
    let (w, h) = ((f.w * scale).ceil().max(1.0), (f.h * scale).ceil().max(1.0));
    let s = cairo::ImageSurface::create(cairo::Format::ARgb32, w as i32, h as i32).ok()?;
    let cr = cairo::Context::new(&s).ok()?;
    let c = |k: u32| f64::from(f.back >> k & 255) / 255.0;
    cr.set_source_rgba(c(16), c(8), c(0), c(24));
    let _ = cr.paint();
    cr.scale(scale, scale);
    for i in &f.items {
        match i {
            Item::Scene(s) => cr.show_scene(s),
            Item::Sheet(p) => {
                let _ = cr.save();
                cr.rectangle(p.x, p.y, p.w, p.h);
                cr.clip();
                cr.translate(p.x, p.y);
                cr.scale(p.zoom, p.zoom);
                cr.show_scene(&p.scene);
                let _ = cr.restore();
            }
        }
    }
    s.flush();
    Some(s)
}
