//! For rust/test/core.js: the whole engine with a stand-in for Claude Code and for the window, one step per line of input.
use engine::{ask::Say, core::{Core, Hooks}, store, todo};
use serde_json::{json, Value};
use std::{fs, io::{stdin, BufRead, Write}, path::{Path, PathBuf}, sync::{Arc, Mutex}, thread::sleep, time::{Duration, Instant}};
#[derive(Default)]
struct Window(Mutex<Vec<Value>>);
impl Hooks for Window { fn show(&self, w: &str) { self.0.lock().unwrap().push(json!(["show", w])); } fn close(&self, w: &str) { self.0.lock().unwrap().push(json!(["close", w])); } fn widgets(&self) -> Vec<String> { vec!["Board".into(), "Usage".into()] } fn open(&self, v: &Value) -> Result<(), String> { self.0.lock().unwrap().push(json!(["open", v])); Ok(()) } }
fn main() {
    let a: Vec<PathBuf> = std::env::args().skip(1).map(PathBuf::from).collect(); let (root, rpc) = (a[0].clone(), a[1].clone()); let win: Arc<Window> = Default::default(); let make = |w: &Arc<Window>| { let c = Core::new(&root, w.clone(), Path::new("app"), Path::new("log.txt")); c.start().unwrap(); c.look(); c }; let mut c = make(&win);
    let count = || fs::read_dir(rpc.join("saw")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".json")).count(); let until = |f: &dyn Fn() -> bool| { let t = Instant::now(); while !f() { if t.elapsed() > Duration::from_secs(20) { return; } sleep(Duration::from_millis(4)); } };
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); let v = |i: usize| q["a"][i].clone(); let s = |i: usize| q["a"][i].as_str().unwrap_or("").to_string(); let f = q["f"].as_str().unwrap();
        let idle = |c: &Core| until(&|| !c.channels().busy() && c.papers().hearing().iter().all(|h| h["failed"] == true) && c.outbox().busy() == 0); let say = |i: usize, o: usize| Say { q: s(i), spoken: q["a"][o]["spoken"] == true, from: String::new(), files: q["a"][o]["files"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
        let r: Result<Value, String> = (|| Ok(match f {
            "say" => { fs::write(rpc.join("say.json"), v(0).to_string()).unwrap(); Value::Null } "file" => { let p = root.join(s(0)); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s(1)).unwrap(); Value::Null } "let" => { fs::write(rpc.join(s(0)), "").unwrap(); idle(&c); Value::Null } "nap" => { sleep(Duration::from_millis(v(0).as_u64().unwrap())); Value::Null }
            "ask" => { let ok = c.channels().ask(&s(0), say(1, 2), None); idle(&c); json!(ok) } "begin" => { let n = count(); let ok = c.channels().ask(&s(0), say(1, 2), None); until(&|| count() > n); sleep(Duration::from_millis(250)); json!(ok) } "queue" => { let ok = c.channels().ask(&s(0), say(1, 2), None); sleep(Duration::from_millis(60)); json!(ok) }
            "stop" => { c.channels().get(&s(0)).unwrap().ask.stop(v(1) == true); idle(&c); Value::Null } "drop" => { c.channels().get(&s(0)).unwrap().ask.drop(v(1).as_u64().unwrap() as usize, ""); Value::Null } "clear" => { c.channels().get(&s(0)).unwrap().ask.clear(); idle(&c); Value::Null } "seen" => { c.channels().seen(&s(0)); Value::Null }
            "call" => { c.channels().main().ask.call(&v(0)); Value::Null } "log" => { c.channels().main().ask.log(&s(0), &s(1)); Value::Null } "said" => json!(c.channels().get(&s(0)).unwrap().ask.said(60)), "turns" => { let x = &c.channels().main().ask; let mut k = x.kept(); k["turns"] = v(0); x.keep(&k)?; Value::Null }
            "view" => json!(c.channels().view(|_| 0)), "state" => { c.look(); c.state() } "saw" => json!(std::mem::take(&mut *win.0.lock().unwrap())), "make" => json!(c.channels().make(&s(0))?.id), "todo" => todo::act(&c, &v(0)), "answer" => { let r = c.answer(&s(0), &s(1), &s(2)); idle(&c); r } "detail" => json!(c.detail(&s(0))),
            "task" => c.task(&s(0), &s(1), &s(2)), "amend" => json!(c.amend(&s(0), &s(1))?), "stopTask" => c.stop_task(&s(0)), "carryOn" => c.carry_on(&s(0)), "create" => { let r = c.create(&s(0), &s(1)); c.look(); r } "ready" => c.ready(&s(0)), "unfinished" => c.unfinished(&s(0)), "bring" => c.bring(&s(0), &s(1), &s(2)),
            "demo" => { let d = v(0).as_str().map(PathBuf::from); if let Some(d) = &d { store::ensure(d).unwrap(); } c.set_demo(d); Value::Null } "jobs" => { let ids: Vec<String> = c.runner().ids(); until(&|| ids.iter().all(|i| c.runner().read(i).map_or(true, |t| ["stopped", "waiting", "done"].contains(&t["stage"].as_str().unwrap_or("")) || c.runner().is_live(i)))); Value::Null } "quiet" => { until(&|| c.runner().ids().iter().filter(|i| c.runner().is_live(i)).count() < 3); Value::Null }
            "again" => { c.stop(); idle(&c); c = make(&win); Value::Null } f => return Err(format!("Unknown: {f}")),
        }))();
        println!("{}", match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }); std::io::stdout().flush().unwrap();
    }
    c.stop(); sleep(Duration::from_millis(200));
}
