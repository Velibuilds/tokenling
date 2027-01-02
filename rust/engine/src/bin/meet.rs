//! For rust/test/meet.js: meetings and WhatsApp, one step per line of input, with a stand-in for the reader.
use engine::{clients::yes, meetings::{named, Around, Meetings, Wispr}, store::{self, text}, whatsapp::{digits, link, phone, WhatsApp}};
use serde_json::{json, Value};
use std::{io::{stdin, BufRead}, path::PathBuf, sync::{Arc, Mutex}};

#[derive(Default)]
struct World { say: Value, saw: Vec<Value>, list: Vec<Value>, chats: Vec<String> }
type Shared = Arc<Mutex<World>>;
fn note(w: &Shared, what: &'static str) -> impl Fn(Value) + Send + Sync + 'static { let w = w.clone(); move |v| w.lock().unwrap().saw.push(json!([what, v])) }
fn main() {
    let a: Vec<String> = std::env::args().collect(); let root = PathBuf::from(&a[1]); let w: Shared = Default::default(); let (t, l, s, c) = (w.clone(), w.clone(), w.clone(), w.clone()); let (n1, n2, n3, n4) = (note(&w, "start"), note(&w, "minutes"), note(&w, "invite"), note(&w, "offer"));
    let wa = WhatsApp::new(&root, root.join("wpn.db"), a[2].parse().unwrap(), move || c.lock().unwrap().chats.clone());
    let m = Meetings::new(&root, Wispr { dir: root.join("wispr") }, Some(wa), Around {
        think: Box::new(move |_, p| { let mut w = t.lock().unwrap(); w.saw.push(json!(["prompt", p])); if w.say["broken"] == json!(true) { Err("No plan left".into()) } else { Ok(w.say["raw"].as_str().map(String::from).unwrap_or_else(|| format!("Here: {} ok", w.say))) } }), list: Box::new(move || l.lock().unwrap().list.clone()),
        start: Box::new(move |v| { n1(v.clone()); if s.lock().unwrap().say["full"] == json!(true) { Err("The folder is gone".into()) } else { Ok(()) } }), minutes: Box::new(move |m| { n2(m["id"].clone()); Ok(()) }), invite: Box::new(move |o, m, k| { n3(json!([o, m["title"], k])); Ok(()) }), offer: Box::new(move |o, m, k| { n4(json!([o, m["title"], k])); Ok(()) }), add: Box::new(|| "Add your project folder first".into()), changed: Box::new(|| {}),
    });
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); let v = |i: usize| q["a"][i].clone(); let s = |i: usize| q["a"][i].as_str().unwrap_or("").to_string(); let n = |i: usize| q["a"][i].as_i64().unwrap_or(0); let wa = m.0.whatsapp.as_ref().unwrap();
        let r: Result<Value, String> = (|| Ok(match text(&q, "f") {
            "say" => { w.lock().unwrap().say = v(0); Value::Null } "list" => { w.lock().unwrap().list = v(0).as_array().cloned().unwrap_or_default(); Value::Null } "chats" => { w.lock().unwrap().chats = v(0).as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(); Value::Null } "saw" => json!(std::mem::take(&mut w.lock().unwrap().saw)),
            "switch" => { m.switch(yes(&v(0)), n(1)); if yes(&v(0)) { m.look(); } Value::Null } "look" => { m.look(); Value::Null } "read" => { m.read(&v(0), n(1)); Value::Null } "shelf" => m.shelf(&s(0)), "one" => m.one(&s(0)), "again" => { m.again(&s(0))?; for _ in 0..500 { if !m.0.busy.load(std::sync::atomic::Ordering::SeqCst) { break; } std::thread::sleep(std::time::Duration::from_millis(5)); } Value::Null } "hearing" => json!(m.hearing()), "error" => json!(m.error()), "waiting" => store::read_all(&root)["approvals"].clone(),
            "answer" => { store::answer(&root, &s(0), &s(1), &s(2))?; m.answered(&s(0))?; Value::Null } "named" => json!(named(v(0).as_array().unwrap(), &s(1)).map(|p| p["name"].clone())),
            "waLook" => { wa.look(yes(&v(0))); Value::Null } "waNames" => json!(wa.names()), "waNotes" => json!(wa.notes()?), "waFinished" => json!(wa.finished(n(0))), "waDrop" => { wa.drop(&s(0)); Value::Null } "phone" => json!(phone(&s(0))), "digits" => json!(digits(&s(0))), "link" => json!(link(&s(0), &s(1))), x => return Err(format!("Unknown: {x}")),
        }))();
        println!("{}", match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) });
    }
}
