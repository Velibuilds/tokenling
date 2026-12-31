//! For rust/test/out.js: invites, messages and the pipeline, one step per line of input, with stand-ins for Claude, WhatsApp and the calendar.
use engine::{board::{self, Memory}, outbox::{event, Around, Outbox}, store};
use serde_json::{json, Value};
use std::{fs, io::{stdin, BufRead}, path::PathBuf, sync::{Arc, Mutex}, thread::sleep, time::Duration};
#[derive(Default)]
struct World { say: Value, saw: Vec<Value> }
fn main() {
    let root = PathBuf::from(std::env::args().nth(1).unwrap()); let w: Arc<Mutex<World>> = Default::default(); let (a, b, c) = (w.clone(), w.clone(), w.clone()); let mut mem = Memory::default(); let mut pipe = vec![];
    let no = |w: &World, k: &str| w.say[k].as_str().map(String::from); let (n1, n2, n3) = (no, no, no);
    let x = Outbox::new(&root, Around { think: Box::new(move |p| { let mut w = a.lock().unwrap(); w.saw.push(json!(["prompt", p])); n1(&w, "broken").map_or_else(|| Ok(w.say["raw"].as_str().map(String::from).unwrap_or_else(|| format!("Here: {} ok", w.say["o"]))), Err) }), open: Box::new(move |v| { let mut w = b.lock().unwrap(); w.saw.push(json!(["open", v])); n2(&w, "shut").map_or(Ok(()), Err) }), send: Box::new(move |app, e| { let mut w = c.lock().unwrap(); w.saw.push(json!(["send", app, e])); n3(&w, "offline").map_or(Ok("https://calendar.google.com/calendar/x".into()), Err) }), changed: Box::new(|| {}) });
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); let v = |i: usize| q["a"][i].clone(); let s = |i: usize| q["a"][i].as_str().unwrap_or("").to_string(); let n = |i: usize| q["a"][i].as_i64().unwrap_or(0);
        let r: Result<Value, String> = (|| Ok(match q["f"].as_str().unwrap() {
            "say" => { w.lock().unwrap().say = v(0); Value::Null } "saw" => json!(std::mem::take(&mut w.lock().unwrap().saw)), "write" => { let f = root.join(s(0)); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, s(1)).unwrap(); Value::Null }
            "create" => json!(x.create(&s(0), &v(1), &s(2), &s(3), &s(4))?), "answer" => { store::answer(&root, &s(0), &s(1), &s(2))?; x.answered(&s(0))?; Value::Null } "change" => json!(x.change(&s(0), &s(1))?), "waiting" => json!(x.waiting()), "label" => json!(x.waiting().iter().map(|p| x.label(p)).collect::<Vec<_>>()), "people" => json!(x.people()), "calendars" => json!(x.calendars()), "cards" => store::read_all(&root)["approvals"].clone(), "recover" => { x.recover(); Value::Null } "event" => event(&v(0)), "hearing" => json!(x.hearing()),
            "pipe" => { pipe = board::pipeline(&v(0), &mut mem, n(1)); json!(pipe) } "wanted" => json!(board::wanted(&v(0), &mut mem, &pipe)), "close" => { board::close(&v(0), &mut mem, &pipe, &s(1)); Value::Null } f => return Err(format!("Unknown: {f}")),
        }))();
        while x.busy() > 0 { sleep(Duration::from_millis(3)); } println!("{}", match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) });
    }
}
