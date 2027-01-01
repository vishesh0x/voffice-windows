//! Typing, as the screens of Windows send it: events of controls go in, and the text of the view comes out.

use gtk::wire::{self, json, Json};
use std::collections::BTreeMap;

/// A front that remembers the controls and draws nothing.
#[derive(Default)]
struct Front {
    nodes: BTreeMap<u64, (String, Json)>,
    focus: u64,
}

/// One program has one home folder, so only one test runs at a time.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

impl Front {
    fn open(name: &str) -> Front {
        let file = if name.starts_with('/') { name.to_string() } else { format!("{}/../../core/rust/core/tests/fixtures/complex/{name}", env!("CARGO_MANIFEST_DIR")) };
        std::env::set_var("VOFFICE_HOME", std::env::temp_dir().join(format!("voffice-typing-{}-{}", std::process::id(), name.replace('/', "_"))));
        wire::set_query(|q| if q.contains("\"here\"") { Some("true".into()) } else { None });
        voffice_native::start::start(&json!({ "languages": ["en-US"], "files": [file] }));
        let mut f = Front::default();
        // A busy computer needs more time to read the file.
        for _ in 0..400 {
            f.run(10);
            if f.nodes.values().any(|n| n.0 == "Canvas" && n.1["reads"] == true) {
                break;
            }
        }
        f.run(20);
        // The views have a size only when the screens tell it.
        let views: Vec<u64> = f.nodes.iter().filter(|n| n.1 .0 == "Canvas" || n.1 .0 == "ApplicationWindow").map(|n| *n.0).collect();
        for id in views {
            f.send(id, "size", json!({ "w": 1000.0, "h": 700.0 }));
        }
        f.run(20);
        f
    }
    fn run(&mut self, n: usize) {
        for _ in 0..n {
            gtk::glib::run_ticks();
            gtk::glib::run_ready();
            std::thread::sleep(std::time::Duration::from_millis(5));
            for c in wire::changes().map(|c| serde_json::from_str::<Vec<Json>>(&c).unwrap()).unwrap_or_default() {
                let id = c[1].as_u64().unwrap_or(0);
                match c[0].as_str().unwrap() {
                    "n" => drop(self.nodes.insert(id, (c[2].as_str().unwrap().into(), c[3].clone()))),
                    "p" => {
                        if let Some(n) = self.nodes.get_mut(&id) {
                            for (k, v) in c[2].as_object().unwrap() {
                                n.1[k] = v.clone();
                            }
                        }
                    }
                    "x" => drop(self.nodes.remove(&id)),
                    "c" if c[1][0] == "focus" => self.focus = c[1][1]["id"].as_u64().unwrap(),
                    _ => {}
                }
            }
        }
    }
    fn send(&mut self, id: u64, name: &str, v: Json) -> bool {
        let used = gtk::front::event(id, name, &v);
        self.run(5);
        used
    }
    fn window(&self) -> u64 {
        *self.nodes.iter().find(|n| n.1 .0 == "ApplicationWindow").unwrap().0
    }
    /// Letters go to the control with the focus, in the way of that control.
    fn letters(&mut self, t: &str) {
        for c in t.chars() {
            let (class, p) = &self.nodes[&self.focus];
            if p["writes"] == true {
                self.send(self.focus, "commit", json!({ "text": c.to_string() }));
            } else if class == "TextView" || class.ends_with("Entry") {
                let t = format!("{}{c}", p["text"].as_str().unwrap_or(""));
                let at = t.chars().count();
                self.nodes.get_mut(&self.focus).unwrap().1["text"] = t.clone().into();
                self.send(self.focus, "text", json!({ "from": at, "to": at, "text": t }));
            } else {
                self.send(self.window(), "key", json!({ "char": c.to_string(), "mods": 0 }));
            }
        }
    }
    fn key(&mut self, code: u32) {
        if !self.send(self.window(), "key", json!({ "key": code, "mods": 0, "late": false })) {
            self.send(self.window(), "key", json!({ "key": code, "mods": 0, "late": true }));
        }
    }
    fn reads(&self) -> String {
        self.nodes.iter().filter(|n| n.1 .0 == "Canvas" && n.1 .1["reads"] == true).map(|n| gtk::front::answer(*n.0, "text", &Json::Null)["text"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n")
    }
}

#[test]
fn letters_go_into_the_text_and_the_cells() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Front::open("complex.docx");
    f.key(0xff50);
    f.letters("Typed-on-Windows ");
    assert!(f.reads().contains("Typed-on-Windows COMPLEX"), "{}", &f.reads()[..200]);
}

#[test]
fn letters_go_into_cells() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Front::open("complex.xlsx");
    f.key(0xff54);
    f.key(0xff53);
    f.letters("Windows person");
    f.key(0xff0d);
    f.key(0xff52);
    assert!(f.reads().contains("Windows person"), "{}", f.reads());
}

