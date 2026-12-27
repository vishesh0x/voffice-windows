//! Shows texts of the layout crate in a scene. The names are those of the Rust binding of PangoCairo.

use pango::Context;

/// The fonts of the system.
#[derive(Debug, Default)]
pub struct FontMap;

impl FontMap {
    #[allow(clippy::new_without_default)]
    pub fn new() -> FontMap {
        FontMap
    }
    pub fn create_context(&self) -> Context {
        Context::default()
    }
}

pub mod functions {
    use cairo::Context;
    use pango::{Layout, LayoutLine, Part};

    /// Lengths are always points here, so this changes nothing.
    pub fn context_set_resolution(_: &pango::Context, _: f64) {}
    pub fn context_set_font_options(_: &pango::Context, _: Option<&cairo::FontOptions>) {}

    /// Shows a layout with its top left corner at the current point.
    pub fn show_layout(cr: &Context, l: &Layout) {
        let (x, y) = cr.current_point().unwrap_or_default();
        for (line, dx, dy) in l.placed() {
            show(cr, &line, x + dx, y + dy);
        }
        // As in Pango, the current point stays.
        cr.new_path();
        cr.move_to(x, y);
    }

    /// Shows a line with the left end of its baseline at the current point.
    pub fn show_layout_line(cr: &Context, l: &LayoutLine) {
        let (x, y) = cr.current_point().unwrap_or_default();
        show(cr, l, x, y);
        cr.new_path();
        cr.move_to(x, y);
    }

    fn show(cr: &Context, l: &LayoutLine, x: f64, y: f64) {
        for p in l.parts() {
            let (Part::Area { color, .. } | Part::Letters { color, .. } | Part::Wave { color, .. }) = p;
            let old = color.map(|c| {
                let old = cr.source();
                cr.set_source_rgba(c[0], c[1], c[2], c[3]);
                old
            });
            match p {
                Part::Area { x: dx, y: dy, w, h, .. } => {
                    cr.new_path();
                    cr.rectangle(x + dx, y + dy, *w, *h);
                    let _ = cr.fill();
                }
                Part::Letters { run, x: dx, y: dy, .. } => cr.show_run(run.clone(), x + dx, y + dy),
                Part::Wave { x: dx, y: dy, w, h, .. } => {
                    let (x, y) = (x + dx, y + dy);
                    let step = h * 1.2;
                    let n = ((w / step).ceil() as usize).clamp(1, 4000);
                    let _ = cr.save();
                    cr.new_path();
                    cr.rectangle(x, y - h, *w, h * 3.0);
                    cr.clip();
                    cr.set_line_width(h / 3.0);
                    cr.move_to(x, y + h);
                    for i in 1..=n {
                        cr.line_to(x + step * i as f64, if i % 2 == 1 { y } else { y + h });
                    }
                    let _ = cr.stroke();
                    let _ = cr.restore();
                }
            }
            if let Some(old) = old {
                let _ = cr.set_source(&old);
            }
        }
    }
}
