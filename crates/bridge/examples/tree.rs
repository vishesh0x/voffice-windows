//! Prints the tree of controls that the screens get for a file, or for the start window: `cargo run --example tree -- FILE`.

use gtk::wire::{self, Json};
use std::collections::BTreeMap;

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    std::env::set_var("VOFFICE_HOME", std::env::temp_dir().join("voffice-tree"));
    wire::set_query(|q| if q.contains("\"here\"") { Some("true".into()) } else { None });
    let mut f = |v: &Json| voffice_native::start::start(v);
    f(&wire::json!({ "languages": ["en-US"], "files": files }));
    let (mut nodes, mut kids): (BTreeMap<u64, (String, Json)>, BTreeMap<u64, Vec<(String, u64)>>) = Default::default();
    for _ in 0..60 {
        gtk::glib::run_ticks();
        gtk::glib::run_ready();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let Some(c) = wire::changes() else { continue };
        for c in serde_json::from_str::<Vec<Json>>(&c).unwrap() {
            let id = c[1].as_u64().unwrap_or(0);
            match c[0].as_str().unwrap() {
                "n" => drop(nodes.insert(id, (c[2].as_str().unwrap().into(), c[3].clone()))),
                "k" => drop(kids.insert(id, c[2].as_array().unwrap().iter().map(|k| (k[0].as_str().unwrap().into(), k[1].as_u64().unwrap())).collect())),
                "p" => {
                    if let Some(n) = nodes.get_mut(&id) {
                        for (k, v) in c[2].as_object().unwrap() {
                            n.1[k] = v.clone();
                        }
                    }
                }
                "c" => println!("call {}", c[1]),
                _ => {}
            }
        }
    }
    let roots: Vec<u64> = nodes.iter().filter(|n| n.1 .0.ends_with("Window")).map(|n| *n.0).collect();
    fn show(id: u64, slot: &str, deep: usize, nodes: &BTreeMap<u64, (String, Json)>, kids: &BTreeMap<u64, Vec<(String, u64)>>) {
        let Some((class, p)) = nodes.get(&id) else { return };
        let p: String = p.to_string().chars().take(260).collect();
        println!("{}{slot}: {class} #{id} {p}", "  ".repeat(deep));
        for (s, k) in kids.get(&id).into_iter().flatten() {
            show(*k, s, deep + 1, nodes, kids);
        }
    }
    for r in roots {
        show(r, "root", 0, &nodes, &kids);
    }
}
