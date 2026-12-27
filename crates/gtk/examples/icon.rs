//! Makes PNG pictures of an SVG file, for `app/Voffice.ico`: `cargo run --example icon -- FILE.svg FOLDER 16 32 256`.

use gtk::{gdk::Texture, glib::Bytes};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let svg = std::fs::read_to_string(&a[0]).expect("a file");
    for s in &a[2..] {
        let body = svg.replacen("<svg", &format!("<svg width=\"{s}\" height=\"{s}\""), 1);
        let t = Texture::from_bytes(&Bytes::from_owned(body.into_bytes())).expect("a picture");
        t.save_to_png(format!("{}/{s}.png", a[1])).expect("room on the disk");
        println!("{s}: {}x{}", t.width(), t.height());
    }
}
