//! For rust/test/clients.js: one call on the client folders per line of input, and what came out.
use engine::clients::{bare, near, safe, Clients};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::Path};

fn go(c: &Clients, f: &str, a: &[Value]) -> Result<Value, String> {
    let v = |i: usize| a.get(i).cloned().unwrap_or(Value::Null); let s = |i: usize| a.get(i).and_then(|x| x.as_str()).unwrap_or("");
    Ok(match f {
        "bare" => json!(bare(s(0))), "near" => json!(near(s(0), s(1))), "safe" => json!(safe(s(0), 60)), "brands" => json!(c.brands()), "all" => json!(c.all()?), "find" => c.find(s(0))?,
        "match" => { let (one, like) = c.matching(s(0), s(1))?; json!({ "one": one, "like": like }) } "record" => json!(c.record(&v(0), &v(1))?), "place" => json!(c.place(&v(0), s(1))?), "forget" => { c.forget(s(0))?; Value::Null }
        "invoices" => json!(c.invoices(&c.find(s(0))?, s(1))), "files" => json!(c.files()?), "path" => json!(c.path(s(0))?), "open" => json!(c.open(&c.find(s(0))?, a.get(1).and_then(|x| x.as_str()))), "agreed" => { let mut m = json!({}); for (k, n) in c.agreed(&c.find(s(0))?, s(1)) { m[k] = json!(n); } m }, "known" => json!(c.known(&c.find(s(0))?)),
        "take" => json!(c.take(s(0), s(1), s(2), s(3))?), "claim" => { c.claim(s(0), s(1), s(2))?; Value::Null }
        _ => return Err(format!("Unknown: {f}")),
    })
}
fn main() { let c = Clients::new(Path::new(&std::env::args().nth(1).expect("a folder"))); for l in stdin().lock().lines().map_while(Result::ok) { let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); println!("{}", match go(&c, q["f"].as_str().unwrap_or(""), q["a"].as_array().map(|x| &x[..]).unwrap_or(&[])) { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }); } }
