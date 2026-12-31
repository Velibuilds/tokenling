//! For rust/test/mail.js: one email draft, or one event, per line of input.
use engine::mail;
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::Path};
fn main() {
    for l in stdin().lock().lines().map_while(Result::ok) { let q: Vec<Value> = serde_json::from_str(&l).unwrap(); let s = |i: usize| q[i].as_str().unwrap_or("");
        let r = match s(0) { "draft" => mail::draft(&q[1]), "result" => mail::result(s(1), s(2), &q[3]), _ => mail::once(s(1), s(2), &q[3], Path::new(s(4)), &regex::Regex::new(r#"https://[^\s"\\]*calendar[^\s"\\]*"#).unwrap(), &["delete_event"], "calendar") };
        println!("{}", match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }); }
}
