//! The board: your own to-do list, and what happens when a card is dropped in another column.
//! It never approves anything. A drop that sends work out opens the card, and Approve stays a button there.
use crate::{board::{parsed, BUSY}, clients::{list, yes}, core::Core, papers::word, store::{now, text}, sys::{b36, cut, dice, es, millis, write_json, Res, WORDS}};
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex}};

/// A project got another name: what is on your list moves along.
pub fn renamed(core: &Core, from: &str, to: &str) -> Res<()> { let _one = ONE.lock().unwrap(); let mut l = read(core)?; for x in l.iter_mut().filter(|x| x["project"] == from) { x["project"] = json!(to); } save(core, l) }
static ONE: Mutex<()> = Mutex::new(()); // one change at a time
fn file(root: &Path) -> PathBuf { root.join("todo.json") }
/// A file that can't be read is never written over.
fn read(core: &Core) -> Res<Vec<Value>> { read_in(&core.root()) }
fn read_in(root: &Path) -> Res<Vec<Value>> { let s = match std::fs::read_to_string(file(root)) { Ok(s) => s, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]), Err(e) => return Err(es(e)) }; match serde_json::from_str(s.trim_start_matches('\u{feff}')) { Ok(Value::Array(l)) => Ok(l.into_iter().filter(|x| x["id"].is_string() && x["text"].is_string()).collect()), _ => Err("todo.json can’t be read. Mend it or move it away".into()) } }
fn save(core: &Core, l: Vec<Value>) -> Res<()> { write_json(&file(&core.root()), &json!(l))?; core.push(); Ok(()) }
/// Is this job back on the list?
pub fn has(root: &Path, id: &str) -> Res<bool> { Ok(read_in(root)?.iter().any(|x| x["was"] == id)) }
/// Asks again about a job you said no to. In turn with the board, so the same job can't go back on the list at the same moment.
pub fn reopen(core: &Core, id: &str) -> Res<()> { let _one = ONE.lock().unwrap(); if core.demo() { return Err("Leave the demo first".into()); } core.runner().reopen(id) }
pub fn view(core: &Core) -> Value { match read(core) { Ok(l) => json!({ "list": l.into_iter().filter(|x| !yes(&x["done"]) || parsed(text(x, "done")).is_some_and(|t| (millis() as i64) - t < 14 * 86_400_000)).collect::<Vec<_>>() }), Err(e) => json!({ "list": [], "error": e }) } }
/// Does one thing. Gives back { ok } or { ok: false, error }.
pub fn act(core: &Core, o: &Value) -> Value { let _one = ONE.lock().unwrap(); match go(core, o) { Ok(mut r) => { r["ok"] = json!(true); r } Err(e) => json!({ "ok": false, "error": cut(&e, 200) }) } }
fn go(core: &Core, o: &Value) -> Res<Value> {
    let words = || { let t = cut(word(&o["text"]).trim(), WORDS); if t.is_empty() { Err("Say what to do".to_string()) } else { Ok(t) } }; let id = text(o, "id"); let find = |l: &[Value]| l.iter().position(|y| y["id"] == id).ok_or("That card is gone"); let new = || format!("todo-{}{}", b36(millis()), dice(3)); let nothing = Ok(json!({}));
    let project = || { let n = text(o, "project"); if n.is_empty() || core.list().iter().any(|p| p["name"] == n) { Ok(n.to_string()) } else { Err("No such project") } }; let flow = || if core.demo() { Err("Leave the demo first") } else { Ok(core.flow()) }; let done = |r: Res<String>| r.and_then(|s| if s.is_empty() { Ok(json!({})) } else { Err(s) });
    match text(o, "do") {
        "add" => { let t = words()?; let mut l = read(core)?; let id = new(); l.insert(0, json!({ "id": id, "text": t, "project": project()?, "at": now() })); save(core, l)?; Ok(json!({ "id": id })) }
        "edit" => { let mut l = read(core)?; let i = find(&l)?; l[i]["text"] = json!(words()?); l[i]["project"] = json!(project()?); save(core, l)?; nothing }
        "remove" => { let mut l = read(core)?; l.remove(find(&l)?); save(core, l)?; nothing }
        // before: the card it lands above, or nothing for the end.
        "move" => { let mut l = read(core)?; let mut x = l.remove(find(&l)?); if let Some(m) = x.as_object_mut() { m.shift_remove("done"); } let i = l.iter().position(|y| y["id"] == o["before"]).unwrap_or(l.len()); l.insert(i, x); save(core, l)?; nothing }
        "tick" => { let mut l = read(core)?; let i = find(&l)?; l[i]["done"] = json!(now()); save(core, l)?; nothing }
        // An agent takes it. The card leaves the list only once the job is there.
        "start" => {
            if core.demo() { return Err("Leave the demo first".into()); } let mut l = read(core)?; let i = find(&l)?; let x = l[i].clone(); let name = if yes(&o["project"]) { text(o, "project") } else { text(&x, "project") }; let p = core.list().into_iter().find(|p| p["name"] == name).ok_or("Pick a project first")?; let k = text(&p, "kind"); if !k.is_empty() && k != "git" { return Err(format!("{name} is a plain folder without git, so agents can’t work on it yet")); }
            let (r, was) = (core.runner(), text(&x, "was")); if !was.is_empty() && r.is_live(was) { return Err("The last try is still stopping. Try again in a moment".into()); } let (_, folder) = core.folder(text(&p, "id"), "")?; let t = r.create(name, &folder, text(&x, "text"), x["from"].clone(), "")?; if !was.is_empty() { if let Ok(w) = r.read(was) { r.save(&Arc::new(Mutex::new(w)), json!({ "again": t["id"] })); } } l.remove(i); save(core, l)?; Ok(json!({ "id": t["id"] }))
        }
        // Out of an agent's hands and back on the list, with the same words.
        "back" => {
            if core.demo() { return Err("Leave the demo first".into()); } let r = core.runner(); let t = r.read(id)?; let stopped = t["stage"] == "stopped"; if !yes(&t["runner"]) || !(BUSY.contains(&text(&t, "stage")) || (stopped && !yes(&t["again"]))) { return Err("It isn’t being worked on any more".into()); } let mut l = read(core)?; if l.iter().any(|x| x["was"] == t["id"]) { return Err("It is on the list already".into()); }
            if !stopped && !r.stop(id) { return Err("It couldn’t be stopped. Try again in a moment".into()); } if stopped && yes(&t["cut"]) { r.save(&Arc::new(Mutex::new(t.clone())), json!({ "cut": false })); }
            let mut w = vec![text(&t, "ask").to_string()]; w.extend(list(&t, "notes").iter().map(word)); let mut x = json!({ "id": new(), "text": cut(&w.join("\n"), WORDS), "project": t["project"], "at": now(), "was": t["id"] }); if yes(&t["from"]) { x["from"] = t["from"].clone(); } l.insert(0, x); save(core, l)?; nothing
        }
        "accepted" => done(flow()?.accepted(&json!({ "client": o["client"], "project": o["project"], "number": o["number"] }))), "declined" => done(flow()?.declined(&json!({ "client": o["client"], "project": o["project"], "number": o["number"] }))), "unaccept" => done(flow()?.unaccept(&json!({ "client": o["client"], "project": o["project"], "number": o["number"] }))), "again" => done(flow()?.again(&json!({ "client": o["client"], "project": o["project"], "kind": o["kind"] }))), "finished" => done(flow()?.finished(&json!({ "client": o["client"], "project": o["project"] }))), "paid" => done(flow()?.paid(&json!({ "client": o["client"], "invoice": o["invoice"], "method": o["method"] }), "")),
        _ => Err("The board can’t do that".into()),
    }
}
