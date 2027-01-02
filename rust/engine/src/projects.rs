//! Your projects: which folders belong to each, what git says, work that was started before, and the Claude Code chats open in them.
use crate::{board::parsed, clients::yes, github, store::{load, text}, sys::{base, cut, Bad, home, is_dir, millis, run, signal, write_json, Res}};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, fs, io::{Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, process::Command, sync::{atomic::{AtomicU64, Ordering::SeqCst}, LazyLock, Mutex}, time::{Duration, SystemTime, UNIX_EPOCH}};

fn file(root: &Path) -> PathBuf { root.join("projects/projects.json") }
fn has_git(d: impl AsRef<Path>) -> bool { d.as_ref().join(".git").exists() }
/// A project where git was switched on but nothing was ever committed can't be copied for an agent.
pub fn has_first(d: impl AsRef<Path>) -> bool { let g = d.as_ref().join(".git"); g.exists() && (g.is_file() || g.join("packed-refs").exists() || g.join("reftable").exists() || { fn any(d: &Path) -> bool { fs::read_dir(d).into_iter().flatten().flatten().any(|e| { let p = e.path(); if p.is_dir() { any(&p) } else { true } }) } any(&g.join("refs")) }) }
pub fn folders(p: &Value) -> Vec<String> { p["folders"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
fn slug(name: &str) -> String {
    let mut s = String::new(); for c in name.to_lowercase().chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() { s.push(c); } else if !s.ends_with('-') { s.push('-'); } }
    let s = s.trim_matches('-'); if s.is_empty() { "project".into() } else { s.into() }
}

/// First start: the four git projects you used Claude Code in most recently. After that the file is yours to edit.
fn guess() -> Vec<Value> {
    static CWD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""cwd":\s*("(?:[^"\\]|\\.)*")"#).unwrap());
    let mut seen: Vec<(String, SystemTime)> = vec![];
    for d in fs::read_dir(home().join(".claude/projects")).into_iter().flatten().flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())) {
        let best = fs::read_dir(d.path()).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().ends_with(".jsonl")).filter_map(|f| { let m = f.metadata().ok()?; Some((f.path(), m.modified().ok()?, m.len())) }).max_by_key(|x| x.1);
        let Some((f, at, size)) = best else { continue }; let Some(t) = tail(&f, size) else { continue };
        let Some(c) = CWD.captures(&t).and_then(|m| serde_json::from_str::<String>(&m[1]).ok()) else { continue }; if !is_dir(Path::new(&c).join(".git")) { continue; }
        match seen.iter_mut().find(|x| x.0 == c) { Some(x) => x.1 = x.1.max(at), None => seen.push((c, at)) }
    }
    seen.sort_by(|a, b| b.1.cmp(&a.1)); let mut used = HashSet::new();
    seen.into_iter().take(4).map(|(c, _)| { let mut id = slug(&base(&c)); while !used.insert(id.clone()) { id.push_str("-2"); } json!({ "id": id, "name": base(&c), "folders": [c] }) }).collect()
}
pub fn load_all(root: &Path) -> Vec<Value> {
    let f = file(root); let l = match load(&f) {
        Some(Value::Array(l)) => l, None if f.exists() => return vec![],
        _ => { let l = guess(); if !l.is_empty() && !f.exists() { let _ = write_json(&f, &json!(l)); } l }
    };
    l.into_iter().filter(|p| p["folders"].is_array() && !text(p, "id").is_empty() && text(p, "id").bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).map(|mut p| {
        if text(&p, "name").is_empty() { p["name"] = p["id"].clone(); } p["kind"] = json!(if folders(&p).iter().any(has_first) { "git" } else { "folder" }); p }).collect()
}
/// Orca is switched off: its projects become your own list. Your entries stay when they have a folder Orca didn't know, and the old file is kept.
pub fn adopt(root: &Path, theirs: &[Value]) -> Res<usize> {
    if theirs.is_empty() { return Ok(0); } let f = file(root); let mine = if f.exists() { load_all(root) } else { vec![] };
    let known: HashSet<_> = theirs.iter().flat_map(folders).map(|d| norm(&d)).collect(); let (mut used, mut out) = (HashSet::new(), vec![]);
    for p in theirs.iter().chain(mine.iter().filter(|x| folders(x).iter().any(|d| !known.contains(&norm(d))))) {
        let b = slug(text(p, "name")); let mut id = b.clone(); let mut i = 2; while !used.insert(id.clone()) { id = format!("{b}-{i}"); i += 1; }
        let mut n = json!({ "id": id, "name": p["name"] }); if !text(p, "icon").is_empty() { n["icon"] = p["icon"].clone(); } n["folders"] = p["folders"].clone(); out.push(n);
    }
    if f.exists() { fs::copy(&f, f.with_file_name(format!("projects-before-{}.json", millis()))).map_err(|e| e.to_string())?; } write_json(&f, &json!(out))?; Ok(out.len())
}
pub fn name_of(root: &Path, dir: &str) -> String { load_all(root).iter().find(|p| folders(p).iter().any(|f| norm(f) == norm(dir))).map_or_else(|| base(dir), |p| text(p, "name").into()) }
/// A folder you picked yourself.
/// Your list, to add to. One with a typo in it is not written over.
fn to_add(root: &Path) -> Res<Vec<Value>> { let f = file(root); if f.exists() && !matches!(load(&f), Some(Value::Array(_))) { return Err("There is a typo in projects.json. Fix it first, so your list isn’t lost".into()); } Ok(load_all(root)) }
pub fn add(root: &Path, dir: &str) -> Res<()> {
    let mut l = to_add(root)?; if l.iter().any(|p| folders(p).iter().any(|f| norm(f) == norm(dir))) { return Ok(()); }
    let mut id = slug(&base(dir)); while l.iter().any(|p| p["id"] == json!(id)) { id.push_str("-2"); }
    let mut fo: Vec<String> = if has_git(dir) { vec![] } else { inner(Path::new(dir), 2).into_iter().take(1).collect() }; fo.push(dir.into()); l.push(json!({ "id": id, "name": base(dir), "folders": fo })); write_json(&file(root), &json!(l))
}
/// Changes your own list. Nothing in the folders themselves is touched, and the list as it was is kept next to it.
fn edit(root: &Path, name: &str, f: impl FnOnce(&mut Vec<Value>, usize) -> Res<()>) -> Res<()> { let mut l = to_add(root)?; let i = l.iter().position(|p| text(p, "name") == name).ok_or("No such project")?; f(&mut l, i)?; for p in &mut l { if let Some(m) = p.as_object_mut() { m.shift_remove("kind"); } } let at = file(root); fs::copy(&at, at.with_file_name("projects-before.json")).map_err(|e| e.to_string())?; write_json(&at, &json!(l)) }
pub fn rename(root: &Path, name: &str, to: &str) -> Res<String> { let to = cut(&to.split_whitespace().collect::<Vec<_>>().join(" "), 60); if to.is_empty() { return Err("A project needs a name".into()); } edit(root, name, |l, i| { if l.iter().enumerate().any(|(j, p)| j != i && text(p, "name").to_lowercase() == to.to_lowercase()) { return Err(format!("There is already a project called {to}")); } l[i]["name"] = json!(to); Ok(()) })?; Ok(to) }
pub fn remove(root: &Path, name: &str) -> Res<()> { edit(root, name, |l, i| { l.remove(i); Ok(()) }) }
/// The folder is somewhere else now.
pub fn moved(root: &Path, name: &str, dir: &str) -> Res<()> { if !is_dir(dir) { return Err("That folder isn’t there".into()); } edit(root, name, |l, i| { if l.iter().enumerate().any(|(j, p)| j != i && folders(p).iter().any(|f| norm(f) == norm(dir))) { return Err("Another project has that folder already".into()); } let mut fo: Vec<String> = if has_git(dir) { vec![] } else { inner(Path::new(dir), 2).into_iter().take(1).collect() }; fo.push(dir.into()); fo.extend(folders(&l[i]).into_iter().filter(|f| is_dir(f) && norm(f) != norm(dir))); fo.dedup(); l[i]["folders"] = json!(fo); Ok(()) }) }
const SKIP: [&str; 12] = ["node_modules", "dist", "build", "out", ".next", ".expo", ".venv", "venv", "__pycache__", "target", "Pods", ".git"];
/// Git folders inside a plain one, one or two levels down.
pub fn inner(dir: &Path, deep: u8) -> Vec<String> {
    let mut l: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && !SKIP.contains(&&*e.file_name().to_string_lossy())).map(|e| e.path()).collect(); l.sort_by_key(|p| p.to_string_lossy().to_lowercase());
    l.into_iter().flat_map(|d| if has_git(&d) { vec![d.to_string_lossy().into_owned()] } else if deep > 1 { inner(&d, deep - 1) } else { vec![] }).collect()
}

