//! Your old chats and memories, in one place. Claude Code's own chat files are only read, never changed or moved.
//! What was said (not the tool output) is kept as small files in the history folder, so it can be searched and agents can read it.
use crate::{board::parsed, clients::{flat, list, yes}, papers::word, projects::folders, store::{load, text}, sys::{base, cut, es, home, millis, quiet, Res}};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, fs, io::{BufRead, BufReader, Read, Seek, SeekFrom, Write}, path::{Path, PathBuf}, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Arc, LazyLock, Mutex}, thread, time::{Duration, Instant}};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
fn chats_dir() -> PathBuf { std::env::var_os("CLAUDE_CONFIG_DIR").filter(|x| !x.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".claude")).join("projects") }
fn kind(s: &str) -> &str { match s { "code" => "Claude Code", "claude" => "Claude app", "design" => "Claude Design", "channel" => "Channel", "work" => "Channel work", _ => "" } }
/// Keys and passwords that were pasted into a chat are not copied along.
pub fn hide(s: &str) -> String {
    re!(KEYS, r"(?-u:\b)(sk-[A-Za-z0-9_-]{16,}|gh[pousr]_[A-Za-z0-9_]{20,}|github_pat_[A-Za-z0-9_]{20,}|xox[abprs]-[A-Za-z0-9_-]{10,}|AKIA[A-Z0-9]{16}|AIza[A-Za-z0-9_-]{30,}|sb[ps]_[A-Za-z0-9_]{20,}|sb_secret_[A-Za-z0-9_]{10,}|vc[pk]_[A-Za-z0-9_]{16,}|npm_[A-Za-z0-9_]{30,}|[rs]k_(?:live|test)_[A-Za-z0-9_]{10,}|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]+)");
    re!(PRIVATE, r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|$)"); re!(LOGIN, r"([A-Za-z0-9_]+://[^\s:/@]+:)[^\s@/]{4,}@"); re!(WORD, r#"(?i)(?-u:\b)((?:password|passwd|secret|api[_-]?key|token|şifre)["']?\s*[:=]\s*["']?)[^\s"',;]{8,}"#);
    let s = KEYS.replace_all(s, "[hidden key]"); let s = PRIVATE.replace_all(&s, "[hidden key]"); let s = LOGIN.replace_all(&s, "${1}[hidden]@"); WORD.replace_all(&s, "${1}[hidden]").into_owned()
}
/// Without the parts that Claude Code adds by itself.
pub fn clean(s: &str) -> String {
    re!(TAG, r"<(system-reminder|command-[a-z]+|local-command-[a-z]+|task-notification|ide_[a-z_]+)[^>]*>"); let (mut o, mut at) = (String::new(), 0);
    while let Some(m) = TAG.captures_at(s, at) { let (all, end) = (m.get(0).unwrap(), format!("</{}>", &m[1])); match s[all.end()..].find(&end) { Some(i) => { o.push_str(&s[at..all.start()]); at = all.end() + i + end.len(); } None => { o.push_str(&s[at..all.end()]); at = all.end(); } } } o.push_str(&s[at..]); hide(&o).trim().into()
}
fn texts(c: &Value) -> String { match c { Value::String(s) => s.clone(), Value::Array(l) => l.iter().filter(|x| x["type"] == "text").map(|x| text(x, "text")).collect::<Vec<_>>().join("\n\n"), _ => String::new() } }
fn safe(s: &str) -> String { re!(ODD, r"[^\p{L}\p{N}._ -]+"); let s = ODD.replace_all(s, "-"); let s = cut(s.trim_start_matches(['.', ' ', '-']).trim_end_matches(['.', ' ']), 80); if s.is_empty() { "file".into() } else { s } }
fn low(s: &str) -> String { s.replace('\\', "/").to_lowercase() }
/// Tokenling's own agents, and anything that ran in a throwaway folder, aren't chats of yours. Calls are.
fn ours(first: &str, cwd: &str, root: &Path) -> bool { re!(AGENT, r"^(Plan this task for this project\.|Do this task in this project\.|You are QA\.|They (typed|said):|Someone else did this work)"); re!(TEMP, r"/appdata/local/temp/|^(/private)?/(tmp|var/folders)/"); let (c, r) = (low(cwd), low(&root.to_string_lossy())); AGENT.is_match(first) || TEMP.is_match(&format!("{c}/")) || (!c.is_empty() && format!("{c}/").starts_with(&format!("{r}/")) && !c.ends_with("/call")) }
fn walk(d: &Path) -> Vec<PathBuf> { let mut o = vec![]; for e in fs::read_dir(d).into_iter().flatten().flatten() { let Ok(t) = e.file_type() else { continue }; if t.is_symlink() { continue; } if t.is_dir() { o.extend(walk(&e.path())); } else { o.push(e.path()); } } o }
fn when(v: &Value) -> i64 { v.as_str().and_then(parsed).unwrap_or(0) }
fn num(e: &Value, k: &str) -> i64 { e[k].as_i64().or_else(|| e[k].as_f64().map(|x| x as i64)).unwrap_or(0) }
fn line(m: &Value) -> String { json!({ "at": num(m, "at"), "who": m["who"], "text": m["text"] }).to_string() + "\n" }
fn title(e: &Value) -> &str { ["named", "title", "first"].iter().map(|k| text(e, k)).find(|x| !x.is_empty()).unwrap_or("Chat") }
/// The nested name of a file inside a folder, with every part made harmless.
fn under(d: PathBuf, p: &str) -> PathBuf { p.split(['/', '\\']).filter(|x| !x.is_empty()).fold(d, |d, x| d.join(safe(x))) }
fn put(f: &Path, s: &str) -> Res<()> { fs::create_dir_all(f.parent().unwrap()).and_then(|_| fs::write(f, s)).map_err(es) }

/// Which of your projects a chat belongs to: by its folder, whoever the Windows user was, or by the copy Orca made of it.
pub fn owner(cwd: &str, l: &[Value]) -> String {
    re!(USER, r"^[a-z]:/users/[^/]+"); re!(COPY, r"/workspaces/([^/]+)"); let norm = |s: &str| USER.replace(low(s).trim_end_matches('/'), "~").into_owned(); let c = norm(cwd); if c.is_empty() { return String::new(); } let mut best: (usize, &str) = (0, "");
    for p in l { for f in folders(p).iter().map(|d| norm(d)) { if (c == f || c.starts_with(&format!("{f}/"))) && f.len() > best.0 { best = (f.len(), text(p, "name")); } } } if best.0 > 0 { return best.1.into(); }
    COPY.captures(&c).and_then(|m| l.iter().find(|x| text(x, "name").to_lowercase() == m[1])).map(|p| text(p, "name").to_string()).unwrap_or_default()
}

pub struct In { root: PathBuf, dir: PathBuf, chats: PathBuf, index: Mutex<Option<Map<String, Value>>>, writing: Mutex<()>, busy: AtomicBool, closing: AtomicBool }
/// The index is only locked for a moment, so the list opens while years of chats are still being read.
#[derive(Clone)]
pub struct History(pub Arc<In>);

impl History {
    pub fn new(root: &Path, chats: Option<&Path>) -> Self { History(Arc::new(In { root: root.into(), dir: root.join("history"), chats: chats.map(PathBuf::from).unwrap_or_else(chats_dir), index: Mutex::new(None), writing: Mutex::new(()), busy: AtomicBool::new(false), closing: AtomicBool::new(false) })) }
    /// Reads what is new now and every five minutes. changed: the list has grown, or the reading is done.
    pub fn start(&self, changed: impl Fn() + Send + 'static) {
        self.0.busy.store(true, SeqCst); let w = Arc::downgrade(&self.0); thread::spawn(move || { let mut wait = 1500; loop { let from = Instant::now(); while from.elapsed() < Duration::from_millis(wait) { thread::sleep(Duration::from_millis(300)); if w.upgrade().is_none_or(|i| i.closing.load(SeqCst)) { return; } } wait = 300_000; let Some(i) = w.upgrade() else { return }; let h = History(i); h.sync(&changed); h.0.busy.store(false, SeqCst); changed(); } });
    }
    pub fn stop(&self) { self.0.closing.store(true, SeqCst); }
    pub fn busy(&self) -> bool { self.0.busy.load(SeqCst) }
    fn f(&self, p: &str) -> PathBuf { self.0.dir.join(p) }
    fn mine(&self, id: &str) -> PathBuf { self.f("chats").join(format!("{id}.jsonl")) }
    fn ix<T>(&self, f: impl FnOnce(&mut Map<String, Value>) -> T) -> T { let mut g = self.0.index.lock().unwrap(); f(g.get_or_insert_with(|| load(&self.f("index.json")).and_then(|v| v.as_object().cloned()).unwrap_or_default())) }
    fn save(&self) -> Res<()> {
        let _one = self.0.writing.lock().unwrap(); fs::create_dir_all(self.f("chats")).map_err(es)?; let s = self.ix(|m| serde_json::to_string(m)).map_err(es)?; let n = self.f("index.json.new"); fs::write(&n, s).and_then(|_| fs::rename(&n, self.f("index.json"))).map_err(es)?;
        let day = |c: &Value| chrono::DateTime::from_timestamp_millis(num(c, "at")).filter(|_| num(c, "at") != 0).map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(); let l: Vec<String> = self.list("").iter().map(|c| { let of = text(c, "of"); format!("- {} | {}{}{of} | {} | {} | chats/{}.jsonl", day(c), text(c, "src"), if of.is_empty() { "" } else { " " }, text(c, "title"), text(c, "cwd"), safe(text(c, "id"))) }).collect(); fs::write(self.f("list.md"), l.join("\n") + "\n").map_err(es)
    }
    /// Only what is new in each chat file is read. "out" is how much of our own copy is sure, so a crash halfway never doubles a line.
    pub fn sync(&self, tell: &dyn Fn()) -> usize {
        re!(CHAT, r"^[A-Za-z0-9_-]+\.jsonl$"); let _ = fs::create_dir_all(self.f("chats")); let (mut n, mut saved) = (0, Instant::now()); let keep = || if let Err(e) = self.save() { eprintln!("history: {e}"); };
        for d in fs::read_dir(&self.0.chats).into_iter().flatten().flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())) { let dir = d.file_name().to_string_lossy().into_owned(); for x in fs::read_dir(d.path()).into_iter().flatten().flatten() { let name = x.file_name().to_string_lossy().into_owned(); if !CHAT.is_match(&name) { continue; }
            if self.0.closing.load(SeqCst) { if n > 0 { keep(); } return n; } match self.read(&dir, &name, &x.path()) { Ok(true) => n += 1, Ok(false) => {} Err(e) => eprintln!("history: {name} {e}") } if n > 0 && saved.elapsed() > Duration::from_secs(3) { keep(); saved = Instant::now(); tell(); } } }
        if n > 0 { keep(); } n
    }
    fn read(&self, dir: &str, name: &str, src: &Path) -> Res<bool> {
        let id = &name[..name.len() - 6]; let size = fs::metadata(src).map_err(es)?.len() as i64; let old = self.ix(|m| m.get(id).cloned()); if old.as_ref().is_some_and(|e| (num(e, "off") >= size || yes(&e["skip"])) && e["dir"] == dir) { return Ok(false); }
        let mut e = old.filter(|e| num(e, "off") <= size).unwrap_or_else(|| json!({ "src": "code", "dir": dir, "title": "", "at": 0, "start": 0, "n": 0, "off": 0, "out": 0 })); let mut off = num(&e, "off"); let mut out: Vec<Value> = vec![];
        let mut h = fs::File::open(src).map_err(es)?; h.seek(SeekFrom::Start(off as u64)).map_err(es)?; let mut r = BufReader::with_capacity(1 << 18, h); let mut b = vec![]; loop { b.clear(); let got = r.read_until(b'\n', &mut b).map_err(es)?; if got == 0 || b.last() != Some(&b'\n') { break; } off += got as i64; take(&mut e, &b[..got - 1], &mut out); if yes(&e["skip"]) { break; } }
        e["off"] = json!(off); if !yes(&e["skip"]) && !out.is_empty() { let m = self.mine(id); if let Ok(f) = fs::OpenOptions::new().write(true).open(&m) { f.set_len(num(&e, "out") as u64).map_err(es)?; } let s: String = out.iter().map(line).collect(); fs::OpenOptions::new().append(true).create(true).open(&m).and_then(|mut f| f.write_all(s.as_bytes())).map_err(es)?; e["out"] = json!(fs::metadata(&m).map_err(es)?.len()); e["n"] = json!(num(&e, "n") + out.len() as i64); } self.ix(|m| m.insert(id.into(), e)); Ok(true)
    }
    fn put(&self, id: &str, mut o: Value, l: Vec<Value>) -> Res<usize> {
        let l: Vec<Value> = l.into_iter().map(|mut m| { m["text"] = json!(clean(text(&m, "text"))); m }).filter(|m| !text(m, "text").is_empty()).collect(); if l.is_empty() { return Ok(0); } let id = safe(id); put(&self.mine(&id), &l.iter().map(line).collect::<String>())?;
        o["title"] = json!(flat(text(&o, "title"), 120)); o["first"] = json!(flat(text(l.iter().find(|m| m["who"] == "you").unwrap_or(&l[0]), "text"), 120)); o["start"] = l[0]["at"].clone(); o["at"] = json!(l.iter().map(|m| num(m, "at")).max()); o["n"] = json!(l.len()); if o["of"].is_null() { o.as_object_mut().unwrap().shift_remove("of"); } self.ix(|m| m.insert(id, o)); Ok(1)
    }
    /// The export from the Claude app (Settings, Privacy, Export data): the zip files, or one of them.
    pub fn bring(&self, zips: &[PathBuf]) -> Res<Value> {
        let mut n = [0; 3]; for (i, z) in zips.iter().enumerate() {
            let tmp = std::env::temp_dir().join(format!("tokenling-export-{}-{}-{i}", std::process::id(), millis())); fs::create_dir_all(&tmp).map_err(es)?; let mut c = if cfg!(windows) { let mut c = Command::new(Path::new(&std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32").join("tar.exe")); c.arg("-xf").arg(z).arg("-C").arg(&tmp); c } else { let mut c = Command::new("unzip"); c.arg("-q").arg(z).arg("-d").arg(&tmp); c };
            let ok = quiet(&mut c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status(); let from = safe(&base(&z.to_string_lossy()).trim_end_matches(".zip").to_string()); let r = match ok { Ok(s) if s.success() => walk(&tmp).iter().try_for_each(|f| self.one(f, &f.strip_prefix(&tmp).unwrap().to_string_lossy().replace('\\', "/"), &mut n, &from)), Ok(_) => Err("That file couldn’t be opened. Pick the zip from your Claude export".into()), Err(e) => Err(es(e)) }; let _ = fs::remove_dir_all(&tmp); r?;
        } self.save()?; Ok(json!({ "chats": n[0], "notes": n[1], "files": n[2] }))
    }
    fn one(&self, f: &Path, rel: &str, n: &mut [usize; 3], from: &str) -> Res<()> {
        re!(NOT, r"billing|payments|login_history|users"); re!(PROJECT, r"projects/[A-Za-z0-9_-]*([A-Za-z0-9_]{6})/"); let name = rel.rsplit('/').next().unwrap_or(""); let who = |you: bool| if you { "you" } else { "claude" }; let note = |n: &mut [usize; 3], p: &str, s: &str| -> Res<()> { if s.trim().is_empty() { return Ok(()); } put(&under(self.f("memories"), p), &hide(s))?; n[1] += 1; Ok(()) };
        if name.to_lowercase().ends_with(".md") { return note(n, &format!("{from}/{}", rel.split_once('/').map_or("", |x| x.1)), &String::from_utf8_lossy(&fs::read(f).map_err(es)?)); } if !name.to_lowercase().ends_with(".json") || NOT.is_match(name) { return Ok(()); } let Some(o) = load(f).filter(yes) else { return Ok(()) };
        if name == "conversations.json" { for c in o.as_array().into_iter().flatten() { let l = list(c, "chat_messages").iter().map(|m| { let t = texts(&m["content"]); let mut w = vec![if t.is_empty() { text(m, "text").to_string() } else { t }]; w.extend(["files", "attachments"].iter().flat_map(|k| list(m, k)).filter(|x| yes(&x["file_name"])).map(|x| format!("[File: {}]", text(x, "file_name")))); w.retain(|x| !x.is_empty()); json!({ "at": when(&m["created_at"]), "who": who(m["sender"] == "human"), "text": w.join("\n") }) }).collect(); n[0] += self.put(text(c, "uuid"), json!({ "src": "claude", "title": c["name"] }), l)?; } }
        else if rel.contains("design_chats/") { n[0] += self.put(text(&o, "uuid"), json!({ "src": "design", "title": o["title"], "of": o["project"]["name"] }), list(&o, "messages").iter().map(|m| json!({ "at": when(&m["created_at"]), "who": who(m["role"] == "user"), "text": texts(&m["content"]["content"]) })).collect())?; }
        else if name == "messages.json" {
            let names: HashMap<String, String> = load(&f.with_file_name("channels.json")).map(|c| list(&c, "claude_code_cloud").iter().map(|c| (text(c, "channel_id").into(), text(&c["content"], "name").into())).collect()).unwrap_or_default(); let mut by: Vec<(String, Vec<&Value>)> = vec![]; for m in list(&o, "claude_code_cloud").iter().filter(|m| yes(&m["text"]) && !yes(&m["deleted_at"])) { let k = format!("{}-{}", text(m, "channel_id"), cut(text(m, "created_at"), 10)); match by.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(m), None => by.push((k, vec![m])) } }
            for (k, mut l) in by { l.sort_by_key(|m| when(&m["created_at"])); let of = names.get(text(l[0], "channel_id")).cloned().unwrap_or_default(); n[0] += self.put(&k, json!({ "src": "channel", "title": "", "of": of }), l.iter().map(|m| json!({ "at": when(&m["created_at"]), "who": who(!yes(&m["author_agent_id"]) && yes(&m["author_account_uuid"])), "text": m["text"] })).collect())?; }
        } else if name == "channel_session_transcripts.json" { let mut by: Vec<(String, Vec<Value>)> = vec![]; for m in list(&o, "claude_code_cloud") { let x = texts(&m["content"]); if x.is_empty() { continue; } let v = json!({ "at": when(&m["created_at"]), "who": who(m["role"] == "user"), "text": x }); let k = text(m, "session_id"); match by.iter_mut().find(|y| y.0 == k) { Some(y) => y.1.push(v), None => by.push((k.into(), vec![v])) } } for (k, l) in by { n[0] += self.put(&k, json!({ "src": "work", "title": "" }), l)?; } }
        else if name == "channel_memory_files.json" { for m in list(&o, "claude_code_cloud") { note(n, &format!("Channels/{}/{}", text(m, "channel"), text(m, "path")), text(m, "content"))?; } }
        else if rel.starts_with("memories/") { note(n, "Claude app/Summary.md", text(&o, "conversations_memory"))?; for (k, v) in o["project_memories"].as_object().into_iter().flatten() { let c: Vec<char> = k.chars().collect(); note(n, &format!("Claude app/project {}.md", c[c.len().saturating_sub(6)..].iter().collect::<String>()), v.as_str().unwrap_or(""))?; } for m in list(&o, "memory_files") { note(n, &format!("Claude app/{}", PROJECT.replace(text(m, "path"), "project $1/")), text(m, "content"))?; } }
        else if rel.starts_with("projects/") { for d in list(&o, "docs").iter().filter(|d| yes(&d["content"])) { let p = text(&o, "name"); put(&under(self.f("files").join(safe(if p.is_empty() { "Project" } else { p })), text(d, "filename")), &word(&d["content"]))?; n[2] += 1; } } Ok(())
    }
    fn lines(&self, id: &str) -> Vec<Value> { fs::read(self.mine(&safe(id))).map(|b| String::from_utf8_lossy(&b).lines().filter_map(|x| serde_json::from_str(x).ok()).collect()).unwrap_or_default() }
    pub fn list(&self, q: &str) -> Vec<Value> {
        let q = flat(q, 80).to_lowercase(); let mut l: Vec<Value> = self.ix(|m| m.iter().filter(|(_, e)| !yes(&e["skip"]) && num(e, "n") > 0 && !ours(text(e, "first"), text(e, "cwd"), &self.0.root)).map(|(id, e)| json!({ "id": id, "src": kind(text(e, "src")), "title": title(e), "cwd": text(e, "cwd"), "of": text(e, "of"), "at": e["at"], "n": e["n"] })).collect()); l.sort_by_key(|c| std::cmp::Reverse(num(c, "at"))); if q.is_empty() { return l; } let raw = json!(q).to_string(); let raw = &raw[1..raw.len() - 1]; let quick = if raw.is_ascii() { regex::bytes::Regex::new(&format!("(?i-u){}", regex::escape(raw))).ok() } else { None };
        l.retain_mut(|c| { if ["title", "of", "cwd"].iter().any(|k| text(c, k).to_lowercase().contains(&q)) { return true; } let id = text(c, "id").to_string(); if !fs::read(self.mine(&id)).is_ok_and(|b| match &quick { Some(r) => r.is_match(&b), None => String::from_utf8_lossy(&b).to_lowercase().contains(raw) }) { return false; }
            for m in self.lines(&id) { let t = text(&m, "text"); let w = t.to_lowercase(); if let Some(i) = w.find(&q) { let i = w[..i].chars().count(); let part: String = t.chars().skip(i.saturating_sub(60)).take(160 + i.min(60)).collect(); c["hit"] = json!(format!("{}{}", if i > 60 { "..." } else { "" }, flat(&part, 220))); return true; } } false }); l
    }
    pub fn chat(&self, id: &str) -> Value { let Some(e) = self.ix(|m| m.get(id).cloned()).filter(|e| !yes(&e["skip"])) else { return Value::Null }; json!({ "id": id, "src": kind(text(&e, "src")), "title": title(&e), "cwd": text(&e, "cwd"), "of": text(&e, "of"), "at": e["at"], "file": self.mine(&safe(id)), "lines": self.lines(id) }) }
    /// Claude Code keeps notes per project. They stay where they are, so new ones show up by themselves.
    pub fn notes(&self) -> Vec<Value> {
        let place: HashMap<String, String> = self.ix(|m| { let mut o = HashMap::new(); for e in m.values() { let (d, c) = (text(e, "dir"), text(e, "cwd")); if !d.is_empty() && !c.is_empty() { o.entry(d.into()).or_insert_with(|| c.into()); } } o }); let mut out = vec![];
        let mut add = |group: &str, dir: &Path, cwd: &str| for f in walk(dir) { let n = f.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"); if !n.to_lowercase().ends_with(".md") { continue; } let Ok(t) = fs::metadata(&f).and_then(|m| m.modified()) else { continue }; out.push(json!({ "id": f, "group": group, "name": &n[..n.len() - 3], "at": t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64, "cwd": cwd })); };
        for d in fs::read_dir(&self.0.chats).into_iter().flatten().flatten().filter(|d| d.file_type().is_ok_and(|t| t.is_dir())) { let n = d.file_name().to_string_lossy().into_owned(); let w = place.get(&n).cloned().unwrap_or_default(); let m = d.path().join("memory"); if ours("", &w, &self.0.root) || !m.exists() { continue; } if w.is_empty() { let p: Vec<&str> = n.split('-').collect(); add(&p[p.len().saturating_sub(2)..].join(" "), &m, &n); } else { let b = base(&w); add(if b.is_empty() { &w } else { &b }, &m, &w); } }
        for d in fs::read_dir(self.f("memories")).into_iter().flatten().flatten() { add(&d.file_name().to_string_lossy(), &d.path(), ""); } out.sort_by_cached_key(|n| (text(n, "group").to_lowercase(), n["name"] != "MEMORY", text(n, "name").to_lowercase())); out
    }
    pub fn note(&self, id: &str) -> Value { let Some(mut n) = self.notes().into_iter().find(|n| n["id"] == id) else { return Value::Null }; let mut b = vec![]; let _ = fs::File::open(id).and_then(|f| f.take(800_000).read_to_end(&mut b)); n["text"] = json!(cut(&String::from_utf8_lossy(&b), 200_000)); n }
}
/// One line of a chat file.
fn take(e: &mut Value, b: &[u8], out: &mut Vec<Value>) {
    static HEAD: LazyLock<regex::bytes::Regex> = LazyLock::new(|| regex::bytes::Regex::new(r#""(user|assistant|ai-title|custom-title|summary|last-prompt)""#).unwrap()); if b.len() > 2_000_000 || (b.len() > 20_000 && !HEAD.is_match(&b[..600])) { return; } let Ok(j) = serde_json::from_slice::<Value>(b) else { return };
    if yes(&j["customTitle"]) { e["named"] = json!(flat(text(&j, "customTitle"), 120)); } if yes(&j["aiTitle"]) { e["title"] = json!(flat(text(&j, "aiTitle"), 120)); } if !yes(&e["cwd"]) && yes(&j["cwd"]) { e["cwd"] = j["cwd"].clone(); } if j["entrypoint"] == "sdk-cli" && num(e, "n") == 0 && out.is_empty() { e["skip"] = json!(true); return; } // a helper that a program started, not a chat of yours
    let who = text(&j, "type"); if !yes(&j["message"]) || ["isSidechain", "isMeta", "isCompactSummary", "isApiErrorMessage"].iter().any(|k| yes(&j[*k])) || !["user", "assistant"].contains(&who) { return; } let t = clean(&texts(&j["message"]["content"])); if t.is_empty() || t == "No response requested." { return; }
    let at = match when(&j["timestamp"]) { 0 => num(e, "at"), t => t }; if num(e, "start") == 0 { e["start"] = json!(at); } e["at"] = json!(num(e, "at").max(at)); if !yes(&e["first"]) && who == "user" { e["first"] = json!(flat(&t, 120)); } out.push(json!({ "at": at, "who": if who == "user" { "you" } else { "claude" }, "text": t }));
}
