//! For rust/test/reels.js: one step per line of input. What Claude answers to each question is given along with the step.
use engine::{film, reels};
use serde_json::{json, Value};
use std::{fs, io::{stdin, BufRead}, path::PathBuf, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Mutex}, time::Instant};
fn main() {
    for l in stdin().lock().lines().map_while(Result::ok) {
        let q: Value = serde_json::from_str(&l).expect("one JSON object per line"); let s = |k: &str| q[k].as_str().unwrap_or("").to_string(); let (out, n, asked, steps, from) = (PathBuf::from(s("out")), AtomicUsize::new(0), Mutex::new(vec![]), Mutex::new(vec![]), Instant::now());
        let kit = Some(PathBuf::from(s("kit"))).filter(|k| !k.as_os_str().is_empty()); let kit = kit.as_deref(); let think = |p: String| { let looked = p.lines().filter_map(|l| l.trim().strip_prefix("pictures with their times: ")).map(|f| json!({ "file": f, "bytes": fs::metadata(f).map_or(0, |m| m.len()) })).collect::<Vec<_>>(); if !s("keep").is_empty() { for (i, x) in looked.iter().enumerate() { let _ = fs::copy(x["file"].as_str().unwrap(), format!("{}-{i}.jpg", s("keep"))); } } asked.lock().unwrap().push(json!({ "prompt": p, "looked": looked })); let a = &q["answers"][n.fetch_add(1, SeqCst)]; match a { Value::String(s) if s == "!" => Err("No plan left".into()), Value::String(s) => Ok(s.clone()), v => Ok(format!("Here you go:\n```json\n{v}\n```")) } };
        let step = |x: &str| { let mut l = steps.lock().unwrap(); if l.last().is_none_or(|y| y != x) { l.push(x.to_string()); } };
        let r: Result<Value, String> = match s("do").as_str() {
            "formats" => Ok(json!(film::formats(kit))), "check" => Ok(json!(film::check_reels(kit))), "plan" => film::storyboard_in(kit, &s("format"), &s("lang"), &q["topic"], &q["account"], &s("words"), q.get("earlier").filter(|e| e.is_object()), &think), "cut" => reels::make_in(kit, &s("format"), &PathBuf::from(s("footage")), &s("words"), &think, &out, &step).map(|l| json!(l)),
            "sheet" => film::sheet(kit, &q["board"], &out, &step).map(|f| json!(f)), "stretch" => film::stretch(kit.unwrap(), &q["board"], q["from"].as_f64().unwrap(), q["to"].as_f64().unwrap(), &out, &step),
            "reels" => reels::make(&PathBuf::from(s("footage")), &s("words"), &think, &out, &step).map(|l| json!(l)), "measure" => fs::read(s("file")).map_err(|e| e.to_string()).and_then(|b| reels::measure(&b)),
            "board" => film::storyboard(&q["topic"], &q["account"], &s("words"), &think), "approve" => { let mut b = q["board"].clone(); film::approve(&mut b); Ok(b) } "film" => film::film(&q["board"], &out, &out, &step), "dropped" => Ok(film::dropped(&q["board"], &out)), "watch" => film::watch(&q["board"], &out, &step, &|| from.elapsed().as_secs() > 60), x => Err(format!("Unknown: {x}")),
        };
        let mut o = match r { Ok(v) => json!({ "v": v }), Err(e) => json!({ "e": e }) }; o["steps"] = json!(*steps.lock().unwrap()); o["asked"] = json!(*asked.lock().unwrap()); o["ms"] = json!(from.elapsed().as_millis() as u64); println!("{o}");
    }
}