// ---- git
/// Only this one folder is marked as safe for this one command. What goes online uses the GitHub account that belongs to the project.
pub fn git_raw(dir: &str, args: &[&str], secs: u64, env: &[(&str, &str)]) -> Result<String, Bad> {
    let url = if matches!(args[0], "push" | "fetch" | "ls-remote") { git(dir, &["remote", "get-url", "--push", "origin"]).unwrap_or_default() } else { String::new() }; let (first, own) = github::for_git(&url);
    let o = run(Command::new("git").arg("-c").arg(format!("safe.directory={}", dir.replace('\\', "/"))).args(first).args(["-C", dir]).args(args).envs(env.iter().copied()).envs(own), Duration::from_secs(secs)).map_err(|_| Bad::from("git wasn’t found"))?;
    if o.ok { Ok(o.out.trim_end().to_string()) } else { let e = o.err.trim(); if github::refused(e) { github::forget(&url); } Err(Bad { msg: e.lines().last().unwrap_or("git said no").to_string(), full: Some(e.to_string()) }) }
}
pub fn git_for(dir: &str, args: &[&str], secs: u64, env: &[(&str, &str)]) -> Res<String> { Ok(git_raw(dir, args, secs, env)?) }
pub fn git(dir: &str, args: &[&str]) -> Res<String> { git_for(dir, args, 15, &[]) }
/// Git for a plain folder: a first version, kept on this computer. What to leave out goes in git's own list, so none of your files change.
pub fn ready(dir: &str) -> Res<()> {
    let p = Path::new(dir); let had = has_git(p); if has_first(p) { return Ok(()); } if !inner(p, 2).is_empty() { return Err("There is a git project inside this folder. Add that one".into()); }
    if !had { git(dir, &["init", "-q", "-b", "main"])?; }
    let go = || -> Res<()> {
        let i = p.join(".git/info"); fs::create_dir_all(&i).map_err(|e| e.to_string())?;
        fs::OpenOptions::new().append(true).create(true).open(i.join("exclude")).and_then(|mut f| f.write_all(b"\nnode_modules/\ndist/\nbuild/\n.next/\n.expo/\nvenv/\n.venv/\n__pycache__/\n.env*\n*.pem\n*.key\n*.p12\n*.keystore\n*credential*\n*password*\n*secret*\n")).map_err(|e| e.to_string())?;
        let l = git_for(dir, &["ls-files", "-o", "--exclude-standard", "-z"], 60, &[])?; let l: Vec<_> = l.split('\0').filter(|x| !x.is_empty()).collect(); if l.is_empty() { return Err("There are no files in it to work on".into()); }
        let size: u64 = l.iter().filter_map(|f| fs::metadata(p.join(f)).ok()).map(|m| m.len()).sum(); if size > 1_000_000_000 || l.len() > 30000 { return Err(format!("It is too big to copy for every job ({} MB). Add the folder with the code in it instead", (size as f64 / 1e6).round())); }
        git_for(dir, &["add", "-A"], 300, &[])?; let who = git(dir, &["config", "user.email"]).unwrap_or_default();
        let mut a = if who.is_empty() { vec!["-c", "user.name=Tokenling", "-c", "user.email=tokenling@localhost"] } else { vec![] }; a.extend(["commit", "-q", "-m", "First version"]); git_for(dir, &a, 300, &[]).map(|_| ())
    };
    go().inspect_err(|_| if !had { let _ = fs::remove_dir_all(p.join(".git")); }) // only the one made just now
}
/// A new project: a folder with a first version in it, next to your other projects unless you name a place.
pub fn create(root: &Path, name: &str, place: &str) -> Res<String> {
    let name: String = name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { ' ' } else { c }).collect(); let name = name.split_whitespace().collect::<Vec<_>>().join(" "); let name = cut(name.trim_matches(['.', ' ']), 60); if name.is_empty() { return Err("A project needs a name".into()); }
    let l = to_add(root)?; if l.iter().any(|p| text(p, "name").to_lowercase() == name.to_lowercase()) { return Err(format!("There is already a project called {name}")); }
    let mut count: Vec<(PathBuf, u32)> = vec![]; for p in &l { if let Some(d) = folders(p).iter().find(|x| has_git(x)).and_then(|x| Path::new(x).parent().map(PathBuf::from)) { match count.iter_mut().find(|x| x.0 == d) { Some(x) => x.1 += 1, None => count.push((d, 1)) } } }
    count.sort_by(|a, b| b.1.cmp(&a.1)); if !place.is_empty() && !(Path::new(place).is_absolute() && is_dir(place)) { return Err(format!("That place isn’t there: {place}")); }
    let at = if place.is_empty() { count.into_iter().map(|x| x.0).find(|d| d.is_dir()).unwrap_or_else(|| root.join("code")) } else { place.into() }; let dir = at.join(&name); let d = dir.to_string_lossy().into_owned(); if dir.exists() { return Err(format!("There is already a folder {d}")); }
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?; if let Err(e) = fs::write(dir.join("README.md"), format!("# {name}\n")).map_err(|e| e.to_string()).and_then(|_| ready(&d)) { let _ = fs::remove_dir_all(&dir); return Err(e); } add(root, &d)?; Ok(d)
}

