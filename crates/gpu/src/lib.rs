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
