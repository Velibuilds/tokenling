//! For rust/test/phone.js: the phone page on a free port, and the hidden browser. phone <folder with the pages>, then one step per line. Or: phone look <address> <folder>.
use engine::phone::{Around, Phone};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::PathBuf, sync::{Arc, Mutex}};
fn main() {
    let a: Vec<String> = std::env::args().collect(); if a[1] == "look" { println!("{}", match engine::view::view(&a[2], &PathBuf::from(&a[3])) { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }); return; }
    if a[1] == "tail" { println!("{}", engine::phone::tail(a[2].parse().unwrap())); return; } if a[1] == "tailon" { println!("{}", engine::phone::tail_on(a[2].parse().unwrap(), a[3] == "1")); return; }
    let (dir, saved, paired) = (PathBuf::from(&a[1]), Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0))); let (s, n) = (saved.clone(), paired.clone());
    let p = Phone::new(0, vec![], Around { page: Box::new(move |f| std::fs::read(if f.starts_with("fonts/") { dir.join("..").join(f) } else { dir.join(f) }).ok()), look: Box::new(|| "glass".into()), api: Box::new(|n, v| match n { "get" => Some(json!({ "got": v })), "stop" => Some(Value::Null), "asknow" => Some(json!([1, "ş"])), _ => None }), save: Box::new(move |l| *s.lock().unwrap() = l.to_vec()), paired: Box::new(move || *n.lock().unwrap() += 1) });
    assert!(p.listen()); println!("{}", json!(p.port()));
    for l in stdin().lock().lines().map_while(Result::ok) { let q: Vec<Value> = serde_json::from_str(&l).unwrap(); println!("{}", match q[0].as_str().unwrap() { "send" => { p.send(q[1].as_str().unwrap(), &q[2]); Value::Null } "remove" => { p.remove(q[1].as_str().unwrap()); Value::Null } "current" => p.current(), "saved" => json!([*saved.lock().unwrap(), *paired.lock().unwrap()]), _ => { p.close(); Value::Null } }); }
}
