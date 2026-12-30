//! The project cards: which folders, what git says, and the Claude Code chats open in them.
use crate::store::{load, text};
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, process::Command, time::{Duration, SystemTime, UNIX_EPOCH}};

pub fn home() -> PathBuf { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default() }
pub fn base(p: &str) -> String { p.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or("").to_string() }
/// The first four entries of projects.json. The Electron app writes the first version of that file.
pub fn list(root: &Path) -> Vec<Value> { match load(&root.join("projects/projects.json")) { Some(Value::Array(l)) => l.into_iter().filter(|p| p["id"].is_string() && p["folders"].is_array()).take(4).collect(), _ => vec![] } }
pub fn quiet(c: &mut Command) -> &mut Command { #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } c }
fn git(dir: &str, args: &[&str]) -> Result<String, String> {
    let o = quiet(Command::new("git").args(["-c", &format!("safe.directory={}", dir.replace('\\', "/")), "-C", dir]).args(args)).output().map_err(|_| "git wasn’t found".to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim_end().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("git said no").to_string()) }
}
pub fn info(dir: &str) -> Value {
    let p = Path::new(dir); let mut o = json!({ "dir": dir, "name": base(dir) });
    if !p.is_dir() { o["missing"] = json!(true); return o; }
    if !p.join(".git").exists() { o["nogit"] = json!(true); return o; }
    match git(dir, &["status", "--porcelain", "--branch"]) {
        Err(e) => o["error"] = json!(e),
        Ok(s) => {
            let mut l = s.lines(); let b = l.next().unwrap_or("").trim_start_matches("## ").trim_start_matches("No commits yet on ");
            o["branch"] = json!(b.split("...").next()); o["changes"] = json!(l.count());
            if let Ok(g) = git(dir, &["log", "-1", "--format=%cI%n%s"]) { let mut g = g.lines(); o["when"] = json!(g.next()); o["last"] = json!(g.next()); }
        }
    }
    o
}

fn words(s: &str) -> String {
    let mut out = String::new(); let mut rest = s;
    while let Some(i) = rest.find('<') { // drop the tagged notes Claude Code adds around a message
        out.push_str(&rest[..i]); let t = &rest[i + 1..]; let name: String = t.chars().take_while(|c| c.is_alphanumeric() || *c == '-').collect();
        match (!name.is_empty()).then(|| t.find(&format!("</{name}>")).map(|e| e + name.len() + 3)).flatten() { Some(e) => { out.push(' '); rest = &t[e..]; } None => { out.push('<'); rest = t; } }
    }
    out.push_str(rest); out.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }
fn tool(t: &Value) -> String {
    let i = &t["input"]; let n = text(t, "name");
    let v = match n { "Read" => "Reading", "Edit" | "MultiEdit" => "Editing", "Write" => "Writing", "Grep" => "Searching", "Glob" => "Looking for files", "Bash" | "PowerShell" => "Running", "WebSearch" => "Searching the web", "WebFetch" => "Reading a page", "Task" | "Agent" => "Asking a helper", "TodoWrite" => "Planning", _ => "Using" };
    let f = [text(i, "file_path"), text(i, "path")].into_iter().find(|x| !x.is_empty());
    let w = match f { Some(f) => base(f), None => [text(i, "description"), text(i, "pattern"), if v == "Using" { n } else { "" }].into_iter().find(|x| !x.is_empty()).unwrap_or("").into() };
    cut(format!("{v} {w}").trim(), 90)
}
fn chat(f: &Path, size: u64, at: u64) -> Option<Value> {
    let mut h = fs::File::open(f).ok()?; h.seek(SeekFrom::Start(size.saturating_sub(262_144))).ok()?; let mut b = vec![]; h.read_to_end(&mut b).ok()?;
    let (mut title, mut ask, mut step, mut cwd, mut state, mut done) = (String::new(), String::new(), String::new(), String::new(), "working", false);
    for l in String::from_utf8_lossy(&b).lines().rev() {
        let Ok(e) = serde_json::from_str::<Value>(l) else { continue };
        if e["isSidechain"] == json!(true) { return None; }
        if cwd.is_empty() { cwd = text(&e, "cwd").into(); }
        if title.is_empty() { title = words([text(&e, "customTitle"), text(&e, "aiTitle")].into_iter().find(|x| !x.is_empty()).unwrap_or("")); }
        let c = match &e["message"]["content"] { Value::Array(a) => a.clone(), Value::String(s) => vec![json!({ "type": "text", "text": s })], _ => continue };
        let (kind, use_) = (text(&e, "type"), c.iter().find(|x| x["type"] == "tool_use")); let say = c.iter().find(|x| x["type"] == "text" && !words(text(x, "text")).is_empty());
        if !done && (kind == "assistant" || kind == "user") { done = true; if kind == "assistant" { if let Some(u) = use_ { step = tool(u); } else if let Some(s) = say { step = cut(&words(text(s, "text")), 140); if e["message"]["stop_reason"] != "tool_use" { state = "waiting"; } } } }
        if step.is_empty() && kind == "assistant" { if let Some(u) = use_ { step = tool(u); } }
        if ask.is_empty() && kind == "user" && e["isMeta"] != json!(true) { if let Some(s) = say { ask = cut(&words(text(s, "text")), 90); } }
        if !title.is_empty() && !ask.is_empty() && !step.is_empty() && !cwd.is_empty() { break; }
    }
    if title.is_empty() { title = if ask.is_empty() { "Claude Code chat".into() } else { ask.clone() }; }
    Some(json!({ "id": f.file_stem()?.to_string_lossy(), "at": at, "title": cut(&title, 90), "ask": ask, "step": step, "cwd": cwd, "state": state }))
}
pub type Seen = HashMap<PathBuf, (u64, Option<Value>)>;
pub fn chats(seen: &mut Seen) -> Vec<Value> {
    let now = SystemTime::now(); let mut out = vec![];
    for d in fs::read_dir(home().join(".claude/projects")).into_iter().flatten().flatten() {
        if !d.file_type().map(|t| t.is_dir()).unwrap_or(false) { continue; } // skips the linked copies of old chat folders
        for f in fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let (p, n) = (f.path(), f.file_name().to_string_lossy().into_owned()); if !n.ends_with(".jsonl") || n.starts_with("agent-") { continue; }
            let Ok(m) = f.metadata() else { continue }; let Ok(t) = m.modified() else { continue }; let age = now.duration_since(t).unwrap_or_default();
            if age > Duration::from_secs(7200) { seen.remove(&p); continue; }
            let at = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
            if seen.get(&p).map(|s| s.0) != Some(m.len()) { let c = chat(&p, m.len(), at); seen.insert(p.clone(), (m.len(), c)); }
            if let Some((_, Some(c))) = seen.get(&p) { let mut c = c.clone(); if c["state"] == "working" && age > Duration::from_secs(360) { c["state"] = json!("quiet"); } out.push(c); }
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c["at"].as_u64())); out
}
fn norm(p: &str) -> String { p.replace('\\', "/").to_lowercase().trim_end_matches('/').to_string() }
pub fn inside(cwd: &str, dir: &str) -> bool { let real = |p: &str| fs::canonicalize(p).map(|x| x.to_string_lossy().trim_start_matches(r"\\?\").to_string()).unwrap_or_else(|_| p.to_string()); let (a, b) = (norm(&real(cwd)), norm(&real(dir))); !b.is_empty() && (a == b || a.starts_with(&format!("{b}/"))) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_and_words() {
        assert!(inside(r"C:\Code\Shop\src", r"c:\code\shop\")); assert!(!inside(r"C:\x\shop2", r"C:\x\shop"));
        assert_eq!(words("<system-note>hidden</system-note> Fix  a < b now"), "Fix a < b now"); assert_eq!(base(r"C:\a\My App\"), "My App");
        assert_eq!(tool(&json!({ "name": "Edit", "input": { "file_path": r"C:\x\search.dart" } })), "Editing search.dart");
    }
}