// ---- work that was started before Tokenling, in your own folder or in another copy of the project
pub fn main_of(dir: &str) -> String { ["refs/remotes/origin/HEAD", "refs/remotes/origin/main", "refs/remotes/origin/master", "refs/heads/main", "refs/heads/master", "HEAD"].iter().filter_map(|r| git(dir, &["rev-parse", "--verify", "-q", &format!("{r}^{{commit}}")]).ok()).find(|c| !c.is_empty()).unwrap_or_default() }
pub fn left(dir: &str, ours: impl Fn(&str) -> bool) -> Res<Vec<Value>> {
    let main = main_of(dir); let mut out = vec![]; if main.is_empty() { return Ok(out); } let l = git(dir, &["worktree", "list", "--porcelain"])?.replace("\r\n", "\n"); let tmp = std::env::temp_dir().to_string_lossy().into_owned();
    for (i, b) in l.split("\n\n").enumerate() {
        let get = |k: &str| b.lines().find_map(|x| x.strip_prefix(k)).unwrap_or(""); let (w, branch) = (get("worktree "), get("branch refs/heads/"));
        if w.is_empty() || !is_dir(w) || (i > 0 && (ours(w) || inside(w, &tmp) || w.replace('\\', "/").to_lowercase().contains("/temp/"))) { continue; }
        let one = || -> Res<Option<Value>> {
            let files = git(w, &["status", "--porcelain"])?.lines().filter(|x| !x.is_empty()).count(); let commits = git_for(w, &["cherry", &main, "HEAD"], 30, &[])?.lines().filter(|x| x.starts_with('+')).count(); if files + commits == 0 { return Ok(None); }
            let g = git(w, &["log", "-1", "--format=%cI%n%s"])?; let mut g = g.lines(); Ok(Some(json!({ "dir": if cfg!(windows) { w.replace('/', "\\") } else { w.to_string() }, "branch": branch, "own": i == 0, "files": files, "commits": commits, "when": g.next(), "last": g.next() })))
        };
        if let Ok(Some(x)) = one() { out.push(x); }
    }
    Ok(out)
}
/// Everything in a folder as it is now, saved and unsaved, without touching the folder.
pub fn snapshot(dir: &str) -> Res<String> { snapshot_but(dir, "") }
/// The same, with one file left as it was in the last commit.
pub fn snapshot_but(dir: &str, not: &str) -> Res<String> {
    static N: AtomicU64 = AtomicU64::new(0); let f = std::env::temp_dir().join(format!("tokenling-{}-{}-{}.index", std::process::id(), millis(), N.fetch_add(1, SeqCst))); let s = f.to_string_lossy().into_owned(); let env = [("GIT_INDEX_FILE", s.as_str())];
    let r = git_for(dir, &["read-tree", "HEAD"], 60, &env).and_then(|_| git_for(dir, &["add", "-A"], 300, &env)).and_then(|_| if not.is_empty() { Ok(String::new()) } else { git_for(dir, &["reset", "-q", "--", not], 60, &env) }).and_then(|_| git_for(dir, &["write-tree"], 60, &env)); let _ = fs::remove_file(&f); let _ = fs::remove_file(format!("{s}.lock")); r
}
pub fn info(dir: &str) -> Value {
    let mut o = json!({ "dir": dir, "name": base(dir) }); if !is_dir(dir) { o["missing"] = json!(true); return o; } if !has_git(dir) { o["nogit"] = json!(true); return o; }
    match git(dir, &["status", "--porcelain", "--branch"]) {
        Err(e) => o["error"] = json!(e),
        Ok(s) => {
            let mut l = s.lines(); let b = l.next().unwrap_or(""); let b = b.strip_prefix("## ").unwrap_or(b); let b = b.strip_prefix("No commits yet on ").unwrap_or(b); o["branch"] = json!(b.split("...").next()); o["changes"] = json!(l.count());
            let g = git(dir, &["log", "-1", "--format=%cI%n%s"]).unwrap_or_default(); let mut g = g.split('\n'); o["when"] = json!(g.next()); if let Some(x) = g.next() { o["last"] = json!(x); }
        }
    }
    o
}

