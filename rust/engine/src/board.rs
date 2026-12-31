//! What is on the screen besides Claude: the pipeline while anything moves, and Your yes while something needs you.
//! Memory remembers what was seen and what you closed.
use crate::{clients::{list, yes}, store::text, sys::cut};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub const BUSY: [&str; 4] = ["heard", "planned", "working", "qa"];
fn after(stage: &str) -> i64 { match stage { "done" => 45_000, "stopped" => 600_000, _ => 0 } }
struct Agent { id: String, project: String, step: String, at: i64 }
#[derive(Default)]
pub struct Memory { ends: HashMap<String, i64>, lanes: HashMap<String, String>, agents: Vec<Agent>, order: HashMap<String, usize>, closed: HashMap<String, HashSet<String>> }
/// Widgets you closed may come back.
impl Memory { pub fn open_again(&mut self) { self.closed.clear(); } }
pub fn parsed(t: &str) -> Option<i64> { chrono::DateTime::parse_from_rfc3339(t).ok().map(|t| t.timestamp_millis()) }
fn bot(id: &str, project: &str, lane: &str, state: &str, step: &str, job: bool, stopped: bool) -> Value { json!({ "id": id, "project": project, "lane": lane, "state": state, "step": cut(step, 160), "job": job, "cut": stopped }) }

/// One bot per job, in the lane it is in now. Agents you run yourself walk along with them.
pub fn pipeline(s: &Value, mem: &mut Memory, now: i64) -> Vec<Value> {
    let mut out = vec![]; let (tasks, approvals) = (list(s, "tasks"), list(s, "approvals"));
    for t in tasks.iter().rev().filter(|x| yes(&x["runner"]) || yes(&s["demo"])) {
        let (id, stage, project, step) = (text(t, "id"), text(t, "stage"), text(t, "project"), text(t, "step"));
        if BUSY.contains(&stage) || stage == "waiting" { mem.ends.insert(id.into(), 0); mem.lanes.insert(id.into(), stage.into()); out.push(bot(id, project, stage, if stage == "waiting" && approvals.iter().any(|a| a["id"] == t["id"]) { "waiting" } else { "busy" }, step, true, false)); continue; }
        let lane = mem.lanes.get(id).cloned().unwrap_or_else(|| "working".into());
        if stage == "stopped" && t["cut"] == json!(true) { if parsed(text(t, "updated")).is_some_and(|u| now - u < 86_400_000) { out.push(bot(id, project, &lane, "stopped", step, true, true)); } continue; } // cut off by closing: it can still carry on
        let Some(end) = mem.ends.get_mut(id) else { continue }; if *end == 0 { *end = now; } // finished before Tokenling started: old news
        if now - *end < after(stage) { out.push(bot(id, project, if stage == "done" { "done" } else { &lane }, stage, step, true, false)); }
    }
    let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() };
    for h in list(s, "hearing") { let (failed, step) = (yes(&h["failed"]), text(h, "step")); out.push(bot(text(h, "id"), text(h, "title"), &or(text(h, "lane"), "heard"), if failed { "stopped" } else { "busy" }, &if !step.is_empty() { step.into() } else if failed { format!("Couldn’t read it: {}", text(h, "why")) } else { "Reading the meeting".into() }, false, false)); }
    for a in approvals { if !tasks.iter().any(|t| t["id"] == a["id"]) { out.push(bot(text(a, "id"), &or(text(a, "project"), "No project yet"), "waiting", "waiting", text(a, "title"), false, false)); } }
    for c in list(s, "chats") { let id = text(c, "id"); match text(c, "state") { "working" => { let (project, step) = (text(c, "project").to_string(), text(c, "step").to_string()); if let Some(a) = mem.agents.iter_mut().find(|a| a.id == id) { a.project = project; a.step = step; a.at = now; } else { mem.agents.push(Agent { id: id.into(), project, step, at: now }); } } "waiting" => mem.agents.retain(|a| a.id != id), _ => {} } }
    for n in list(s, "needs") { mem.agents.retain(|a| n["id"] != a.id); out.push(bot(text(n, "id"), text(n, "project"), "waiting", "waiting", text(n, "title"), false, false)); }
    mem.agents.retain(|a| now - a.at < 20_000); for a in &mem.agents { let on = a.at == now; out.push(bot(&a.id, &a.project, if on { "working" } else { "done" }, if on { "busy" } else { "done" }, &a.step, false, false)); }
    for b in &out { let n = mem.order.len(); mem.order.entry(text(b, "id").into()).or_insert(n); } out.sort_by_key(|b| mem.order[text(b, "id")]); out // bots keep their place
}
fn yes_ids(s: &Value) -> Vec<String> { list(s, "approvals").iter().chain(list(s, "needs")).map(|x| text(x, "id").into()).collect() }
/// A widget you closed stays closed until something new turns up in it.
pub fn wanted(s: &Value, mem: &mut Memory, pipe: &[Value]) -> Vec<&'static str> {
    let mut keep = |key: &'static str, ids: Vec<String>| { if mem.closed.get(key).is_some_and(|c| ids.iter().any(|i| !c.contains(i))) { mem.closed.remove(key); } (!ids.is_empty() && !mem.closed.contains_key(key)).then_some(key) };
    [keep("pipe", pipe.iter().filter(|b| yes(&b["job"]) || b["state"] != "waiting").map(|b| text(b, "id").into()).collect()), // an agent that only waits for you is on Your yes already
        keep("yes", yes_ids(s))].into_iter().flatten().collect()
}
pub fn close(s: &Value, mem: &mut Memory, pipe: &[Value], key: &str) { mem.closed.insert(key.into(), if key == "pipe" { pipe.iter().map(|b| text(b, "id").into()).collect() } else { yes_ids(s).into_iter().collect() }); }
