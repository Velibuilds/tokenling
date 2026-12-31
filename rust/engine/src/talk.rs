//! One Claude Code chat as a conversation: what you wrote, what Claude answered, and the work in between. The file is only read, and after the first time only what is new in it.
use crate::{board::parsed, clients::{list, yes}, history::clean, projects::{git, tool_text}, store::text, sys::{cut, es, Res}};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::HashMap, fs, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::{LazyLock, Mutex}, time::{Duration, Instant}};

// shortcut: a chat file can be hundreds of megabytes, so only its end is shown. The rest is under History.
const REACH: u64 = 12 << 20;
const TURNS: usize = 40;
const STEPS: usize = 200;
const LINES: usize = 600;
struct Turn { id: String, at: i64, text: String, pics: usize, parts: Vec<Value>, keys: Vec<String>, tok: HashMap<String, u64>, now: String, more: bool, from: u64, size: usize }
struct Open { id: String, f: PathBuf, off: u64, more: bool, cwd: String, branch: String, mode: String, model: String, context: u64, plan: Vec<Value>, ticks: bool, turns: Vec<Turn> }
static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static WAS: Mutex<Option<(String, Instant, Value)>> = Mutex::new(None);

fn kind(n: &str) -> &'static str { match n { "Bash" | "PowerShell" => "ran", "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => "edited", "Read" => "read", "Grep" | "Glob" | "WebSearch" | "WebFetch" => "looked", "Task" | "Agent" => "asked", _ => "used" } }
fn blocks(c: &Value) -> Vec<Value> { match c { Value::String(s) => vec![json!({ "type": "text", "text": s })], Value::Array(l) => l.iter().filter(|x| !x.is_null()).cloned().collect(), _ => vec![] } }
fn is_pic(x: &Value) -> bool { x["type"] == "image" && x["source"]["type"] == "base64" && ["image/png", "image/jpeg", "image/gif", "image/webp"].contains(&text(&x["source"], "media_type")) }
fn words(l: &[Value]) -> String { static PASTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?pasted_content[^>]*>").unwrap()); let s = l.iter().filter(|x| x["type"] == "text").map(|x| text(x, "text")).collect::<Vec<_>>().join("\n\n"); cut(&clean(&PASTED.replace_all(&s, "")), 20000) }
fn tag(re: &Regex, s: &str) -> String { re.captures(s).map_or(String::new(), |c| c[1].trim().to_string()) }
/// A command is kept in tags. You typed it as /name with the rest behind it.
fn typed(l: &[Value]) -> Vec<Value> {
    static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<command-name>(.*?)</command-name>").unwrap()); static REST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<command-args>(.*?)</command-args>").unwrap());
    l.iter().map(|x| { let s = text(x, "text"); if x["type"] != "text" || !s.trim_start().starts_with("<command-") { return x.clone(); } let n = tag(&NAME, s); if n.is_empty() { return x.clone(); } json!({ "type": "text", "text": format!("/{} {}", n.strip_prefix('/').unwrap_or(&n), tag(&REST, s)).trim() }) }).collect()
}
/// What a command like /context answers is kept in a tag, on a line of its own.
fn heard(e: &Value, l: &[Value]) -> Option<String> {
    static OUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^\s*<local-command-stdout>(.*)</local-command-stdout>").unwrap()); static PAINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*m").unwrap());
    let s = if e["type"] == "system" { text(e, "content") } else if l.len() == 1 && l[0]["type"] == "text" { text(&l[0], "text") } else { "" }; OUT.captures(s).map(|c| cut(&clean(&PAINT.replace_all(&c[1], "")), 20000))
}
/// Written while it was working.
fn added(e: &Value) -> Option<&Value> { let a = &e["attachment"]; (e["type"] == "attachment" && a["type"] == "queued_command" && a["commandMode"] == "prompt").then(|| &a["prompt"]).filter(|p| !p.is_null()) }
fn read(f: &Path, from: u64, size: usize) -> Res<Vec<u8>> { let mut h = fs::File::open(f).map_err(es)?; h.seek(SeekFrom::Start(from)).map_err(es)?; let mut b = vec![]; h.take(size as u64).read_to_end(&mut b).map_err(es)?; Ok(b) }

