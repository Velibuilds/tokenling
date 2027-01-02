//! For rust/test/office.js: documents and client steps, one step per line of input, with a stand-in for the writer and the PDF maker.
use engine::{clients::yes, flow::{day, deposit, Around, Flow}, meetings, panel::Panel, papers::{amounts, Hands, Papers}, store::{self, load, text}};
use serde_json::{json, Value};
use std::{fs, io::{stdin, BufRead}, path::PathBuf, sync::{Arc, Mutex}, thread::sleep, time::Duration};

#[derive(Default)]
struct World { say: Value, saw: Vec<String>, tasks: Vec<Value>, clock: i64, codes: Vec<Value>, mails: Vec<Value> }
fn lacks(d: &Value) -> Vec<String> { let no = |k: &str| !yes(&d[k]); match text(d, "kind") { "agreement" if no("law") => vec!["which country’s law".into()], "receipt" if no("method") => vec!["how it was paid".into()], k if (k == "invoice" || (k == "quote" && std::env::var_os("PANEL_AT").is_some())) && no("number") => vec!["number from the panel".into()], _ => vec![] } }
fn main() {
    let root = PathBuf::from(std::env::args().nth(1).expect("a folder")); let w = Arc::new(Mutex::new(World::default())); let (a, m) = (w.clone(), w.clone());
    let hands = Hands { write: Box::new(move |_, _, p| { let mut w = a.lock().unwrap(); let k = p.split(' ').nth(2).unwrap_or("").to_string(); w.saw.push(p); if w.say["broken"] == json!(true) { return Err("No plan left".into()); } Ok(format!("```json\n{}\n```", if yes(&w.say[&k]) { w.say[&k].clone() } else { json!({}) })) }), make: Box::new(|j, _| { fs::write(j.with_extension("pdf"), "pdf").unwrap(); Ok(lacks(&load(j).unwrap())) }), mail: Box::new(move |v| { let mut w = m.lock().unwrap(); w.mails.push(v.clone()); if w.say["nomail"] == json!(true) { Err("Gmail didn’t answer".into()) } else { Ok("https://mail.google.com/x".into()) } }), panel: { let r = root.clone(); Box::new(move |n| { let at = std::env::var("PANEL_AT").unwrap_or_default(); Panel::with(n, r.join("claude.json"), Arc::new(move |_, h, b| engine::panel::post(&at, h, b))) }) } };
    let papers = Papers::new(&root, hands, || {}); let (t, c, k, r) = (w.clone(), w.clone(), w.clone(), root.clone());
    let flow = Flow::new(&root, papers.clone(), Around { tasks: Box::new(move || t.lock().unwrap().tasks.clone()), ask: Box::new(move |q| meetings::ask(&r, q).unwrap()), codes: Box::new(move || k.lock().unwrap().codes.clone()), changed: Box::new(|| {}), now: Box::new(move || c.lock().unwrap().clock) });
    let (x, y) = (flow.clone(), flow.clone()); let _ = papers.0.ready.set(Box::new(move |p, d| x.ready(p, d))); let _ = papers.0.dropped.set(Box::new(move |p, _| y.dropped(p)));
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); let v = |i: usize| q["a"][i].clone(); let s = |i: usize| q["a"][i].as_str().unwrap_or("").to_string();
        let r: Result<Value, String> = (|| Ok(match text(&q, "f") {
            "say" => { w.lock().unwrap().say = v(0); Value::Null } "tasks" => { w.lock().unwrap().tasks = v(0).as_array().cloned().unwrap_or_default(); Value::Null } "codes" => { w.lock().unwrap().codes = v(0).as_array().cloned().unwrap_or_default(); Value::Null } "clock" => { w.lock().unwrap().clock = v(0).as_i64().unwrap(); Value::Null }
            "create" => { let mut p = papers.create(v(0))?; if let Some(p) = p.as_mut() { *p = json!({ "id": p["id"], "where": p["where"], "date": p["date"] }); } json!(p) }
            "answer" => { let l = store::read_all(&root); let a = l["approvals"].as_array().unwrap().iter().find(|a| text(a, "title").starts_with(&s(0)) || text(a, "id").starts_with(&s(0))).cloned().ok_or("nothing like that is waiting")?; store::answer(&root, text(&a, "id"), &s(1), &s(2))?; if text(&a, "id").starts_with("paper-") { papers.answered(text(&a, "id"))?; } a["title"].clone() }
            "accepted" => json!(flow.accepted(&v(0))?), "paid" => json!(flow.paid(&v(0), &s(1))?), "finished" => json!(flow.finished(&v(0))?), "declined" => json!(flow.declined(&v(0))?), "unaccept" => json!(flow.unaccept(&v(0))?), "again" => json!(flow.again(&v(0))?), "change" => json!(papers.change(&s(0), &s(1))?), "ready" => json!(papers.all().into_iter().filter(|p| p["state"] == "ready").collect::<Vec<_>>()), "about" => json!(flow.about(&v(0), &s(1))?), "where" => json!(flow.place(&v(0))?), "look" => { flow.safely(); Value::Null }
            "overdue" => { let c = papers.clients(); for mut x in c.all()? { for d in x["docs"].as_array_mut().into_iter().flatten() { if d["kind"] == "invoice" { d["due"] = json!("2020-01-01"); } } c.save(&x)?; } Value::Null } "view" => flow.view(), "lines" => json!(flow.lines(|_| true)), "waiting" => store::read_all(&root)["approvals"].clone(), "saw" => json!(std::mem::take(&mut w.lock().unwrap().saw)), "mails" => json!(std::mem::take(&mut w.lock().unwrap().mails)), "pdf" => json!(papers.pdf(&s(0))?), "recover" => { papers.recover(); Value::Null } "kinds" => json!(papers.kinds()),
            "amounts" => json!(amounts(&s(0))), "deposit" => json!(deposit(&[s(0)])), "day" => json!(day(&s(0), &s(1))), x => return Err(format!("Unknown: {x}")),
        }))();
        for _ in 0..2000 { if papers.busy() == 0 { break; } sleep(Duration::from_millis(2)); }
        println!("{}", match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) });
    }
}
