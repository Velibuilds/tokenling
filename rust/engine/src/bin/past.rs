//! For rust/test/past.js: old chats and usage, one step per line of input.
use engine::{history::{hide, owner, History}, usage::Collector};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead, Write}, path::PathBuf, time::Instant};
fn main() {
    let a: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect(); let mut h = History::new(&a[0], Some(&a[1])); let mut c = Collector::new(&a[2]);
    for l in stdin().lock().lines().map_while(Result::ok) { let q: Value = serde_json::from_str(&l).unwrap(); let s = q[1].as_str().unwrap_or(""); let t = Instant::now(); let r = match q[0].as_str().unwrap() { "sync" => json!(h.sync(&|| {})), "again" => { h = History::new(&a[0], Some(&a[1])); c = Collector::new(&a[2]); Value::Null } "list" => json!(h.list(s)), "chat" => h.chat(s), "notes" => json!(h.notes()), "note" => h.note(s), "bring" => h.bring(&q[1].as_array().unwrap().iter().map(|x| PathBuf::from(x.as_str().unwrap())).collect::<Vec<_>>()).unwrap_or_else(|e| json!({ "error": e })), "hide" => json!(hide(s)), "owner" => json!(owner(s, q[2].as_array().unwrap())), "usage" => c.refresh(&|_, _| {}).unwrap(), _ => json!("?") }; println!("{}", json!({ "v": r, "ms": t.elapsed().as_millis() as u64 })); std::io::stdout().flush().unwrap(); }
}