// ---- Claude Code chats of the last day, read from the end of each chat file
pub fn words(s: &str) -> String { static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]+>.*?</[^>]+>").unwrap()); TAG.replace_all(s, " ").split_whitespace().collect::<Vec<_>>().join(" ") }
pub fn tool_text(t: &Value) -> String {
    let (i, n) = (&t["input"], text(t, "name")); if n == "Retry" { return if i["busy"] == Value::Bool(true) { "Claude is busy. Trying again" } else { "Can’t reach Claude. Check your internet. Trying again" }.into(); } if let Some(b) = n.strip_prefix("mcp__browser__") { return match b { "open" => cut(format!("Opening the page {}", text(i, "path")).trim(), 90), "look" => "Looking at the page".into(), "click" => "Trying the page".into(), _ => "Filling in the page".into() }; } let v = match n { "Read" => "Reading", "Edit" | "MultiEdit" => "Editing", "Write" => "Writing", "Grep" => "Searching", "Glob" => "Looking for files", "Bash" | "PowerShell" => "Running", "WebSearch" => "Searching the web", "WebFetch" => "Reading a page", "Task" | "Agent" => "Asking a helper", "TodoWrite" => "Planning", _ => "" };
    let v = if v.is_empty() { format!("Using {}", n.strip_prefix("mcp__").unwrap_or(n).replace("__", " ")) } else { v.into() }; let first = |l: [&str; 2]| l.iter().map(|k| text(i, k)).find(|x| !x.is_empty()).unwrap_or("").to_string();
    let f = first(["file_path", "path"]); cut(format!("{v} {}", if f.is_empty() { first(["description", "pattern"]) } else { base(&f) }).trim(), 90)
}
fn tail(f: &Path, size: u64) -> Option<String> { let mut h = fs::File::open(f).ok()?; h.seek(SeekFrom::Start(size.saturating_sub(2_097_152))).ok()?; let mut b = vec![]; h.take(2_097_152).read_to_end(&mut b).ok()?; Some(String::from_utf8_lossy(&b).into_owned()) }
const CUT: &str = "[Request interrupted"; // you stopped it, so it isn't working any more
pub fn read_chat(f: &Path, size: u64, at: u64) -> Option<Value> {
    let mut last = 0; let (mut title, mut ask, mut step, mut cwd, mut state, mut done, mut helper) = (String::new(), String::new(), String::new(), String::new(), "working", false, false);
    for l in tail(f, size)?.lines().rev() {
        let Ok(e) = serde_json::from_str::<Value>(l) else { continue }; if e["isSidechain"] == json!(true) { return None; } if e["entrypoint"] == "sdk-cli" || (yes(&e["entrypointInherited"]) && e["turnOrigin"] == "sdk" && e["entrypoint"] != "tokenling") { helper = true; } if cwd.is_empty() { cwd = text(&e, "cwd").into(); }
        if title.is_empty() { title = words([text(&e, "customTitle"), text(&e, "aiTitle")].into_iter().find(|x| !x.is_empty()).unwrap_or("")); }
        // Opening the Claude app writes in old chats too, so its last message says how old a chat is, not its file.
        if last == 0 && !yes(&e["isCompactSummary"]) && (e["type"] == "user" || e["type"] == "assistant" || e["attachment"]["type"] == "queued_command") { last = parsed(text(&e, "timestamp")).unwrap_or(0) as u64; }
        let c = match &e["message"]["content"] { Value::Array(a) => a.clone(), Value::String(s) => vec![json!({ "type": "text", "text": s })], _ => continue };
        let kind = text(&e, "type"); let (tool, say) = (c.iter().find(|x| x["type"] == "tool_use"), c.iter().find(|x| x["type"] == "text"));
        if !done && (kind == "assistant" || kind == "user") { done = true; if kind == "assistant" { if let Some(t) = tool { step = tool_text(t); } else if let Some(x) = say { step = cut(&words(text(x, "text")), 140); if e["message"]["stop_reason"] != "tool_use" { state = "waiting"; } } } else if say.is_some_and(|x| text(x, "text").starts_with(CUT)) { state = "waiting"; } }
        if step.is_empty() && kind == "assistant" { if let Some(t) = tool { step = tool_text(t); } }
        if ask.is_empty() && kind == "user" && e["isMeta"] != json!(true) { if let Some(x) = c.iter().find(|y| y["type"] == "text" && !words(text(y, "text")).is_empty() && !text(y, "text").starts_with(CUT)) { ask = cut(&words(text(x, "text")), 90); } }
        if !title.is_empty() && !ask.is_empty() && !step.is_empty() && !cwd.is_empty() { break; }
    }
    let t = [title.as_str(), ask.as_str()].into_iter().find(|x| !x.is_empty())?; let mut o = json!({ "id": f.file_stem()?.to_string_lossy(), "at": if last > 0 { last } else { at }, "title": cut(t, 90), "step": step, "state": state });
    if helper { o["helper"] = json!(true); } if !cwd.is_empty() { o["cwd"] = json!(cwd); } if !ask.is_empty() { o["ask"] = json!(ask); } Some(o)
}
pub type Seen = HashMap<PathBuf, (u64, Option<Value>)>;
/// Claude Code writes down which chats are open, and whether each is busy. None when it doesn't, as older versions.
pub fn open() -> Option<HashMap<String, Value>> {
    Some(fs::read_dir(home().join(".claude/sessions")).ok()?.flatten().filter(|f| f.path().extension().is_some_and(|x| x == "json")).filter_map(|f| serde_json::from_slice::<Value>(&fs::read(f.path()).ok()?).ok()).filter(|e| e["pid"].as_u64().and_then(|p| u32::try_from(p).ok()).is_some_and(|p| signal(p, 0))).map(|e| (text(&e, "sessionId").to_string(), e)).collect())
}
pub fn chats(seen: &mut Seen) -> Vec<Value> {
    let (now, on) = (SystemTime::now(), open()); let mut out = vec![];
    for d in fs::read_dir(home().join(".claude/projects")).into_iter().flatten().flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())) { for f in fs::read_dir(d.path()).into_iter().flatten().flatten() {
        let (p, n) = (f.path(), f.file_name().to_string_lossy().into_owned()); if !n.ends_with(".jsonl") || n.starts_with("agent-") { continue; } let Some((m, t)) = f.metadata().ok().and_then(|m| { let t = m.modified().ok()?; Some((m, t)) }) else { continue };
        let age = now.duration_since(t).unwrap_or_default(); if age > Duration::from_secs(86400) { seen.remove(&p); continue; } let at = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        if seen.get(&p).map(|s| s.0) != Some(m.len()) { let c = read_chat(&p, m.len(), at); seen.insert(p.clone(), (m.len(), c)); }
        if let Some((_, Some(c))) = seen.get(&p) { let old = millis().saturating_sub(c["at"].as_u64().unwrap_or(0)); if old > 86_400_000 { continue; } let mut c = c.clone(); match on.as_ref().and_then(|m| m.get(text(&c, "id"))).map_or("", |e| text(e, "status")) { "busy" => c["state"] = json!("working"), "idle" => c["state"] = json!("waiting"), _ => if c["state"] == "working" && old > if on.is_some() { 60_000 } else { 360_000 } { c["state"] = json!("quiet"); } } out.push(c); }
    } }
    out.sort_by_key(|c| std::cmp::Reverse(c["at"].as_u64())); out
}
pub fn norm(p: &str) -> String { p.replace('\\', "/").to_lowercase().trim_end_matches('/').to_string() }
fn real(p: &str) -> String {
    static KNOWN: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Default::default); let mut k = KNOWN.lock().unwrap(); if let Some(r) = k.get(p) { return r.clone(); }
    let r = fs::canonicalize(p).map(|x| { let s = x.to_string_lossy().into_owned(); s.strip_prefix(r"\\?\UNC\").map(|u| format!(r"\\{u}")).or_else(|| s.strip_prefix(r"\\?\").map(String::from)).unwrap_or(s) }).unwrap_or_else(|_| p.into()); k.insert(p.into(), r.clone()); r
}
pub fn inside(cwd: &str, dir: &str) -> bool { if cwd.is_empty() || dir.is_empty() { return false; } let (a, b) = (norm(&real(cwd)), norm(&real(dir))); a == b || a.starts_with(&format!("{b}/")) }
#[cfg(test)] mod tests { use super::*; #[test] fn a_list_with_a_typo_stays_as_it_is() {
    let root = std::env::temp_dir().join(format!("tokenling-typo-{}", millis())); let (f, new) = (file(&root), root.join("new")); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::create_dir_all(&new).unwrap(); let d = new.to_string_lossy();
    for bad in ["[{\"id\":\"a\",\"name\":\"A\",\"folders\":[\"C:/x\"]},]", "{}", ""] { fs::write(&f, bad).unwrap(); assert!(add(&root, &d).unwrap_err().contains("typo")); assert!(create(&root, "Other", &root.to_string_lossy()).unwrap_err().contains("typo")); assert_eq!(fs::read_to_string(&f).unwrap(), bad); assert!(!root.join("Other").exists()); }
    fs::write(&f, "\u{feff}[]").unwrap(); add(&root, &d).unwrap(); assert_eq!(load_all(&root).len(), 1); fs::remove_file(&f).unwrap(); add(&root, &d).unwrap(); assert!(!load_all(&root).is_empty()); fs::remove_dir_all(&root).unwrap();
} }