impl Front {
    /// Clicks on the view of the slides.
    fn click(&mut self, x: f64, y: f64, times: u32) {
        let id = *self.nodes.iter().find(|n| n.1 .0 == "Canvas" && n.1 .1["reads"] == true).unwrap().0;
        gtk::front::frame(id, 1.0);
        self.send(id, "move", json!({ "x": x, "y": y, "mods": 0 }));
        for clicks in 1..=times {
            self.send(id, "press", json!({ "x": x, "y": y, "mods": 0, "button": 1, "clicks": clicks }));
            self.send(id, "release", json!({ "x": x, "y": y, "mods": 0, "button": 1, "clicks": clicks }));
        }
        self.focus = id;
    }
}

#[test]
fn letters_go_into_a_slide() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Front::open("complex.pptx");
    f.click(420.0, 300.0, 2);
    f.key(0xff57);
    f.letters(" on Windows");
    assert!(f.reads().contains("COMPLEX-PPTX-TITLE on Windows"), "{}", f.reads());
}

#[test]
#[ignore = "only prints times"]
fn how_long_a_page_takes() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Front::open(&std::env::var("FILE").unwrap_or("complex.docx".into()));
    let views: Vec<u64> = f.nodes.iter().filter(|n| n.1 .0 == "Canvas").map(|n| *n.0).collect();
    for n in 0..4 {
        for v in &views {
            let t = std::time::Instant::now();
            let k = gtk::front::frame(*v, 1.0).map(|f| f.items.len());
            println!("{n} canvas {v}: {:?} {k:?} {}", t.elapsed(), gtk::pango::spent());
        }
        f.letters("a");
    }
}

/// An empty place of a layout takes the letters after one click, as in PowerPoint.
#[test]
fn letters_go_into_an_empty_place() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut f = Front::open(&format!("{}/../../core/rust/core/tests/fixtures/corpus/notes.pptx", env!("CARGO_MANIFEST_DIR")));
    f.key(0xff56);
    f.click(500.0, 400.0, 1);
    f.letters("Words in a place");
    assert!(f.reads().contains("Words in a place"), "{}", f.reads());
}

/// Shift+F10 and the menu key open the menu that the right button opens.
#[test]
fn the_menu_opens_from_the_keyboard() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    for name in ["complex.docx", "complex.xlsx", "complex.pptx", "complex.pdf"] {
        for (key, mods) in [(0xffc7, 1), (0xff67, 0)] {
            // The program lives in one thread, and each start needs a new one.
            let menus = std::thread::spawn(move || {
                let mut f = Front::open(name);
                f.send(f.window(), "key", json!({ "key": key, "mods": mods, "late": false }));
                f.nodes.values().filter(|n| n.0 == "PopoverMenu").count()
            });
            assert_eq!(menus.join().unwrap(), 1, "{name}: menus after {key:x}");
        }
    }
}
