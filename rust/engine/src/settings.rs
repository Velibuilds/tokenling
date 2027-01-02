//! Your choices, in settings.json in your own Tokening folder.
use crate::{store::load, sys::{run, write_json, Res}};
use serde_json::{Map, Value};
use std::{path::Path, process::Command, time::Duration};

pub fn read(root: &Path) -> Map<String, Value> { match load(&root.join("settings.json")) { Some(Value::Object(o)) => o, _ => Map::new() } }
/// `None` takes a choice out again. A file that can't be read is never written over.
pub fn write(root: &Path, o: &[(&str, Option<Value>)]) -> Res<Map<String, Value>> {
    let f = root.join("settings.json");
    let mut n = if f.exists() { match load(&f) { Some(Value::Object(m)) => m, _ => return Err("settings.json can’t be read. Fix it or delete it".into()) } } else { Map::new() };
    for (k, v) in o { match v { Some(v) => { n.insert((*k).into(), v.clone()); } None => { n.shift_remove(*k); } } }
    write_json(&f, &Value::Object(n.clone()))?; Ok(n)
}
/// What this computer carries well: an agent for every two processors, and never fewer than four.
pub fn fits() -> usize { (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8) / 2).max(4) }
/// How many agents work at the same time. 0 in settings.json means no limit.
pub fn at_once(root: &Path) -> usize { let own = std::env::var("TOKENLING_AT_ONCE").ok().and_then(|s| s.parse().ok()); match own.or_else(|| read(root).get("atOnce").and_then(|v| v.as_u64())) { Some(0) => usize::MAX, Some(n) => n as usize, None => fits() } }
/// The apps connected to your Claude, by the names Claude Code gives them. Only names come back.
pub fn names(out: &str) -> Vec<String> {
    out.lines().filter_map(|l| { let l = l.trim(); if !l.starts_with("claude.ai ") { return None; } let (n, rest) = l.split_once(':')?; (n.len() > 10 && (rest.contains("✔ Connected") || rest.contains("✓ Connected"))).then(|| n.to_string()) }).collect()
}
pub fn apps(cmd: &[String]) -> Vec<String> { let Some((exe, pre)) = cmd.split_first() else { return vec![] }; run(Command::new(exe).args(pre).args(["mcp", "list"]), Duration::from_secs(60)).map(|o| names(&o.out)).unwrap_or_default() }
