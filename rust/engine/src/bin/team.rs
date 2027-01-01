//! For rust/test/team.js: a few people on one team, each with a folder of their own. One thing per line of input.
use engine::{store::text, sys::es, team::{Around, Team}};
use serde_json::{json, Value};
use std::{collections::HashMap, io::{stdin, BufRead}, path::Path, sync::{Arc, Mutex}};

fn main() {
    let mut all: HashMap<String, (Team, Arc<Mutex<Value>>)> = HashMap::new(); let turn = |b: &[u8]| Ok(b.iter().map(|x| x ^ 90).collect());
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).map_err(es).expect("one JSON object per line"); let who = text(&q, "who").to_string();
        if q["f"] == "open" { let d = Path::new(text(&q, "dir")); let s = Arc::new(Mutex::new(q["s"].clone())); let (a, b) = (s.clone(), s.clone()); let t = Team::new(d, &d.join("team.bin"), Around { hide: Box::new(turn), show: Box::new(turn), list: Box::new(move || a.lock().unwrap()["list"].as_array().cloned().unwrap_or_default()), state: Box::new(move || b.lock().unwrap()["state"].clone()) }); t.start(); all.insert(who, (t, s)); println!("{{}}"); continue; }
        let (t, s) = &all[&who]; let r = match text(&q, "f") { "set" => { *s.lock().unwrap() = q["s"].clone(); t.tick(); json!({}) } _ => match t.act(&q["o"]) { Ok(v) => v, Err(e) => json!({ "ok": false, "error": e }) } }; println!("{r}");
    }
}