fn n(v: &Value, k: &str) -> u64 { v[k].as_u64().unwrap_or(0) }
/// The lines it changed in one file, kept as far as Claude Code wrote them down.
fn touch(g: &mut Value, file: &str, add: u64, del: u64, made: bool, hunks: &[Value]) {
    for (k, x) in [("add", add), ("del", del)] { g[k] = json!(n(g, k) + x); } let l = g["files"].as_array_mut().unwrap(); if !l.iter().any(|f| f["path"] == file) { l.push(json!({ "path": file, "add": 0, "del": 0, "lines": [] })); } let f = l.iter_mut().find(|f| f["path"] == file).unwrap();
    if made { f["made"] = json!(true); } for (k, x) in [("add", add), ("del", del)] { f[k] = json!(n(f, k) + x); } let lines = f["lines"].as_array_mut().unwrap();
    for h in hunks { if lines.len() < LINES { lines.push(json!(format!("@{}", n(h, "newStart").max(1)))); lines.extend(list(h, "lines").iter().take(LINES).map(|x| json!(cut(x.as_str().unwrap_or(""), 400)))); } }
}
/// A command that changed files counts as that, not as a command.
fn wrote(g: &mut Value, keys: &mut Vec<String>, d: &Value) {
    let l = list(d, "changedFiles"); if l.is_empty() { return; } if n(&g["did"], "ran") > 1 { g["did"]["ran"] = json!(n(&g["did"], "ran") - 1); } else if let Some(m) = g["did"].as_object_mut() { m.remove("ran"); }
    for (i, x) in l.iter().enumerate() {
        let p = x.as_str().unwrap_or(""); let made = list(d, "createdFiles").contains(x); let k = if made { "made" } else { "edited" }; let key = format!("edited{p}"); if !keys.contains(&key) { keys.push(key); g["did"][k] = json!(n(&g["did"], k) + 1); }
        let c = &d["changedLines"][i]; touch(g, p, n(c, "added"), n(c, "removed"), made, list(d, "files").iter().find(|f| f["filePath"] == *x).map_or(&[], |f| list(f, "hunks")));
    }
}
/// The pictures it looked at, in the answer of a step.
fn seen(l: &[Value]) -> Vec<Value> { l.iter().filter(|x| x["type"] == "tool_result").flat_map(|x| blocks(&x["content"])).filter(is_pic).collect() }

