//! For rust/test/draw.js: one question about a post per line of input.
use engine::draw;
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::{Path, PathBuf}};
fn main() {
    for l in stdin().lock().lines().map_while(Result::ok) { let q: Vec<Value> = serde_json::from_str(&l).unwrap(); let kit = q[1].as_str().map(PathBuf::from); let kit = kit.as_deref(); let from = std::time::Instant::now();
        let r = match q[0].as_str().unwrap() { "check" => Ok(json!(draw::check_kit(kit, &q[2]))), "guide" => Ok(json!(draw::guide(kit))), _ => draw::draw(kit, &q[2], Path::new(q[3].as_str().unwrap())).map(|l| json!(l)) };
        println!("{}", match r { Ok(v) => json!({ "v": v, "ms": from.elapsed().as_millis() as u64 }), Err(e) => json!({ "e": e }) }); }
}
