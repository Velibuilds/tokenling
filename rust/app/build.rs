//! Collects the pages from src/ into rust/ui, and packs the demo work and the starter documents into the program.
use std::{env, fs, path::Path};
fn walk(d: &Path, root: &Path, out: &mut String) { let mut l: Vec<_> = fs::read_dir(d).unwrap().flatten().map(|e| e.path()).collect(); l.sort(); for p in l { if p.is_dir() { walk(&p, root, out) } else { out.push_str(&format!("({:?}, include_bytes!({:?}) as &[u8]),", p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), p.canonicalize().unwrap())); } } }
fn pack(d: &str, name: &str) { println!("cargo:rerun-if-changed={d}"); let mut s = String::from("["); walk(Path::new(d), Path::new(d), &mut s); s.push(']'); fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(name), s).unwrap(); }
/// Written only when it changed, so an unchanged page doesn't start a new build.
fn put(f: &Path, b: &[u8]) { fs::create_dir_all(f.parent().unwrap()).unwrap(); if fs::read(f).ok().as_deref() != Some(b) { fs::write(f, b).unwrap(); } }
const PAGES: [&str; 4] = ["index.html", "window.html", "wall.html", "pick.html"];
const FILES: [&str; 38] = ["style.css", "looks.css", "tint.css", "window.css", "content.css", "wall.css", "pick.css", "look.js", "place.js", "app.js", "home.js", "more.js", "pipe.js", "chan.js", "sprites.js", "md.js", "window.js", "team-page.js", "content-page.js", "grow.js", "repeat.js", "side.js", "box.js", "wall.js", "pick.js", "web/web.js", "web/qrcode.js", "web/phone.html", "web/app.html", "web/live.js", "web/live.css", "web/app.js", "web/phone.js", "web/phone.css", "web/pair.html", "web/pair.js", "web/manifest.webmanifest", "web/icon.png"];
fn main() {
    let (src, out) = (Path::new("../../src"), Path::new("../ui")); for f in FILES { println!("cargo:rerun-if-changed=../../src/{f}"); put(&out.join(f), &fs::read(src.join(f)).unwrap()); }
    // The desktop pages get the bridge to Rust before their own scripts, and leave to use it.
    for f in PAGES { println!("cargo:rerun-if-changed=../../src/{f}"); let mut s = fs::read_to_string(src.join(f)).unwrap(); let at = s.find("<script src=\"look.js\">").expect("every page starts with its look"); s.insert_str(at, "<script src=\"shell.js\"></script>"); if !s.contains("connect-src") { let n = s.replacen("img-src data:", "img-src data:; connect-src ipc: http://ipc.localhost", 1); assert_ne!(n, s); s = n; } put(&out.join(f), s.as_bytes()); }
    println!("cargo:rerun-if-changed=../shell.js"); put(&out.join("shell.js"), &fs::read("../shell.js").unwrap()); println!("cargo:rerun-if-changed=../../fonts"); for e in fs::read_dir("../../fonts").unwrap().flatten() { put(&out.join("fonts").join(e.file_name()), &fs::read(e.path()).unwrap()); }
    pack("../../demo", "demo.rs"); pack("../../starter/documents", "starter.rs"); tauri_build::build()
}