impl Open {
    /// The list it works through, as it keeps it itself (TodoWrite) or for the Claude app (update_plan, whose last step is ticked off by ending well).
    fn planned(&mut self, name: &str, i: &Value) {
        let put = |l: &[Value]| l.iter().take(50).map(|x| { let s = text(x, "status"); json!({ "text": cut(text(x, "content"), 300), "state": if s.is_empty() { "pending" } else { s } }) }).collect();
        if name == "TodoWrite" { if i["todos"].is_array() { self.plan = put(list(i, "todos")); } return; } if !name.ends_with("update_plan") { return; } self.ticks = true; if i["items"].is_array() { self.plan = put(list(i, "items")); }
        let l = &mut self.plan; let at = |v: &Value| v.as_u64().and_then(|n| (n as usize).checked_sub(1)); for n in list(i, "done").iter().filter_map(at) { if let Some(x) = l.get_mut(n) { x["state"] = json!("completed"); } }
        if yes(&i["advance"]) { let (a, b) = (l.iter().position(|x| x["state"] == "in_progress"), l.iter().position(|x| x["state"] == "pending")); if let Some(a) = a { l[a]["state"] = json!("completed"); } if let Some(b) = b { l[b]["state"] = json!("in_progress"); } }
        if let Some(x) = at(&i["start"]).and_then(|n| l.get_mut(n)) { x["state"] = json!("in_progress"); }
    }
    fn turn(&mut self, e: &Value, at: i64, text: String, pics: usize, from: u64, size: usize) { self.turns.push(Turn { id: e["uuid"].as_str().unwrap_or("").into(), at, text, pics, parts: vec![], keys: vec![], tok: HashMap::new(), now: String::new(), more: added(e).is_some(), from, size }); if self.turns.len() > TURNS { self.turns.remove(0); self.more = true; } }
    fn take(&mut self, e: &Value, from: u64, size: usize) {
        if e["isSidechain"] == true { return; } for (k, to) in [("cwd", &mut self.cwd), ("gitBranch", &mut self.branch), ("permissionMode", &mut self.mode)] { if !text(e, k).is_empty() { *to = text(e, k).into(); } }
        let (at, more, m, ty) = (parsed(text(e, "timestamp")).unwrap_or(0), added(e), &e["message"], text(e, "type")); let l = blocks(more.unwrap_or(&m["content"]));
        if let Some(say) = heard(e, &l) { if let Some(t) = self.turns.last_mut().filter(|_| !say.is_empty()) { t.parts.push(json!({ "say": say, "at": at })); } return; }
        if more.is_some() || (ty == "user" && !l.iter().any(|x| x["type"] == "tool_result")) {
            if e["isMeta"] == true || e["isCompactSummary"] == true { return; } let (t, pics) = (words(&typed(&l)), l.iter().filter(|x| is_pic(x)).count());
            if t.starts_with("[Request interrupted") { if let Some(x) = self.turns.last_mut() { x.parts.push(json!({ "stop": true })); x.now.clear(); } } else if !t.is_empty() || pics > 0 { self.turn(e, at, t, pics, from, size); } return;
        }
        if ty == "system" { if e["subtype"] == "compact_boundary" { if let Some(t) = self.turns.last_mut() { let c = &e["compactMetadata"]; let n = |k: &str| c[k].as_i64(); t.parts.push(json!({ "cut": n("preTokens").zip(n("postTokens")).map_or(0, |(a, b)| (a - b).max(0)) })); } } return; }
        if ty != "user" && ty != "assistant" { return; } if self.turns.is_empty() { self.turn(e, at, String::new(), 0, from, size); }
        if ty == "user" { let t = self.turns.last_mut().unwrap();
            t.now.clear(); let r = &e["toolUseResult"]; let Some(g) = t.parts.iter_mut().rev().find(|p| p.get("did").is_some()) else { return };
            if !seen(&l).is_empty() { if g.get("looks").is_none() { g["looks"] = json!([]); } g["looks"].as_array_mut().unwrap().push(json!([from, size])); } if r["bashEditDiff"].is_object() { return wrote(g, &mut t.keys, &r["bashEditDiff"]); }
            let Some(p) = r["structuredPatch"].as_array() else { return }; let (made, was) = (r["type"] == "create", n(&g["did"], "edited")); if made && was > 0 { if was > 1 { g["did"]["edited"] = json!(was - 1); } else if let Some(m) = g["did"].as_object_mut() { m.remove("edited"); } g["did"]["made"] = json!(n(&g["did"], "made") + 1); }
            let hunks = if made { let c = text(r, "content"); vec![json!({ "lines": c.strip_suffix('\n').unwrap_or(c).split('\n').map(|x| format!("+{x}")).collect::<Vec<_>>() })] } else { p.clone() }; let count = |c: char| hunks.iter().flat_map(|h| list(h, "lines")).filter(|x| x.as_str().is_some_and(|x| x.starts_with(c))).count() as u64;
            if !text(r, "filePath").is_empty() { touch(g, text(r, "filePath"), count('+'), count('-'), made, &hunks); } return;
        }
        for x in l.iter().filter(|x| x["type"] == "tool_use") { self.planned(text(x, "name"), &x["input"]); } if !["", "<synthetic>"].contains(&text(m, "model")) { self.model = text(m, "model").into(); }
        if ty == "assistant" && m["stop_reason"] == "end_turn" && self.ticks { for x in self.plan.iter_mut().filter(|x| x["state"] == "in_progress") { x["state"] = json!("completed"); } }
        if m["id"].is_string() { let u = &m["usage"]; let c = n(u, "input_tokens") + n(u, "cache_read_input_tokens") + n(u, "cache_creation_input_tokens"); if c > 0 { self.context = c; } } let t = self.turns.last_mut().unwrap();
        if let (Some(id), true) = (m["id"].as_str(), m["usage"].is_object()) { t.tok.insert(id.into(), m["usage"]["output_tokens"].as_u64().unwrap_or(0)); }
        // Notes on how it goes are written for you, and kept as thinking. Its own thinking has another mark and stays out.
        for x in &l { if x["type"] == "text" || (x["type"] == "thinking" && e["thinkingDisplay"] == "updates" && !text(x, "thinking").is_empty()) { let say = if x["type"] == "text" { words(std::slice::from_ref(x)) } else { words(&[json!({ "type": "text", "text": x["thinking"] })]) }; if !say.is_empty() { t.parts.push(json!({ "say": say, "at": at })); t.now.clear(); } } else if x["type"] == "tool_use" {
            if t.parts.last().is_none_or(|p| p.get("did").is_none()) { t.parts.push(json!({ "did": {}, "steps": [], "add": 0, "del": 0, "n": from, "files": [] })); t.keys.clear(); } let (g, k, i) = (t.parts.last_mut().unwrap(), kind(text(x, "name")), &x["input"]); t.now = tool_text(x);
            let steps = g["steps"].as_array_mut().unwrap(); if steps.len() < STEPS { steps.push(json!(t.now)); } let f = (k == "edited" || k == "read").then(|| format!("{k}{}", [text(i, "file_path"), text(i, "notebook_path")].into_iter().find(|x| !x.is_empty()).unwrap_or("")));
            if f.as_ref().is_none_or(|f| !t.keys.contains(f)) { g["did"][k] = json!(n(&g["did"], k) + 1); t.keys.extend(f); }
        } }
    }
}
/// A step as the page gets it. The changed lines are asked for when you open them.
fn shown(p: &Value) -> Value {
    if p.get("did").is_none() { return p.clone(); } let mut o = json!({}); for (k, v) in p.as_object().unwrap() { o[k] = match k.as_str() { "files" => list(p, "files").iter().map(|f| { let mut f2 = json!({ "path": f["path"], "add": f["add"], "del": f["del"] }); if yes(&f["made"]) { f2["made"] = json!(true); } f2 }).collect(), "looks" => list(p, "looks").iter().map(|x| x[0].clone()).collect(), _ => v.clone() }; } o
}
pub fn talk(f: &Path, id: &str) -> Res<Value> {
    let size = fs::metadata(f).map_err(es)?.len(); let mut g = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_ref().is_none_or(|o| o.id != id || size < o.off || size - o.off > REACH) { let off = size.saturating_sub(REACH); *g = Some(Open { id: id.into(), f: f.into(), off, more: off > 0, cwd: String::new(), branch: String::new(), mode: String::new(), model: String::new(), context: 0, plan: vec![], ticks: false, turns: vec![] }); } let o = g.as_mut().unwrap();
    static OTHER: LazyLock<regex::bytes::Regex> = LazyLock::new(|| regex::bytes::Regex::new(r#"^\{"type":"(user|assistant|system|attachment)"#).unwrap()); let b = read(f, o.off, (size - o.off) as usize)?; let (start, mut from) = (o.off, 0);
    while let Some(n) = b[from..].iter().position(|c| *c == 10) { let l = &b[from..from + n]; if !l.starts_with(b"{\"type\":\"") || OTHER.is_match(l) { if let Ok(e) = serde_json::from_slice::<Value>(l) { o.take(&e, start + from as u64, n); } } from += n + 1; } o.off = start + from as u64;
    Ok(json!({ "id": id, "more": o.more, "cwd": o.cwd, "branch": o.branch, "mode": o.mode, "model": o.model, "context": o.context, "plan": o.plan, "turns": o.turns.iter().map(|t| { let mut v = json!({ "id": t.id, "at": t.at, "text": t.text, "pics": t.pics, "parts": t.parts.iter().map(shown).collect::<Vec<_>>(), "now": t.now, "tokens": t.tok.values().sum::<u64>() }); if t.more { v["more"] = json!(true); } v }).collect::<Vec<_>>() }))
}
/// A picture you added (`turn` is its message) or it looked at (`turn` is its place), read again from its own line, so the conversation itself stays small.
pub fn picture(id: &str, turn: &Value, i: usize) -> Option<String> {
    let look = turn.as_u64(); let (f, from, size) = { let g = OPEN.lock().unwrap_or_else(|e| e.into_inner()); let o = g.as_ref().filter(|o| o.id == id)?; if look.is_some() { let x = o.turns.iter().flat_map(|t| &t.parts).flat_map(|p| list(p, "looks")).find(|x| x[0].as_u64() == look)?; (o.f.clone(), x[0].as_u64()?, x[1].as_u64()? as usize) } else { let t = o.turns.iter().find(|t| *turn == t.id.as_str())?; (o.f.clone(), t.from, t.size) } };
    let e: Value = serde_json::from_slice(&read(&f, from, size).ok()?).ok()?; let l = blocks(added(&e).unwrap_or(&e["message"]["content"])); let l = if look.is_some() { seen(&l) } else { l.into_iter().filter(is_pic).collect() }; let x = l.get(i)?; Some(format!("data:{};base64,{}", text(&x["source"], "media_type"), text(&x["source"], "data")))
}
/// The changed lines of one file, in the steps `ns`. Claude Code often leaves the lines out, and then git shows what isn't committed yet in that file.
pub fn change(id: &str, file: &str, ns: &[Value]) -> Option<Value> {
    let l: Vec<Value> = { let g = OPEN.lock().unwrap_or_else(|e| e.into_inner()); g.as_ref().filter(|o| o.id == id)?.turns.iter().flat_map(|t| &t.parts).filter(|p| p.get("did").is_some() && ns.contains(&p["n"])).flat_map(|p| list(p, "files")).filter(|f| f["path"] == file).cloned().collect() }; if l.is_empty() { return None; }
    if l.iter().all(|f| !list(f, "lines").is_empty() || n(f, "add") + n(f, "del") == 0) { return Some(json!({ "lines": l.iter().flat_map(|f| list(f, "lines")).take(LINES).collect::<Vec<_>>() })); }
    let dir = Path::new(file).parent()?.to_string_lossy().into_owned(); static AT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\+(\d+)").unwrap());
    let out: Vec<String> = if !git(&dir, &["--literal-pathspecs", "ls-files", "--", file]).ok()?.is_empty() {
        let d = git(&dir, &["--literal-pathspecs", "diff", "HEAD", "--no-color", "--no-ext-diff", "--no-textconv", "--", file]).ok()?; d.split('\n').skip_while(|x| !x.starts_with("@@")).filter(|x| x.starts_with(['-', '+', ' ', '@'])).map(|x| if x.starts_with("@@") { format!("@{}", AT.captures(x).map_or("1", |c| c.get(1).unwrap().as_str())) } else { x.into() }).collect()
    } else { git(&dir, &["rev-parse"]).ok()?; if fs::metadata(file).ok()?.len() > 1_000_000 { return None; } let b = fs::read(file).ok()?; let s = String::from_utf8_lossy(&b); std::iter::once("@1".to_string()).chain(s.strip_suffix('\n').unwrap_or(&s).split('\n').map(|x| format!("+{x}"))).collect() };
    Some(json!({ "git": true, "lines": out.iter().take(LINES).map(|x| cut(x, 400)).collect::<Vec<_>>() }))
}
/// The files of its folder, for reading only. Nothing outside of that folder, also not through a link in it.
pub fn place(id: &str, rel: &str) -> Res<(PathBuf, PathBuf)> {
    let cwd = OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|o| o.id == id && !o.cwd.is_empty()).map(|o| o.cwd.clone()).ok_or("Open the chat first")?; let top = fs::canonicalize(cwd).map_err(es)?; let p = fs::canonicalize(top.join(rel)).map_err(es)?;
    if p.starts_with(&top) { Ok((top, p)) } else { Err("That’s outside of its folder".into()) }
}
pub fn files(id: &str, rel: &str, find: &str) -> Res<Value> {
    let (top, dir) = place(id, rel)?; let f = find.to_lowercase(); let max = if f.is_empty() { 500 } else { 200 }; let names = |d: &Path| -> Res<Vec<String>> { let mut l: Vec<String> = fs::read_dir(d).map_err(es)?.flatten().map(|x| x.file_name().to_string_lossy().into_owned()).collect(); l.sort(); Ok(l) };
    let mut l: Vec<(String, bool)> = if f.is_empty() {
        let mut l: Vec<_> = names(&dir)?.into_iter().filter(|x| x != ".git" && x != ".DS_Store").map(|x| { let p = dir.join(&x); (p.strip_prefix(&top).unwrap_or(&p).to_string_lossy().replace('\\', "/"), p.is_dir()) }).collect(); l.sort_by_key(|(p, d)| (!d, p.to_lowercase())); l
    } else { match git(&top.to_string_lossy(), &["ls-files", "-co", "--exclude-standard", "-z"]) { Ok(s) => s.split('\0').filter(|x| x.to_lowercase().contains(&f)).map(|x| (x.to_string(), false)).collect(), Err(_) => names(&top)?.into_iter().filter(|x| x.to_lowercase().contains(&f)).map(|x| { let d = top.join(&x).is_dir(); (x, d) }).collect() } }; // shortcut: without git only the top folder is searched, walk it when somebody misses that
    let more = l.len() > max; l.truncate(max); Ok(json!({ "list": l.iter().map(|(p, d)| json!({ "path": p, "dir": d })).collect::<Vec<_>>(), "more": more }))
}
pub fn file(id: &str, rel: &str) -> Res<Value> {
    let (_, p) = place(id, rel)?; let size = fs::metadata(&p).map_err(es)?.len(); let pic = match p.extension().map(|x| x.to_string_lossy().to_lowercase()).as_deref() { Some("png") => "png", Some("jpg" | "jpeg") => "jpeg", Some("gif") => "gif", Some("webp") => "webp", _ => "" };
    if !pic.is_empty() && size < 8_000_000 { use base64::Engine; return Ok(json!({ "img": format!("data:image/{pic};base64,{}", base64::engine::general_purpose::STANDARD.encode(fs::read(&p).map_err(es)?)) })); }
    let b = read(&p, 0, 400_000)?; if b.contains(&0) { return Err("This isn’t text, so it can’t be shown here".into()); } Ok(json!({ "text": String::from_utf8_lossy(&b), "cut": size > b.len() as u64 }))
}
/// What isn't committed yet in its folder. Asked every second while you watch, so git answers at most every five.
pub fn changed(dir: &str) -> Value {
    if let Some((d, at, v)) = &*WAS.lock().unwrap_or_else(|e| e.into_inner()) { if d == dir && at.elapsed() < Duration::from_secs(5) { return v.clone(); } }
    let v = match (git(dir, &["status", "--porcelain"]), git(dir, &["diff", "--numstat", "HEAD"])) { (Ok(s), Ok(d)) => { let n = |i: usize| d.lines().filter_map(|l| l.split('\t').nth(i)?.parse::<u64>().ok()).sum::<u64>(); json!({ "files": s.lines().filter(|l| !l.is_empty()).count(), "add": n(0), "del": n(1) }) } _ => Value::Null };
    *WAS.lock().unwrap_or_else(|e| e.into_inner()) = Some((dir.into(), Instant::now(), v.clone())); v
}
