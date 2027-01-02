//! Reads and answers the plain files in the Everything Claude folder.
use serde_json::{json, Value};
use std::{fs, io::Write, path::Path, sync::{Mutex, MutexGuard}};

pub const STAGES: [&str; 6] = ["heard", "planned", "working", "qa", "waiting", "done"];
const DIRS: [&str; 10] = ["memory", "projects", "meetings", "tasks", "decisions", "approvals/waiting", "approvals/answered", "skills", "models", "log"];

pub fn now() -> String { chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true) }
pub fn ok_id(s: &str) -> bool { !s.is_empty() && s.len() <= 81 && s.as_bytes()[0].is_ascii_alphanumeric() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') }
pub fn ensure(root: &Path) -> std::io::Result<()> { DIRS.iter().try_for_each(|d| fs::create_dir_all(root.join(d))) }
pub fn load(f: &Path) -> Option<Value> { serde_json::from_str(fs::read_to_string(f).ok()?.trim_start_matches('\u{feff}')).ok() }
pub fn text<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }

fn read_dir(dir: &Path, bad: &mut Vec<String>) -> Vec<Value> {
    let mut out = vec![];
    let mut l: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect(); l.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    for e in l {
        let n = e.file_name().to_string_lossy().into_owned();
        let Some(stem) = n.strip_suffix(".json") else { continue };
        match load(&e.path()) { Some(v) if ok_id(stem) && text(&v, "id") == stem => out.push(v), _ => bad.push(n) }
    }
    out.sort_by(|a, b| text(b, "updated").cmp(text(a, "updated")));
    out
}
pub fn read_all(root: &Path) -> Value {
    let mut bad = vec![];
    let mut tasks = read_dir(&root.join("tasks"), &mut bad);
    for t in &mut tasks { if !STAGES.contains(&text(t, "stage")) && text(t, "stage") != "stopped" { bad.push(format!("{}.json", text(t, "id"))); t["stage"] = json!("heard"); } }
    let mut approvals = read_dir(&root.join("approvals/waiting"), &mut bad);
    approvals.sort_by(|a, b| (a["urgent"] != json!(true)).cmp(&(b["urgent"] != json!(true))).then_with(|| text(a, "updated").cmp(text(b, "updated")))); // urgent first, then the oldest
    let decisions = read_dir(&root.join("decisions"), &mut bad);
    let h = root.join("health.json");
    let health = match load(&h) { Some(v) => v["jobs"].as_array().cloned().unwrap_or_default(), None => { if h.exists() { bad.push("health.json".into()); } vec![] } };
    json!({ "stages": STAGES, "tasks": tasks, "approvals": approvals, "decisions": decisions, "health": health, "bad": bad })
}
/// Held for a moment while a waiting card is answered, closed or rewritten, so these never cross.
pub fn hold() -> MutexGuard<'static, ()> { static ONE: Mutex<()> = Mutex::new(()); ONE.lock().unwrap_or_else(|e| e.into_inner()) }
/// Only records the answer. The step that sends, commits or pushes reads it later.
pub fn answer(root: &Path, id: &str, choice: &str, note: &str) -> Result<(), String> { answer_seen(root, id, choice, note, "") }
/// seen: when the card was written that the person read. An Approve never counts for a card that was rewritten since. Empty: the page doesn’t know.
pub fn answer_seen(root: &Path, id: &str, choice: &str, note: &str, seen: &str) -> Result<(), String> {
    if !ok_id(id) || !["approve", "change", "no"].contains(&choice) { return Err("Not a valid answer".into()); }
    let note: String = note.trim().chars().take(2000).collect();
    if choice == "change" && note.is_empty() { return Err("Say what to change".into()); }
    let from = root.join("approvals/waiting").join(format!("{id}.json"));
    let to = root.join("approvals/answered").join(format!("{id}.json"));
    let _one = hold(); if !from.exists() { return Err("This was already answered".into()); }
    let mut v = load(&from).ok_or("That file can’t be read")?; if choice == "approve" && !seen.is_empty() && text(&v, "updated") != seen { return Err("It changed while you were reading. Look at it again first.".into()); }
    v["answer"] = json!(choice); v["note"] = json!(note); v["answeredAt"] = json!(now());
    fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&to).map_err(|_| "Already answered")?;
    f.write_all(serde_json::to_string_pretty(&v).unwrap().as_bytes()).map_err(|e| e.to_string())?;
    fs::remove_file(from).map_err(|e| e.to_string())
}
/// Why you said no to a code job or an idea, added afterwards. Only the note changes: nothing is answered again and nothing starts.
pub fn reason(root: &Path, id: &str, note: &str) -> Result<(), String> {
    if !ok_id(id) { return Err("Not a valid answer".into()); }
    let note: String = note.trim().chars().take(2000).collect(); if note.is_empty() { return Err("Say why".into()); }
    let f = root.join("approvals/answered").join(format!("{id}.json"));
    let _one = hold(); let mut v = load(&f).ok_or("That answer isn’t there any more")?;
    if v["answer"] != "no" || !(v["kind"] == "Code" || v["idea"].is_object()) { return Err("A reason only goes with a No to a job or an idea".into()); }
    v["note"] = json!(note); crate::sys::write_json(&f, &v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_rules() {
        let r = std::env::temp_dir().join(format!("lb-{}", std::process::id())); let _ = fs::remove_dir_all(&r); ensure(&r).unwrap();
        let w = |p: &str, s: &str| fs::write(r.join(p), s).unwrap();
        w("tasks/a.json", r#"{"id":"a","stage":"working"}"#); w("tasks/b.json", "{half"); w("tasks/c.json", r#"{"id":"x"}"#); w("tasks/d.json", r#"{"id":"d","stage":"odd"}"#);
        w("approvals/waiting/one.json", r#"{"id":"one"}"#); w("approvals/waiting/two.json", r#"{"id":"two","urgent":true}"#);
        let s = read_all(&r); assert_eq!(s["tasks"].as_array().unwrap().len(), 2); assert_eq!(s["bad"].as_array().unwrap().len(), 3); assert_eq!(s["approvals"][0]["id"], "two");
        answer(&r, "one", "approve", "").unwrap(); assert_eq!(load(&r.join("approvals/answered/one.json")).unwrap()["answer"], "approve");
        assert!(answer(&r, "../two", "approve", "").is_err()); assert!(answer(&r, "two", "change", " ").is_err()); assert!(answer(&r, "one", "no", "").is_err()); assert!(answer(&r, "two", "delete", "").is_err());
        assert_eq!(read_all(&r)["approvals"].as_array().unwrap().len(), 1); let _ = fs::remove_dir_all(&r);
    }
    #[test]
    fn a_reason_only_goes_with_a_no() {
        let r = std::env::temp_dir().join(format!("lb-why-{}", std::process::id())); let _ = fs::remove_dir_all(&r); ensure(&r).unwrap();
        for (id, more) in [("job", r#""kind":"Code""#), ("idea-x", r#""kind":"Improver’s idea","idea":{"who":"improver"}"#), ("paper", r#""kind":"Invoice""#), ("yes", r#""kind":"Code""#), ("change", r#""kind":"Code""#), ("open", r#""kind":"Code""#)] { fs::write(r.join(format!("approvals/waiting/{id}.json")), format!(r#"{{"id":"{id}",{more}}}"#)).unwrap(); }
        for (id, c, n) in [("job", "no", ""), ("idea-x", "no", ""), ("paper", "no", "typed"), ("yes", "approve", ""), ("change", "change", "red")] { answer(&r, id, c, n).unwrap(); }
        let get = |id: &str| load(&r.join(format!("approvals/answered/{id}.json"))).unwrap(); let mut was = get("job");
        reason(&r, "job", "  Looks wrong ").unwrap(); reason(&r, "idea-x", "Not needed").unwrap(); was["note"] = json!("Looks wrong"); assert_eq!(get("job"), was); assert_eq!(get("idea-x")["note"], "Not needed");
        for id in ["paper", "yes", "change", "open", "nobody", "../answered/job", ""] { assert!(reason(&r, id, "x").is_err(), "{id}"); } assert!(reason(&r, "job", " \n").is_err());
        assert_eq!(get("job"), was); assert_eq!(get("paper")["note"], "typed"); assert_eq!(get("yes")["note"], ""); assert_eq!(get("change")["note"], "red"); assert!(!r.join("approvals/answered/open.json").exists());
        reason(&r, "job", &"é".repeat(2500)).unwrap(); assert_eq!(text(&get("job"), "note").chars().count(), 2000); assert_eq!(read_all(&r)["approvals"].as_array().unwrap().len(), 1); let _ = fs::remove_dir_all(&r);
    }
}
