//! For rust/parity.js: does one thing per line of input and says what came out, so it can be held next to the Electron version.
use engine::{numbers as n, projects as p, settings, store};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::{Path, PathBuf}};

fn go(f: &str, a: &[Value]) -> Result<Value, String> {
    let s = |i: usize| a.get(i).and_then(|x| x.as_str()).unwrap_or(""); let d = |i: usize| PathBuf::from(s(i)); let v = |i: usize| a.get(i).cloned().unwrap_or(Value::Null);
    Ok(match f {
        "readAll" => store::read_all(&d(0)), "answer" => { store::answer(&d(0), s(1), s(2), s(3))?; json!(true) }
        "settings" => json!(settings::read(&d(0))), "set" => json!(settings::write(&d(0), &[(s(1), a.get(2).cloned())])?), "names" => json!(settings::names(s(0))),
        "load" => json!(p::load_all(&d(0))), "add" => { p::add(&d(0), s(1))?; Value::Null } "adopt" => json!(p::adopt(&d(0), v(1).as_array().map(|x| &x[..]).unwrap_or(&[]))?), "create" => json!(p::create(&d(0), s(1), s(2))?), "ready" => { p::ready(s(0))?; Value::Null }
        "inner" => json!(p::inner(&d(0), 2)), "info" => p::info(s(0)), "left" => json!(p::left(s(0), |_| false)?), "mainOf" => json!(p::main_of(s(0))), "snapshot" => json!(p::snapshot(s(0))?), "inside" => json!(p::inside(s(0), s(1))), "words" => json!(p::words(s(0))), "toolText" => json!(p::tool_text(&v(0))), "chats" => json!(p::chats(&mut Default::default())),
        "sums" => n::sums(&v(0))?, "money" => json!(n::money(v(0).as_i64().unwrap_or(0), s(1))), "cents" => json!(n::cents(&v(0), s(1))?), "take" => json!(n::take(Path::new(s(0)), &v(1).as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>(), s(2), s(3), s(4))?), "claim" => { n::claim(Path::new(s(0)), s(1), s(2))?; Value::Null }
        "teamAt" => { let a = engine::team::address(s(0))?; json!([a.host, a.port, a.user, a.password(), a.database, a.local]) } "teamSame" => json!(engine::team::print(&engine::team::same(s(0)))), "teamReport" => engine::team::report(&v(0), &v(1)),
        _ => return Err(format!("Unknown: {f}")),
    })
}
fn main() { for l in stdin().lock().lines().map_while(Result::ok) { let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); println!("{}", match go(q["f"].as_str().unwrap_or(""), q["a"].as_array().map(|x| &x[..]).unwrap_or(&[])) { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }); } }
