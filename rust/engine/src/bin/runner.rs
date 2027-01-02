//! For the tests: the app's own runner tests drive the Rust runner through small files. See rust/test/runner.js.
use engine::{online::{Github, Online}, runner::Runner, store::text, sys::{millis, Res}};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering::SeqCst}, thread::sleep, time::Duration};

static N: AtomicU64 = AtomicU64::new(0);
fn put(f: &Path, v: &Value) { let t = f.with_extension("tmp"); fs::write(&t, v.to_string()).unwrap(); fs::rename(t, f).unwrap(); }

/// The test on the other side. It answers what GitHub would say, and is told when a named moment is reached.
#[derive(Clone)]
struct Js(PathBuf);
impl Js {
    fn ask(&self, what: &str, a: Value) -> Value {
        let n = format!("{}-{}", millis(), N.fetch_add(1, SeqCst));
        put(&self.0.join("ask").join(format!("{n}.json")), &json!({ "what": what, "a": a }));
        let f = self.0.join("reply").join(format!("{n}.json"));
        loop {
            if let Some(v) = fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok()) { return v; }
            sleep(Duration::from_millis(3));
        }
    }
}
impl Online for Js {
    fn repo(&self, u: &str) -> String { self.ask("repo", json!([u])).as_str().unwrap_or("").into() }
    fn site(&self, r: &str) -> String { self.ask("site", json!([r])).as_str().unwrap_or("").into() }
    fn checks(&self, r: &str, s: &str) -> Res<Vec<Value>> { let v = self.ask("checks", json!([r, s])); if v["off"] == json!(true) { return Err("error connecting to api.github.com".into()); } Ok(v.as_array().cloned().unwrap_or_default()) }
}

fn main() {
    engine::browser::offer();
    let a: Vec<String> = std::env::args().collect();
    let js = Js(PathBuf::from(&a[2]));
    let online: Box<dyn Online> = if a[4] == "js" { Box::new(js.clone()) } else { Box::new(Github) };
    let r = Runner::new(Path::new(&a[1]), online, Duration::from_millis(a[3].parse().unwrap()), || {});
    if a[4] == "js" {
        let (x, y) = (js.clone(), js.clone());
        let _ = r.0.over.set(Box::new(move |t| { x.ask("over", json!([t])); }));
        let _ = r.0.pause.set(Box::new(move |(n, t)| { y.ask("moment", json!([n, t])); }));
    }
    let mut seen = HashSet::new();
    loop {
        let mut l: Vec<_> = fs::read_dir(js.0.join("in")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && !seen.contains(p)).collect();
        l.sort();
        for f in l {
            let Some(q) = fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) else { continue };
            seen.insert(f.clone());
            let out = js.0.join("out").join(f.file_name().unwrap());
            let id = text(&q, "id").to_string();
            let v = match text(&q, "do") {
                "create" => match r.create_as(text(&q, "project"), text(&q, "folder"), text(&q, "text"), q["from"].clone(), text(&q, "start"), q["twice"] == json!(true)) { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) },
                "answered" => { let rest = r.begin(&id); put(&out.with_extension("begun"), &json!(true)); std::thread::spawn(move || { if let Some(f) = rest { f(); } put(&out, &json!({ "v": null })); }); continue }
                "recover" => { r.recover(); json!({}) }
                "next" => { r.next(); json!({}) }
                "stop" => json!({ "v": r.stop(&id) }),
                "stopBoth" => { r.stop(&id); r.stop_all(); json!({}) }
                "stopAll" => { r.stop_all(); json!({}) }
                "carryOn" => json!({ "v": r.carry_on(&id) }),
                "reopen" => match r.reopen(&id) { Ok(()) => json!({ "v": true }), Err(e) => json!({ "e": e }) },
                "undo" => match r.undo_done(&id) { Ok(()) => json!({ "v": true }), Err(e) => json!({ "e": e }) },
                "rise" => { r.rise(); json!({}) }
                "learn" => { r.learn(); json!({}) }
                "forget" => match r.forget(&id) { Ok(()) => json!({ "v": true }), Err(e) => json!({ "e": e }) },
                "already" => { r.already(); json!({}) }
                "add" => json!({ "v": r.add(&id, text(&q, "text")) }),
                "live" => json!({ "v": r.running() }),
                x => json!({ "e": format!("Unknown: {x}") }),
            };
            put(&out, &v);
        }
        sleep(Duration::from_millis(3));
    }
}
