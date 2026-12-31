//! For rust/test/call.js: a call in a real hidden terminal, one step per line of input.
use engine::call::{words_of, Around, Call};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead, Write}, path::Path, sync::{Arc, Mutex}};
fn main() {
    let a: Vec<String> = std::env::args().collect(); let saw: Arc<Mutex<Vec<Value>>> = Default::default(); let put = |n: &'static str| { let s = saw.clone(); move |v: Value| s.lock().unwrap().push(json!([n, v])) }; let words = Arc::new(Mutex::new("Projects: Web shop".to_string())); let w = words.clone(); let (p1, p2, p3, p4) = (put("act"), put("tell"), put("log"), put("save"));
    let c = Call::new(Path::new(&a[1]), Path::new(&a[2]), Around { words: Box::new(move || w.lock().unwrap().clone()), act: Box::new(move |o, s| { p1(json!([o, s])); if o["task"] == "bad" { "There is no such project.".into() } else { String::new() } }), tell: Box::new(move |s, t, f| p2(json!([s, t, f]))), log: Box::new(move |s, d| p3(json!([s, d]))), save: Box::new(move |r| p4(r.clone())) });
    for l in stdin().lock().lines().map_while(Result::ok) { let q: Value = serde_json::from_str(&l).unwrap(); let r = match q[0].as_str().unwrap() { "press" => { c.press(); Value::Null } "watch" => { c.watch(); Value::Null } "state" => json!([c.state(), c.fix()]), "saw" => json!(std::mem::take(&mut *saw.lock().unwrap())), "who" => json!([c.signed(), c.same()]), "words" => { *words.lock().unwrap() = q[1].as_str().unwrap().into(); Value::Null } "talk" => json!(words_of(q[1].as_str().unwrap())), "stop" => { c.stop(); Value::Null } _ => json!("?") }; println!("{r}"); std::io::stdout().flush().unwrap(); }
    c.stop();
}
