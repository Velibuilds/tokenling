//! Gives a task to Claude Code and carries it through: plan, work, QA, then your yes.
//! The work happens in its own copy of the project on its own branch. Nothing is committed or pushed until you approve.
//! Your one Approve commits it, puts it on top of the newest main version and pushes that. Never forced, and agents can't push at all.
use crate::{agents::{self, chosen, think, Job, Run, CHECK, LOOK}, github, online::Online, projects::{git, git_for, git_raw, main_of, snapshot, snapshot_but, tool_text}, store::{hold, load, now, ok_id, text, STAGES}, sys::{brief, b36, cut, es, is_dir, millis, slug, write_json, Bad, Res, WORDS}, todo};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering::SeqCst}, Arc, LazyLock, Mutex, OnceLock}, thread, time::{Duration, SystemTime}};

const OURS: &str = ":(exclude).claude/settings.local.json"; // a rule file for the agents, never part of the work
const RESUME: &str = "Earlier work on this was cut off. The work so far is in this folder. Check it and finish the task.";
const ALONE: [(&str, &str); 4] = [("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never"), ("GIT_ASKPASS", ""), ("SSH_ASKPASS_REQUIRE", "never")]; // git in the background never asks you to sign in
const TRIAL: [(&str, &str); 6] = [("GIT_AUTHOR_NAME", "Tokenling"), ("GIT_AUTHOR_EMAIL", "tokenling@localhost"), ("GIT_AUTHOR_DATE", "2000-01-01T00:00:00Z"), ("GIT_COMMITTER_NAME", "Tokenling"), ("GIT_COMMITTER_EMAIL", "tokenling@localhost"), ("GIT_COMMITTER_DATE", "2000-01-01T00:00:00Z")]; // always the same, so the same work is stored once
macro_rules! re { ($s:expr) => {{ static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap()); &*R }}; }
type R<T = ()> = Result<T, Bad>;
pub type Task = Arc<Mutex<Value>>;

/// Files that look like a secret never go out.
pub fn secret(f: &str) -> bool {
    let l = f.to_lowercase(); let part = |p: &str| l.match_indices(p).filter(|(i, _)| *i == 0 || l.as_bytes()[i - 1] == b'/').map(|(i, _)| l[i + p.len()..].to_string()).collect::<Vec<_>>();
    part(".env").iter().any(|r| r.is_empty() || (r.starts_with('.') && !r.starts_with(".example"))) || ["creds", "credential", "password"].iter().any(|x| l.contains(x)) || [".pem", ".p12", ".jks", ".keystore"].iter().any(|x| l.ends_with(x)) || !part("id_rsa").is_empty() || (l.ends_with(".json") && (l.contains("service-account") || l.contains("serviceaccount")))
}
fn short(s: &str, n: usize) -> String { if s.chars().count() <= n { return s.into(); } let c = cut(s, n); format!("{}...", c.rfind(char::is_whitespace).map(|i| c[..i].trim_end().to_string()).unwrap_or(c)) }
fn end(s: &str, n: usize) -> String { s.chars().skip(s.chars().count().saturating_sub(n)).collect() }
/// The end of a longer text, from the start of a word.
fn last(s: &str, n: usize) -> String { let e = end(s, n); if e.len() == s.len() || s[..s.len() - e.len()].ends_with(char::is_whitespace) { return e; } e.split_once(char::is_whitespace).map_or(e.clone(), |x| x.1.trim_start().into()) }
fn list(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
/// The task with every change asked for since, so QA checks against what you want now.
fn want(t: &Value) -> String { let n = list(&t["notes"]); format!("{}{}", text(t, "ask"), if n.is_empty() { String::new() } else { format!("\n\nLater the person also asked for this, and where it differs it replaces the above:\n{}", n.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n")) }) }
fn bare(u: &str) -> String { u.trim_start_matches("https://").trim_start_matches("http://").to_string() }
fn passed(s: &str) -> bool { re!(r"(?i)VERDICT:\s*PASS\W*$").is_match(s.trim()) }
/// For a project with Rust code: how an agent can build and test it. Bundled with other commands it is refused.
fn cargo(wd: &str) -> String { let l = git(wd, &["ls-files", "--", "Cargo.toml", "*/Cargo.toml"]).unwrap_or_default(); if l.is_empty() { return String::new(); } format!("\n\nRust: you may run cargo build, cargo check, cargo test and cargo clippy. Run each as a command of its own, from the project folder, with --manifest-path and --bins if you need them. With cd, pipes, variables or other commands around it, it is refused. Crates: {}", l.lines().take(8).collect::<Vec<_>>().join(", ")) }
/// The answered card of a job you said no to.
fn refused(a: &Value) -> bool { a["kind"] == "Code" && a["answer"] == "no" }
/// A fingerprint of the work in a copy, so an edit after you were asked is noticed too, not only a new or missing file.
fn print_of(wd: &str) -> Res<String> { snapshot_but(wd, ".claude/settings.local.json") }

type Hook<A, B> = OnceLock<Box<dyn Fn(A) -> B + Send + Sync>>;
pub struct In { pub root: PathBuf, changed: Box<dyn Fn() + Send + Sync>, pub over: Hook<Value, ()>, pub past: Hook<Value, String>, /** Only for the tests: a named moment, to see what happens when the app is closed right there. */ pub pause: Hook<(&'static str, Value), ()>, live: Mutex<HashMap<String, (Arc<Job>, Task)>>, picking: Mutex<()>, lines: Mutex<HashMap<String, Arc<Mutex<()>>>>, /** Cards whose work is not in, with the main version that was compared. */ tried: Mutex<HashMap<String, String>>, closing: AtomicBool, every: Duration, at: AtomicU64, online: Box<dyn Online> }
#[derive(Clone)]
pub struct Runner(pub Arc<In>);

impl Runner {
    pub fn new(root: &Path, online: Box<dyn Online>, every: Duration, changed: impl Fn() + Send + Sync + 'static) -> Self { Runner(Arc::new(In { root: root.into(), changed: Box::new(changed), over: OnceLock::new(), past: OnceLock::new(), pause: OnceLock::new(), live: Default::default(), picking: Mutex::new(()), lines: Default::default(), tried: Default::default(), closing: AtomicBool::new(false), every, at: AtomicU64::new(0), online })) }
    fn moment(&self, n: &'static str, t: &Task) { if let Some(f) = self.0.pause.get() { let v = t.lock().unwrap().clone(); f((n, v)); } }
    fn p(&self, a: &str) -> PathBuf { self.0.root.join(a) }
    pub fn dir(&self, id: &str) -> PathBuf { self.p("tasks").join(id) }
    fn waiting(&self, id: &str) -> PathBuf { self.p("approvals/waiting").join(format!("{id}.json")) }
    fn replied(&self, id: &str) -> PathBuf { self.p("approvals/answered").join(format!("{id}.json")) }
    pub fn read(&self, id: &str) -> Res<Value> { if !ok_id(id) { return Err("No such task".into()); } load(&self.p("tasks").join(format!("{id}.json"))).filter(|t| t.is_object()).ok_or_else(|| "No such task".into()) }
    fn copy(&self, t: &Value) -> String { let d = text(t, "dir"); if d.is_empty() { self.p("work").join(text(t, "id")).to_string_lossy().into_owned() } else { d.into() } }
    /// `null` takes a field out again.
    pub fn save(&self, t: &Task, o: Value) { { let mut t = t.lock().unwrap(); self.put(&mut t, o); } (self.0.changed)(); }
    fn put(&self, t: &mut Value, o: Value) { if let (Some(m), Value::Object(o)) = (t.as_object_mut(), o) { for (k, v) in o { if v.is_null() { m.shift_remove(&k); } else { m.insert(k, v); } } m.insert("updated".into(), json!(now())); } if let Err(e) = write_json(&self.p("tasks").join(format!("{}.json", text(t, "id"))), t) { eprintln!("task: {e}"); } }
    pub fn ids(&self) -> Vec<String> { let mut l: Vec<_> = fs::read_dir(self.p("tasks")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(String::from)).collect(); l.sort(); l }
    pub fn is_live(&self, id: &str) -> bool { self.0.live.lock().unwrap().contains_key(id) }
    pub fn running(&self) -> usize { self.0.live.lock().unwrap().len() }

    /// Work that was cut off when the app closed is marked, not silently restarted. What you had already approved is carried through.
    pub fn recover(&self) {
        for id in self.ids() { let Ok(v) = self.read(&id) else { continue }; if v["runner"] != json!(true) || self.is_live(&id) { continue; } let stage = text(&v, "stage").to_string(); let check = v["check"].is_object(); let t: Task = Arc::new(Mutex::new(v));
            if STAGES[..4].contains(&&*stage) { self.save(&t, json!({ "stage": "stopped", "step": "Tokening was closed while this was running", "cut": true })); } else if stage == "waiting" {
                // Closed in the middle of Ask me again: the card is back already, so the old No is taken away and not used again.
                if load(&self.waiting(&id)).is_some() && load(&self.replied(&id)).is_some_and(|a| refused(&a)) { let _ = fs::remove_file(self.replied(&id)); self.relabel(&t); } else if self.replied(&id).exists() { self.answered(&id); } else { self.relabel(&t); }
            } else if check { self.watch(t); } else if stage == "stopped" && load(&self.replied(&id)).is_some_and(|a| refused(&a)) { let mut v = t.lock().unwrap().clone(); if v["refused"] != json!(true) { v["refused"] = json!(true); let _ = write_json(&self.p("tasks").join(format!("{id}.json")), &v); } } } // refused before this was noted down
        // Undo, or the fix you asked for there, that closing cut off. What is older than a day is asked again.
        for e in fs::read_dir(self.p("approvals/answered")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned(); let Some(id) = n.strip_suffix(".json").filter(|n| n.starts_with("undo-")) else { continue }; let (Some(a), Ok(v)) = (load(&e.path()), self.read(&id[5..])) else { continue };
            if text(&a, "answer").is_empty() || a["answer"] == "no" || self.waiting(id).exists() || v["undone"] == json!(true) || v["fixing"] == json!(true) || text(&v, "commit").is_empty() || (a["answer"] == "change" && v["live"] == json!(true)) { continue; }
            if crate::board::parsed(text(&a, "answeredAt")).is_some_and(|t| millis() as i64 - t < 86_400_000) { self.answered(id); } else if v["step"] == "Taking it back out" { self.offer(&v, &a["bad"], "Tokening closed while it was taking this back out. "); }
        }
    }
    pub fn create(&self, project: &str, folder: &str, ask: &str, from: Value, start: &str) -> Res<Value> {
        let ask = cut(ask.trim(), WORDS); if ask.is_empty() { return Err("Say what to do".into()); } if !is_dir(folder) { return Err("That folder isn’t there".into()); } if !Path::new(folder).join(".git").exists() { return Err("That folder isn’t a git project".into()); } if !crate::projects::has_first(folder) { return Err("This project has no first version yet. Open it in the sidebar and press Get it ready".into()); }
        let _one = self.0.picking.lock().unwrap(); let mut at = millis(); let mut id; loop { id = format!("{}-{}", slug(&ask, 32, "task"), b36(at)); if !self.dir(&id).exists() { break; } at += 1; }
        let title = short(ask.lines().next().unwrap_or("").trim_end().trim_end_matches(':').trim_end(), 80); let mut v = json!({ "id": id, "title": title, "ask": ask, "project": project, "folder": folder, "stage": "heard", "agent": "", "model": chosen(&self.0.root).name, "runner": true, "step": "Waiting for a free agent", "updated": "" });
        if !from.is_null() { v["from"] = from; } if !start.is_empty() { v["start"] = json!(start); } fs::create_dir_all(self.dir(&id)).map_err(es)?; let t: Task = Arc::new(Mutex::new(v)); self.save(&t, json!({})); drop(_one); self.next(); let v = t.lock().unwrap().clone(); Ok(v)
    }
    pub fn next(&self) {
        let _one = self.0.picking.lock().unwrap(); if self.0.closing.load(SeqCst) { return; } let free = crate::settings::at_once(&self.0.root).saturating_sub(self.running()); if free == 0 { return; }
        let mut q: Vec<_> = self.ids().iter().filter_map(|n| self.read(n).ok()).filter(|t| t["runner"] == json!(true) && t["stage"] == "heard" && !self.is_live(text(t, "id"))).collect(); q.sort_by(|a, b| text(a, "updated").cmp(text(b, "updated"))); for t in q.into_iter().take(free) { self.go(Arc::new(Mutex::new(t)), String::new()); }
    }
    fn go(&self, t: Task, note: String) { let s = self.clone(); self.go_with(t.clone(), move |job| s.carry(&t, job, note)); }
    fn go_with(&self, t: Task, run: impl FnOnce(&Arc<Job>) -> R + Send + 'static) {
        let job = Arc::new(Job::default()); let id = text(&t.lock().unwrap(), "id").to_string(); self.0.live.lock().unwrap().insert(id.clone(), (job.clone(), t.clone())); let s = self.clone();
        thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&job))).unwrap_or_else(|_| Err("something went wrong inside Tokening".into()));
            if let Err(e) = r { if !job.cut.load(SeqCst) { let yours = job.stopped(); s.save(&t, json!({ "stage": "stopped", "step": if yours { "You stopped it".into() } else { format!("Stopped: {}", cut(&e.msg, 200)) }, "cut": if yours { Value::Null } else { json!(true) } })); } } // no internet or a used up limit passes, so it can carry on
            { let mut l = s.0.live.lock().unwrap(); if l.get(&id).is_some_and(|x| Arc::ptr_eq(&x.0, &job)) { l.remove(&id); } } (s.0.changed)(); s.next(); s.ended(&t);
        });
    }
    /// When a job is done, what comes after it can be prepared.
    fn ended(&self, t: &Task) { let v = t.lock().unwrap().clone(); if v["stage"] == "done" && !v["check"].is_object() { let first = text(&v["from"], "fixes"); if v["live"] == json!(true) { if let Ok(o) = self.read(first) { if o["live"] == json!(false) && o["undone"] != json!(true) { self.save(&Arc::new(Mutex::new(o)), json!({ "live": true, "step": format!("Fixed by: {}", text(&v, "title")) })); } } } if let Some(f) = self.0.over.get() { f(v); } } }
    /// Something said while it is being built. QA checks against it, and what the builder missed is fixed after that.
    pub fn add(&self, id: &str, words: &str) -> bool {
        let j = self.0.live.lock().unwrap().get(id).map(|x| x.1.clone()); let live = j.is_some(); let Some(t) = j.or_else(|| self.read(id).ok().map(|v| Arc::new(Mutex::new(v)))) else { return false }; let ok: &[&str] = if live { &["heard", "planned", "working"] } else { &["heard"] };
        { let mut v = t.lock().unwrap(); if !ok.contains(&text(&v, "stage")) { return false; } let mut n = list(&v["notes"]); n.push(words.into()); self.put(&mut v, json!({ "notes": n })); } (self.0.changed)(); true
    }
    pub fn stop(&self, id: &str) -> bool {
        if let Some((j, _)) = self.0.live.lock().unwrap().get(id) { j.kill(); return true; }
        match self.read(id) { Ok(v) if v["runner"] == json!(true) && v["stage"] == "heard" => { self.save(&Arc::new(Mutex::new(v)), json!({ "stage": "stopped", "step": "You stopped it" })); true } _ => false }
    }
    /// Closing isn't your Stop. A running job keeps its stage on disk, so recover() marks it at the next start.
    pub fn stop_all(&self) { self.0.closing.store(true, SeqCst); for (j, t) in self.0.live.lock().unwrap().values() { if j.stopped() { self.save(t, json!({ "stage": "stopped", "step": "You stopped it" })); } j.cut.store(true, SeqCst); j.kill(); } }
    /// Your press on Carry on, for work that closing or an error cut off. It waits its turn like any other job.
    pub fn carry_on(&self, id: &str) -> bool { let Ok(v) = self.read(id) else { return false }; if v["runner"] != json!(true) || v["stage"] != "stopped" || v["cut"] != json!(true) { return false; } self.save(&Arc::new(Mutex::new(v)), json!({ "cut": false, "approved": null, "stage": "heard", "agent": "", "step": "Waiting for a free agent", "resume": RESUME })); self.next(); true }
    /// Your press on Ask me again. The card you said no to waits for you again, with the same work. Nothing is approved or sent.
    pub fn reopen(&self, id: &str) -> Res<()> {
        let one = hold(); let v = self.read(id)?; let (w, f, c) = (self.waiting(id), self.replied(id), self.copy(&v)); let card = load(&f).filter(|a| refused(a) && text(a, "id") == id);
        if v["runner"] != json!(true) { return Err("Tokening didn’t run this job itself, so it can’t ask again".into()); } if w.exists() || v["stage"] == "waiting" { return Err("It is waiting for your yes already".into()); } if v["stage"] != "stopped" || (v["refused"] != json!(true) && card.is_none()) { return Err("You didn’t say no to this one".into()); }
        if self.is_live(id) { return Err("It is still stopping. Try again in a moment".into()); } if !text(&v, "again").is_empty() { return Err("It was started again already".into()); } if todo::has(&self.0.root, id)? { return Err("It is back on your list already".into()); } if !Path::new(&c).join(".git").exists() { return Err("Its copy of the project isn’t there any more".into()); }
        let Some(mut a) = card else { return Err("Its card can’t be read any more".into()) }; if let Some(m) = a.as_object_mut() { for k in ["answer", "note", "answeredAt"] { m.shift_remove(k); } } a["updated"] = json!(now());
        // An answer always has to find the task waiting, so the task is saved first. The answered card goes last, so there is always one left.
        let mut n = v.clone(); self.put(&mut n, json!({ "stage": "waiting", "agent": "", "step": "Waiting for your yes again", "refused": null, "reason": null })); if !self.read(id).is_ok_and(|x| x["stage"] == "waiting") { return Err("The job couldn’t be saved, so nothing changed".into()); }
        if let Err(e) = write_json(&w, &a).and_then(|_| fs::remove_file(&f).map_err(es)) { let _ = fs::remove_file(&w); if !w.exists() { let _ = write_json(&self.p("tasks").join(format!("{id}.json")), &v); } return Err(format!("The card couldn’t be brought back: {e}")); }
        drop(one); self.relabel(&Arc::new(Mutex::new(n))); (self.0.changed)(); Ok(())
    }

    // ---- the steps
    fn ai(&self, t: &Task, job: &Job, wd: &str, mode: &str, allow: Vec<&str>, turns: u32, prompt: String) -> R<String> {
        let id = text(&t.lock().unwrap(), "id").to_string(); let runs = allow.contains(&CHECK[0]); let r = Run { mode, allow, turns, browser: crate::browser::has(Path::new(wd), runs), log: Some(self.dir(&id).join("log.jsonl")), ..Run::new(Path::new(wd), job, prompt) };
        let a = think(&self.0.root, r, &mut |c| if let Some(u) = c.iter().find(|x| x["type"] == "tool_use") { let n = millis(); if n.saturating_sub(self.0.at.swap(n, SeqCst)) > 700 { self.save(t, json!({ "step": tool_text(u) })); } else { self.0.at.fetch_min(n, SeqCst); } }); job.check()?; Ok(a?.text)
    }
    fn carry(&self, t: &Task, job: &Job, note: String) -> R {
        let get = || t.lock().unwrap().clone(); let v = get(); let (id, folder, start, wd) = (text(&v, "id").to_string(), text(&v, "folder").to_string(), text(&v, "start").to_string(), self.copy(&v));
        if v["making"] == json!(true) { // cut off while the copy was being made: no agent has worked in it yet, so it is made again
            let _ = fs::remove_dir_all(&wd); let _ = git(&folder, &["worktree", "remove", "-f", "-f", &wd]); let _ = git(&folder, &["branch", "-D", text(&v, "branch")]); let _ = git(&folder, &["worktree", "prune"]); self.save(t, json!({ "making": null })); }
        // Stopped between the commit and the push: the work goes back to being changes, so it is checked and asked about as a whole.
        if is_dir(&wd) { if !text(&get(), "moving").is_empty() { self.put_back(t, &wd)?; } if !text(&get(), "sent").is_empty() { self.undo(t)?; } }
        if !is_dir(&wd) {
            self.save(t, json!({ "stage": "planned", "agent": "Planner", "step": "Making a safe copy of the project" })); fs::create_dir_all(self.p("work")).map_err(es)?; let branch = format!("tokenling/{id}");
            let base = if start.is_empty() { git_raw(&folder, &["rev-parse", "HEAD"], 15, &[])? } else { if !is_dir(&start) { return Err("That earlier copy isn’t there any more".into()); } git_raw(&start, &["merge-base", &main_of(&folder), "HEAD"], 15, &[])? };
            self.save(t, json!({ "base": base, "branch": branch, "making": true, "resume": null })); git_raw(&folder, &["worktree", "add", "-b", &branch, &wd, &base], 120, &[])?;
            let mut done = json!({ "making": null }); if !start.is_empty() { self.save(t, json!({ "step": "Bringing in what was already done" })); let tree = snapshot(&start)?; git_raw(&wd, &["read-tree", "--reset", "-u", &tree], 120, &[])?; git_raw(&wd, &["reset", "-q"], 60, &[])?; done["resume"] = json!("This work was started earlier, and what was done so far is in this folder as changes that are not committed. Check it and finish the task."); } self.save(t, done); job.check()?;
        }
        let plan = self.dir(&id).join("PLAN.md"); fs::create_dir_all(self.dir(&id)).map_err(es)?;
        if !plan.exists() {
            self.save(t, json!({ "stage": "planned", "agent": "Planner", "step": "Reading the project" })); let v = get(); let past = self.0.past.get().map(|f| f(v.clone())).unwrap_or_default();
            let r = self.ai(t, job, &wd, "dontAsk", LOOK.to_vec(), 25, format!("Plan this task for this project. Do not change anything.\n\nTask:\n{}\n{}\nRead the project's own rules first (CLAUDE.md or AGENTS.md).{past} Answer with a short plan in Markdown: the goal, the files to change, the steps, how to check it works, and anything unclear with the choice you made.\n\nOnly if there is a real choice between two or more good ways, where picking wrong would be costly to undo, add one last line \"COUNCIL: \" followed by the choice in one or two sentences. Most tasks do not need this.", want(&v), if start.is_empty() { "" } else { "\nPart of it is already done in this folder: look at git status and git diff first, and plan only what is left.\n" }))?;
            let q = re!(r"(?m)^\s*COUNCIL:\s*(.+)$"); let p = match q.captures(&r) { Some(m) => { let d = self.council(t, job, &wd, m[1].trim(), &r)?; format!("{}\n\n## What the council decided\n\n{d}", q.replace_all(&r, "").trim()) } None => r }; job.check()?; fs::write(&plan, p).map_err(es)?;
        }
        let (mut round, mut fix) = (0, note);
        loop {
            let back = text(&get(), "resume").to_string(); self.save(t, json!({ "stage": "working", "agent": "Builder", "step": if !back.is_empty() { "Carrying on" } else if !fix.is_empty() { "Fixing what was asked" } else { "Starting on the plan" }, "resume": null })); let ptext = fs::read_to_string(&plan).map_err(es)?;
            let w = self.ai(t, job, &wd, "acceptEdits", LOOK.into_iter().chain(["Edit", "Write"]).chain(CHECK).collect(), 80, format!("Do this task in this project.\n\nTask:\n{}\n\nPlan:\n{ptext}\n{}{}\nFollow the project's own rules. Change only what the task needs. Do not commit or push. Finish with two or three plain sentences saying what changed for someone using it.{}", want(&get()), if fix.is_empty() { String::new() } else { format!("\nThe work so far is already in this folder. Change this now:\n{fix}\n") }, if back.is_empty() { String::new() } else { format!("\n{back}\n") }, cargo(&wd)))?;
            let ch = self.changes(&wd)?; self.save(t, json!({ "summary": last(&w, 1200) })); if ch.is_empty() { self.save(t, json!({ "stage": "done", "agent": "", "step": format!("Nothing needed changing. {}", cut(&w, 200)) })); return Ok(()); }
            self.save(t, json!({ "stage": "qa", "agent": "QA", "step": "Checking the work" })); let (seen, print) = (self.seen(&wd, &ch), print_of(&wd).ok());
            let q = self.ai(t, job, &wd, "dontAsk", LOOK.into_iter().chain(CHECK).collect(), 40, format!("You are QA. Someone else did this work and you have not seen it before. Do not change any files.\n\nTask:\n{}\n\nThe plan was:\n{ptext}\n\nLook at the changes with git diff and git status. Review twice, in this order. First, only against the task and plan: is everything asked for there, and nothing extra? Then the quality: do they follow the project's rules, read clearly, hold up on mobile and with Arabic if there is a screen, and that lint, types, tests and build pass where the project has them. Say which checks you ran and which you could not.{}\n\nEnd with one line, exactly \"VERDICT: PASS\" or \"VERDICT: FAIL\", and before it a short list of what you found.{}{seen}", want(&get()), if get()["approved"].is_object() { " This was approved before, and only joined with a newer main version since: fail it only for a problem you found, never for a check you were not allowed to run." } else { "" }, cargo(&wd)))?;
            let ch = self.as_it_was(&wd, print.as_deref())?; round += 1; fs::write(self.dir(&id).join(format!("QA-{round}.md")), &q).map_err(es)?; let ok = passed(&q); if ok && round == 1 && self.fits(&get(), &wd, &ch, print.as_deref()) { return self.fitted(t, &wd, &ch); } if ok || round >= 2 { return self.ask_you(t, &ch, ok, &q); } fix = format!("QA found these problems:\n{q}");
        }
    }
    /// Tests and builds can leave files behind, such as a Cargo.lock. What a check made or changed in the copy is taken out again, so you are asked about the work that was checked. Gives back what is changed now.
    fn as_it_was(&self, wd: &str, print: Option<&str>) -> R<Vec<String>> {
        if let (Some(a), Ok(b)) = (print, print_of(wd)) { if a != b {
            let d = git_raw(wd, &["diff-tree", "-r", "-z", "--no-renames", "--name-status", a, &b], 60, &[])?; let l: Vec<_> = d.split('\0').collect(); let mut back = vec![];
            for x in l.chunks_exact(2) { if x[0] == "A" { let _ = fs::remove_file(Path::new(wd).join(x[1])); } else { back.push(x[1]); } }
            let from = format!("--source={a}"); for c in back.chunks(50) { let mut g = vec!["--literal-pathspecs", "restore", &from, "--worktree", "--"]; g.extend(c); git_raw(wd, &g, 60, &[])?; }
        } } self.changes(wd)
    }
    /// Work you approved, which an agent only joined with a newer main version. Your one yes still counts when QA passed it the first time, nothing but the files you said yes to changed, and you asked for nothing else since.
    fn fits(&self, v: &Value, wd: &str, ch: &[String], print: Option<&str>) -> bool {
        let y = &v["approved"]; let files = list(&y["files"]); y.is_object() && y["notes"] == json!(list(&v["notes"]).len()) && ch.iter().all(|f| files.contains(f)) && self.changes(wd).is_ok_and(|n| n == ch) && print.is_some() && print_of(wd).ok().as_deref() == print
            && load(&self.replied(text(v, "id"))).is_some_and(|a| a["answer"] == "approve") && !ch.iter().any(|f| fs::read(Path::new(wd).join(f)).is_ok_and(|b| re!(r"(?m)^(<<<<<<<|>>>>>>>)( |\r?$)").is_match(&String::from_utf8_lossy(&b))))
    }
    /// The answer on disk now names the work as it is, so closing the app after this carries on with it.
    fn fitted(&self, t: &Task, wd: &str, ch: &[String]) -> R {
        let (id, folder) = { let v = t.lock().unwrap(); (text(&v, "id").to_string(), text(&v, "folder").to_string()) }; let mut a = load(&self.replied(&id)).ok_or("Your answer can’t be read any more")?; a["files"] = json!(ch); a["print"] = json!(print_of(wd)?); write_json(&self.replied(&id), &a)?;
        self.save(t, json!({ "stage": "waiting", "agent": "", "approved": null, "step": "QA passed" })); let l = self.line(&folder); let _one = l.lock().unwrap(); self.send(t, &a).or_else(|e| if e.full.is_some() { self.ask_again(t, &a, "git could not finish", &e) } else { Err(e) })
    }
    /// Claude looks at the changes itself. Another AI gets them in words.
    fn seen(&self, wd: &str, ch: &[String]) -> String { if chosen(&self.0.root).id == "claude" { return String::new(); } format!("\n\nThe changes, from git (new files are only named, open them to read them):\n{}\n\n{}", ch.join("\n"), cut(&git(wd, &["diff", "HEAD", "--", ".", OURS]).unwrap_or_default(), 60000)) }
    /// For a hard choice: three advisors who can't see each other's answers, then one who decides and says who disagreed.
    fn council(&self, t: &Task, job: &Job, wd: &str, q: &str, plan: &str) -> R<String> {
        self.save(t, json!({ "agent": "Council", "step": format!("Three advisors on: {}", cut(q, 80)) })); let v = t.lock().unwrap().clone(); let (id, ask) = (text(&v, "id"), text(&v, "ask")); let one = |p: String| think(&self.0.root, Run { turns: 12, ..Run::new(Path::new(wd), job, p) }, &mut |_| {}).map(|a| a.text);
        let seats = [("Skeptic", "Question the premise. What if neither option is needed, or the simplest thing is enough?"), ("Pragmatist", "Care about what ships soonest, is easiest to look after and suits the people using it."), ("Critic", "Look for how each option breaks: edge cases, data loss, security, cost later.")];
        let said: Vec<Res<String>> = thread::scope(|s| { let l: Vec<_> = seats.iter().map(|(n, how)| { let one = &one; s.spawn(move || one(format!("You are the {n} on a council of advisors. {how}\n\nThe choice:\n{q}\n\nThe task:\n{ask}\n\nLook at the project only as far as you need to. Give your pick, your best reason and the biggest risk, in under 120 words.")).map(|x| format!("### {n}\n{x}"))) }).collect(); l.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("An advisor stopped".into()))).collect() }); job.check()?;
        let words = said.into_iter().collect::<Res<Vec<_>>>()?.join("\n\n"); self.save(t, json!({ "step": "The council is deciding" }));
        let d = one(format!("You chair a council. Decide this choice.\n\nThe choice:\n{q}\n\nThe task:\n{ask}\n\nThe first plan:\n{plan}\n\nThe advisors, who did not see each other:\n{words}\n\nWrite: the decision in one sentence, why, the strongest disagreement and how the plan should handle it. Under 150 words. Do not just count votes."))?; job.check()?;
        fs::write(self.dir(id).join("COUNCIL.md"), format!("# {q}\n\n{words}\n\n### Decision\n{d}\n")).map_err(es)?; let c = cut(d.replace(['#', '*'], "").trim(), 400); self.save(t, json!({ "council": c })); let did = format!("council-{}", end(id, 60)); let first = re!(r"[.!?]\s").find(&c).map(|m| c[..m.start() + 1].to_string()).unwrap_or(c);
        let _ = write_json(&self.p("decisions").join(format!("{did}.json")), &json!({ "id": did, "text": cut(&first, 120), "status": "active", "project": v["project"], "by": "Council", "updated": now() })); Ok(d)
    }
    pub fn changes(&self, wd: &str) -> R<Vec<String>> { self.changes_in(wd, &[]) }
    fn changes_in(&self, wd: &str, env: &[(&str, &str)]) -> R<Vec<String>> { Ok(git_raw(wd, &["status", "--porcelain", "--untracked-files=all", "--", ".", OURS], 15, env)?.lines().filter(|l| l.len() > 3).map(|l| { let l = &l[3..]; let l = l.strip_prefix('"').unwrap_or(l); let l = l.strip_suffix('"').unwrap_or(l); l.rsplit(" -> ").next().unwrap_or(l).to_string() }).collect()) }
    /// Where your Approve puts it, said before you press.
    fn goes(&self, t: &Task) -> String {
        let f = text(&t.lock().unwrap(), "folder").to_string(); let url = git(&f, &["remote", "get-url", "origin"]).unwrap_or_default(); if url.is_empty() { return "Approve puts this in the main version on your computer.".into(); } let r = self.0.online.repo(&url); let site = if r.is_empty() { String::new() } else { self.0.online.site(&r) };
        { let mut v = t.lock().unwrap(); if site.is_empty() { v.as_object_mut().map(|m| m.shift_remove("site")); } else { v["site"] = json!(site); } } if site.is_empty() { "Approve puts this in the main version online.".into() } else { format!("Approve puts this live on {}.", bare(&site).trim_end_matches('/')) }
    }
    fn ask_you(&self, t: &Task, ch: &[String], pass: bool, qa: &str) -> R {
        let goes = self.goes(t); let v = t.lock().unwrap().clone(); let (id, sum, council) = (text(&v, "id"), text(&v, "summary"), text(&v, "council")); let again = if v["joined"] == json!(true) { "The main version had changed in the same place, so look at it once more. " } else { "" }; let print = print_of(&self.copy(&v)).ok(); let _ = fs::remove_file(self.replied(id));
        // An answer always has to find the task waiting, so the task is saved first.
        self.save(t, json!({ "stage": "waiting", "agent": "", "approved": null, "step": if pass { "QA passed" } else { "QA still has notes" } }));
        write_json(&self.waiting(id), &json!({ "id": id, "title": format!("Put live: {}", text(&v, "title")), "kind": "Code", "live": true, "project": v["project"], "detail": format!("{goes} {again}{} file{} changed. {} {}", ch.len(), if ch.len() == 1 { "" } else { "s" }, if pass { "QA passed." } else { "QA still has notes, read them first." }, brief(sum, 260)), "more": format!("{goes}\n\n{sum}{}\n\nFiles:\n{}\n\nQA:\n{qa}", if council.is_empty() { String::new() } else { format!("\n\nCouncil:\n{council}") }, ch.join("\n")), "files": ch, "print": print, "urgent": !pass, "updated": now() }))?; (self.0.changed)(); Ok(())
    }
    /// A card from before Approve went all the way says so now, before you press it.
    fn relabel(&self, t: &Task) { let (s, t) = (self.clone(), t.clone()); thread::spawn(move || { let id = text(&t.lock().unwrap(), "id").to_string(); let f = s.waiting(&id); if load(&f).is_none_or(|a| a["live"] == json!(true)) { return; } let g = s.goes(&t); let one = hold(); let Some(mut a) = load(&f) else { return }; a["title"] = json!(format!("Put live: {}", text(&t.lock().unwrap(), "title"))); a["live"] = json!(true); a["detail"] = json!(format!("{g} {}", text(&a, "detail"))); a["more"] = json!(format!("{g}\n\n{}", text(&a, "more"))); if a["first"].is_object() { let b = a["first"].clone(); a["first"] = json!({ "detail": format!("{g} {}", text(&b, "detail")), "more": format!("{g}\n\n{}", text(&b, "more")) }); } if f.exists() { let _ = write_json(&f, &a); } drop(one); (s.0.changed)(); }); }

    // ---- work that reached the main version another way while its card waits
    /// Approved work that couldn't go into your own folder, because that had unsaved work or was on another branch. Once it can, it does.
    fn held(&self) {
        for id in self.ids() {
            let Ok(v) = self.read(&id) else { continue }; let (held, f) = (text(&v, "held").to_string(), text(&v, "folder")); if held.is_empty() || v["stage"] != "done" || self.is_live(&id) || self.0.closing.load(SeqCst) { continue; } let main = git(f, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default(); let l = self.line(f); let Ok(one) = l.try_lock() else { continue };
            if !main.is_empty() && git(f, &["merge-base", "--is-ancestor", &held, "HEAD"]).is_ok() { let t = Arc::new(Mutex::new(v.clone())); self.save(&t, json!({ "live": true, "held": null, "commit": held, "step": "In the main version on your computer." })); self.ended(&t); continue; }
            if main.is_empty() || main == text(&v, "branch") || !is_dir(self.copy(&v)) || !git(f, &["status", "--porcelain", "-uno"]).is_ok_and(|x| x.is_empty()) || !load(&self.replied(&id)).is_some_and(|a| a["answer"] == "approve") { continue; }
            self.save(&Arc::new(Mutex::new(v)), json!({ "stage": "waiting", "live": null, "held": null, "sent": held, "step": "Your own folder is ready for it now" })); drop(one); self.answered(&id);
        }
    }
    /// Closes the cards whose work is already in. Any doubt leaves a card exactly as it is, and says nothing.
    pub fn already(&self) {
        self.held();
        let mut mains: HashMap<String, String> = HashMap::new(); let ids: Vec<_> = fs::read_dir(self.p("approvals/waiting")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(String::from)).collect();
        for id in ids {
            if self.0.closing.load(SeqCst) { return; } let Some(was) = self.unanswered(&id) else { continue }; let folder = text(&was.0, "folder").to_string(); let main = mains.entry(folder).or_insert_with_key(|f| self.main_now(f).unwrap_or_default()).clone(); if main.is_empty() { continue; }
            let key = format!("{} {main}", text(&was.1, "updated")); if self.0.tried.lock().unwrap().get(&id) == Some(&key) { continue; }
            match self.is_in(&was.0, &was.1, &main) { Ok(true) => self.close(&id, &was), Ok(false) => { self.0.tried.lock().unwrap().insert(id, key); } Err(_) => {} }
        }
    }
    /// A job that only waits for your yes, and its card.
    fn unanswered(&self, id: &str) -> Option<(Value, Value)> {
        let (v, a) = (self.read(id).ok()?, load(&self.waiting(id))?); let none = |x: &Value| x.is_null() || x == "";
        (v["runner"] == json!(true) && v["stage"] == "waiting" && text(&v, "id") == id && none(&v["sent"]) && none(&v["moving"]) && text(&a, "id") == id && a["kind"] == "Code" && none(&a["answer"]) && !self.replied(id).exists() && !self.is_live(id)).then_some((v, a))
    }
    /// The newest main version of a project. When something else is busy with the project, the next round is soon enough.
    fn main_now(&self, folder: &str) -> R<String> {
        let l = self.line(folder); let Ok(_one) = l.try_lock() else { return Err("busy".into()) };
        if git(folder, &["remote"])?.lines().any(|x| x == "origin") { Ok(self.newest_in(folder, &ALONE)?.1) } else { Ok(main_of(folder)) }
    }
    /// Would adding the work to the main version change nothing at all? Tried only inside git's own store, no folder is touched.
    fn is_in(&self, v: &Value, a: &Value, main: &str) -> R<bool> {
        let wd = self.copy(v); let on = || -> R { if self.0.closing.load(SeqCst) { Err("closing".into()) } else { Ok(()) } }; let files = self.changes_in(&wd, &[("GIT_OPTIONAL_LOCKS", "0")])?; let head = git_raw(&wd, &["rev-parse", "HEAD"], 15, &[])?;
        let (mut x, mut y) = (files.clone(), list(&a["files"])); x.sort(); y.sort(); if x.is_empty() || x != y || head != text(v, "base") { return Err("not what the card is about".into()); }
        on()?; let tree = snapshot_but(&wd, ".claude/settings.local.json")?; let names = git_raw(&wd, &["diff-tree", "-r", "--no-renames", "--name-only", &head, &tree], 60, &[])?; let names: Vec<_> = names.lines().map(|l| l.trim_matches('"')).collect(); if files.iter().any(|f| !names.contains(&f.as_str())) { return Err("some of the work can’t be seen".into()); }
        let work = git_raw(&wd, &["commit-tree", &tree, "-p", &head, "-m", "Trial"], 15, &TRIAL)?; let now = git_raw(&wd, &["rev-parse", &format!("{main}^{{tree}}")], 15, &[])?;
        // A project's own way of merging, or "union", can drop a change without a word. Here each of them counts as a conflict.
        let set = git_raw(&wd, &["config", "--list", "--name-only", "-z"], 15, &[])?; let mut own: Vec<_> = set.split('\0').filter(|k| k.starts_with("merge.") && k.ends_with(".driver")).collect(); if own.iter().any(|k| k.contains('=')) { return Err("can’t be switched off".into()); } own.push("merge.union.driver");
        let mut c: Vec<String> = ["-c", "merge.default=text", "-c", "merge.renormalize=false"].map(String::from).into(); for k in own { c.extend(["-c".into(), format!("{k}=false")]); } c.extend(["merge-tree", "--write-tree", "--no-messages"].map(String::from)); c.extend([format!("--merge-base={head}"), main.into(), work]);
        on()?; match git_raw(&wd, &c.iter().map(|x| x.as_str()).collect::<Vec<_>>(), 120, &[]) { Ok(tree) => Ok(tree == now), Err(e) if e.all().is_empty() => Ok(false), Err(e) => Err(e) } // a conflict fails without a word
    }
    /// Nothing is written as your answer, and the copy and the branch stay.
    fn close(&self, id: &str, was: &(Value, Value)) {
        let l = self.line(text(&was.0, "folder")); let Ok(one) = l.try_lock() else { return }; let still = hold(); if self.0.closing.load(SeqCst) || self.unanswered(id).as_ref() != Some(was) { return; }
        let mut v = was.0.clone(); self.put(&mut v, json!({ "stage": "done", "agent": "", "live": true, "step": "This is already in the main version" })); if !self.read(id).is_ok_and(|x| x["stage"] == "done") { return; }
        if fs::remove_file(self.waiting(id)).is_err() { let _ = write_json(&self.p("tasks").join(format!("{id}.json")), &was.0); return; }
        drop(still); drop(one); (self.0.changed)(); self.ended(&Arc::new(Mutex::new(v)));
    }

    // ---- after your answer
    /// The commit or the push failed after your yes. The same approval comes back with the reason, and waits for a new press.
    fn ask_again(&self, t: &Task, a: &Value, reason: &str, e: &Bad) -> R {
        let id = text(a, "id").to_string(); let mut n = a.clone(); for k in ["answer", "note", "answeredAt"] { n.as_object_mut().map(|m| m.shift_remove(k)); } let first = if a["first"].is_object() { a["first"].clone() } else { json!({ "detail": text(a, "detail"), "more": text(a, "more") }) }; let reason = if github::refused(e.all()) { "none of the GitHub accounts signed in here can push to this project. Add the right one with gh auth login" } else { reason }; let why = format!("Not sent yet: {reason}");
        let said = end(&re!(r"//[^\s/]+@").replace_all(e.all(), "//"), 4000); let _ = fs::remove_file(self.replied(&id)); // without a name or password from a web address, this also shows on the phone
        n["detail"] = json!(format!("{why}. {}", text(&first, "detail"))); n["more"] = json!(format!("{why}. Git said:\n{said}\n\n{}", text(&first, "more"))); n["first"] = first; n["yes"] = json!("Try again"); n["updated"] = json!(now()); self.save(t, json!({ "stage": "waiting", "agent": "", "step": why })); write_json(&self.waiting(&id), &n)?; (self.0.changed)(); Ok(())
    }
    /// The commit didn't happen. When the files are no longer the ones you said yes to, the card says so and asks about them as they are now.
    fn uncommitted(&self, t: &Task, a: &Value, wd: &str, reason: &str, e: &Bad) -> R {
        let (mut n, mut why, was) = (a.clone(), reason.to_string(), text(a, "print")); if let Some(x) = print_of(wd).ok().filter(|x| !was.is_empty() && x != was) { n["print"] = json!(x); why += ", and some of the files changed along the way, so look at them first"; } self.ask_again(t, &n, &why, e)
    }
    /// Nothing may be on top of the commit that wasn't sent, and the job's own branch must still end there.
    fn still(&self, v: &Value, wd: &str) -> R<bool> { let s = text(v, "sent"); Ok(git_raw(wd, &["rev-parse", "HEAD"], 15, &[])? == s && git_raw(wd, &["rev-parse", &format!("refs/heads/{}", text(v, "branch"))], 15, &[])? == s) }
    /// Takes back a commit that wasn't sent and keeps its files, so QA and the next approval see all of the work.
    fn undo(&self, t: &Task) -> R { let v = t.lock().unwrap().clone(); let wd = self.copy(&v); if !self.still(&v, &wd)? { return Err("The work changed after you were asked, so nothing was sent".into()); } git_raw(&wd, &["reset", "-q", &format!("{}~1", text(&v, "sent"))], 15, &[])?; self.save(t, json!({ "sent": null })); Ok(()) }
    /// One at a time per project, so two approvals never race for the same main version.
    fn line(&self, key: &str) -> Arc<Mutex<()>> { self.0.lines.lock().unwrap().entry(key.into()).or_default().clone() }
    /// Called after you answer on a card or on your phone. The rest happens in the background.
    pub fn answered(&self, id: &str) { if let Some(rest) = self.begin(id) { thread::spawn(rest); } }
    /// The reason for your No, kept with the stopped job. It only shows there, and the job keeps its place in the lists.
    pub fn reason(&self, id: &str) -> Res<()> {
        let _one = hold(); let (Some(a), Ok(mut v)) = (load(&self.replied(id)), self.read(id)) else { return Ok(()) }; if !refused(&a) || v["runner"] != json!(true) || v["stage"] != "stopped" { return Ok(()); } // in turn with Ask me again
        v["reason"] = a["note"].clone(); write_json(&self.p("tasks").join(format!("{id}.json")), &v)
    }
    /// Marks what your answer changes right away, and gives back the part that takes longer.
    pub fn begin(&self, id: &str) -> Option<Box<dyn FnOnce() + Send>> { if id.starts_with("undo-") { let (s, id) = (self.clone(), id.to_string()); return Some(Box::new(move || s.take_back(&id))); } self.reply(id) }
    fn reply(&self, id: &str) -> Option<Box<dyn FnOnce() + Send>> {
        let (a, v) = (load(&self.replied(id))?, self.read(id).ok()?); if v["runner"] != json!(true) || v["stage"] != "waiting" { return None; } let folder = text(&v, "folder").to_string(); let sent = !text(&v, "sent").is_empty(); let mut notes = list(&v["notes"]); let (s, t): (_, Task) = (self.clone(), Arc::new(Mutex::new(v)));
        match text(&a, "answer") {
            "no" => { let mut o = json!({ "stage": "stopped", "refused": true, "step": "You said no. The work is kept on your computer, nothing was pushed." }); if !text(&a, "note").is_empty() { o["reason"] = a["note"].clone(); } self.save(&t, o) }
            "" => {}
            "change" => { let n = text(&a, "note").to_string(); notes.push(n.clone()); self.save(&t, json!({ "notes": notes, "joined": null, "approved": null, "stage": "working", "step": format!("Your change: {}", cut(&n, 80)) })); if !sent { self.go(t, n); return None; } return Some(Box::new(move || match s.undo(&t) { Err(e) => s.save(&t, json!({ "stage": "stopped", "step": format!("Stopped: {}", cut(&e.msg, 200)) })), Ok(()) => s.go(t, n) })); }
            _ => return Some(Box::new(move || { let l = s.line(&folder); let _one = l.lock().unwrap(); if let Err(e) = s.send(&t, &a) { if e.full.is_none() || s.ask_again(&t, &a, "git could not finish", &e).is_err() { s.save(&t, json!({ "stage": "stopped", "step": format!("Not sent: {}", cut(&e.msg, 220)), "cut": true })); } } })),
        }
        None
    }
    fn commit(&self, t: &Task, wd: &str) -> R {
        self.moment("commit", t);
        let title = text(&t.lock().unwrap(), "title").to_string(); let go = || -> R { git_raw(wd, &["add", "-A"], 60, &[])?; git_raw(wd, &["reset", "-q", "--", ".claude/settings.local.json"], 15, &[])?; git_raw(wd, &["commit", "-m", &title, "-m", "Made with Tokening. Reviewed by an AI QA pass and approved by hand."], 180, &[])?; Ok(()) };
        if let Err(e) = go() { let _ = git(wd, &["reset", "-q"]); return Err(e); } self.save(t, json!({ "sent": git_raw(wd, &["rev-parse", "HEAD"], 15, &[])? })); Ok(())
    }
    fn send(&self, t: &Task, a: &Value) -> R {
        let get = || t.lock().unwrap().clone(); let v = get(); let (wd, folder) = (self.copy(&v), text(&v, "folder").to_string()); self.unlock(&wd); if !text(&v, "moving").is_empty() { self.put_back(t, &wd)?; } let now = self.changes(&wd)?; let v = get(); let rev = |r: &str| git(&wd, &["rev-parse", r]).unwrap_or_default();
        // Closed between the commit and the note about it: the commit is there, with exactly the files you said yes to.
        if text(&v, "sent").is_empty() && now.is_empty() && v["step"] == "Committing" && !text(&v, "from0").is_empty() && rev("HEAD~1") == text(&v, "from0") { self.save(t, json!({ "sent": rev("HEAD") })); }
        if !text(&get(), "sent").is_empty() { if !now.is_empty() || !self.still(&get(), &wd)? { return Err("The work changed after you were asked, so nothing was sent".into()); } } // committed last time, only the push is left
        else {
            let (mut x, mut y) = (now.clone(), list(&a["files"])); x.sort(); y.sort(); if x != y { return Err("The files changed after you were asked, so nothing was sent".into()); } let bad: Vec<_> = now.iter().filter(|f| secret(f)).cloned().collect(); if !bad.is_empty() { return Err(format!("This would publish what looks like a secret: {}", bad.join(", ")).into()); }
            let was = text(a, "print"); if !was.is_empty() { match print_of(&wd) { Ok(x) if x == was => {} Ok(_) if v["step"] == "Committing" => return self.uncommitted(t, a, &wd, "Tokening was closed before the commit was finished", &git(&wd, &["status", "--short"]).unwrap_or_default().into()), Ok(_) => return Err("The files changed after you were asked, so nothing was sent".into()), Err(e) => return self.ask_again(t, a, "the files could not be compared", &Bad::from(e)) } } // a card from before this has none
            self.save(t, json!({ "step": "Committing", "from0": git_raw(&wd, &["rev-parse", "HEAD"], 15, &[])? })); if let Err(e) = self.commit(t, &wd) { return self.uncommitted(t, a, &wd, "the commit failed", &e); }
        }
        let url = git(&folder, &["remote", "get-url", "origin"]).unwrap_or_default(); if url.is_empty() { return self.here(t, a, &wd); } self.save(t, json!({ "step": "Pushing" })); let sent = text(&get(), "sent").to_string(); let mut i = 0;
        loop {
            let (main, tip) = match self.newest(&wd) { Ok(x) => x, Err(e) => return self.ask_again(t, a, "the push failed", &e) }; self.moment("newest", t); if !tip.is_empty() && git(&wd, &["merge-base", "--is-ancestor", &sent, &tip]).is_ok() { return self.landed(t, &wd, &main, &url); } // it had arrived before the app closed
            if !tip.is_empty() && git_raw(&wd, &["rev-parse", &format!("{sent}~1")], 15, &[])? != tip { return self.join(t, a, &wd, &tip); } // main moved on, or this copy started from something that isn't online
            let Err(e) = git_raw(&wd, &["push", "origin", &format!("{sent}:refs/heads/{main}")], 300, &[]) else { return self.landed(t, &wd, &main, &url) };
            if re!(r"(?i)protected branch|GH006|GH013|rule violations").is_match(e.all()) { return self.aside(t, a, &wd, &url); } if i < 3 && self.newest(&wd).is_ok_and(|l| l.1 != tip) { i += 1; continue; } return self.ask_again(t, a, "the push failed", &e);
        }
    }
    /// The name of the main version online, and its newest commit.
    fn newest(&self, wd: &str) -> R<(String, String)> { self.newest_in(wd, &[]) }
    fn newest_in(&self, wd: &str, env: &[(&str, &str)]) -> R<(String, String)> {
        let l = git_raw(wd, &["ls-remote", "--symref", "origin", "HEAD", "refs/heads/main", "refs/heads/master"], 60, env)?; let m = re!(r"(?m)^ref: refs/heads/(\S+)\s+HEAD$").captures(&l).map(|m| m[1].to_string()); let has = |n: &str| l.lines().any(|x| x.ends_with(&format!("\trefs/heads/{n}"))); let main = m.clone().unwrap_or_else(|| if has("main") || !has("master") { "main" } else { "master" }.into()); if m.is_none() && !has(&main) { return Ok((main, String::new())); }
        git_raw(wd, &["fetch", "-q", "origin", &format!("+refs/heads/{main}:refs/remotes/origin/{main}")], 300, env)?; let tip = git_raw(wd, &["rev-parse", &format!("refs/remotes/origin/{main}")], 15, &[])?; Ok((main, tip))
    }
    /// Only the changed lines, so the same change on another version still counts as the same.
    fn print(&self, wd: &str, a: &str, b: &str) -> R<String> { use sha1::{Digest, Sha1}; let d = git_raw(wd, &["diff", "-U0", "--binary", "--no-color", "--no-ext-diff", a, b, "--", ".", OURS], 60, &[])?; let s = d.split('\n').filter(|l| !l.starts_with("@@") && !l.starts_with("index ")).collect::<Vec<_>>().join("\n"); Ok(format!("{:x}", Sha1::digest(s.as_bytes()))) }
    /// The main version changed while this waited. The work is put on top of the newest one, in its own copy, and checked again.
    fn join(&self, t: &Task, a: &Value, wd: &str, tip: &str) -> R {
        let v = t.lock().unwrap().clone(); let (id, folder, was) = (text(&v, "id").to_string(), text(&v, "folder").to_string(), text(&v, "sent").to_string()); let print = self.print(wd, &format!("{was}~1"), &was)?; git_raw(wd, &["update-ref", &format!("refs/tokenling/{id}"), &was], 15, &[])?; self.save(t, json!({ "moving": was, "step": "Adding the newest main version" })); self.moment("moving", t);
        // The same change, now on the newest version. Its fingerprint is on disk before the task moves on, so closing the app after this doesn't look like an edit.
        let mut b = a.clone(); let mut put = || -> R<Vec<String>> { let mut clash = vec![]; git_raw(wd, &["reset", "-q", "--hard", tip], 60, &[])?; if let Err(e) = git_raw(wd, &["cherry-pick", "--no-commit", &was], 60, &[]) { clash = git_raw(wd, &["diff", "--name-only", "--diff-filter=U"], 15, &[])?.lines().map(String::from).filter(|x| !x.is_empty()).collect(); if clash.is_empty() { return Err(e); } } git_raw(wd, &["reset", "-q"], 15, &[])?; if clash.is_empty() { b["print"] = json!(print_of(wd)?); write_json(&self.replied(&id), &b)?; } Ok(clash) };
        let clash = match put() { Ok(c) => c, Err(e) => { self.put_back(t, wd)?; return self.ask_again(t, a, "it could not be joined with the newest main version", &e); } };
        self.save(t, json!({ "moving": null, "sent": null, "from0": null, "base": tip })); let files = self.changes(wd)?; if files.is_empty() { self.save(t, json!({ "stage": "done", "agent": "", "live": true, "step": "This is already in the main version" })); self.tidy(t, wd); self.ended(t); return Ok(()); }
        if !clash.is_empty() { self.save(t, json!({ "stage": "working", "agent": "", "joined": true, "approved": { "files": a["files"], "notes": list(&v["notes"]).len() }, "step": "The main version changed in the same place" })); self.go(t.clone(), format!("The main version of the project changed while this waited for approval, in the same places. The work is now on top of the newest version, and git left conflict markers (<<<<<<<, =======, >>>>>>>) or both versions in: {}. Keep what both sides wanted, remove every marker and check that it works. Change nothing else.", clash.join(", "))); return Ok(()); }
        self.save(t, json!({ "stage": "qa", "agent": "QA", "step": "The main version had changed, checking the work with it" })); let (s, t2, wd, tip) = (self.clone(), t.clone(), wd.to_string(), tip.to_string());
        self.go_with(t.clone(), move |job| {
            let t = &t2; let clean = print_of(&wd).ok(); let said = s.look(t, job, &wd)?; let (pass, now) = (passed(&said), s.as_it_was(&wd, clean.as_deref())?); fs::write(s.dir(&id).join("QA-again.md"), &said).map_err(es)?; if !pass || now != files { return s.ask_you(t, &now, pass, &said); }
            s.save(t, json!({ "stage": "waiting", "agent": "", "step": "Committing", "from0": tip })); let l = s.line(&folder); let _one = l.lock().unwrap(); if let Err(e) = s.commit(t, &wd) { return s.uncommitted(t, &b, &wd, "the commit failed", &e); }
            let sent = text(&t.lock().unwrap(), "sent").to_string(); if s.print(&wd, &tip, &sent)? != print { s.undo(t)?; return s.ask_you(t, &now, true, &said); } s.send(t, &b).or_else(|e| if e.full.is_some() { s.ask_again(t, &b, "git could not finish", &e) } else { Err(e) }) // the same change you said yes to
        }); Ok(())
    }
    /// A lock that a cut off git left in our own copy. One that is in use is newer than this.
    fn unlock(&self, wd: &str) { if let Ok(p) = git(wd, &["rev-parse", "--git-path", "index.lock"]) { let f = Path::new(wd).join(p); if fs::metadata(&f).and_then(|m| m.modified()).is_ok_and(|m| SystemTime::now().duration_since(m).unwrap_or_default() > Duration::from_secs(60)) { let _ = fs::remove_file(f); } } }
    fn put_back(&self, t: &Task, wd: &str) -> R { let m = text(&t.lock().unwrap(), "moving").to_string(); git_raw(wd, &["reset", "-q", "--hard", &m], 60, &[])?; self.save(t, json!({ "sent": m, "moving": null })); Ok(()) }
    /// A fresh pair of eyes on work that was already approved.
    fn look(&self, t: &Task, job: &Job, wd: &str) -> R<String> { let ask = want(&t.lock().unwrap()); let (seen, rust) = (self.seen(wd, &[]), cargo(wd)); self.ai(t, job, wd, "dontAsk", LOOK.into_iter().chain(CHECK).collect(), 40, format!("You are QA. This work was approved, but the main version of the project changed since. The work is now on top of the newest version and you have not seen it before. Do not change any files.\n\nTask:\n{ask}\n\nLook at the changes with git diff and git status, and at the last commits with git log. Does the work still do what was asked, and does it fit what is new in the project? Run lint, types, tests and build where the project has them. Name the checks you could not run here, but only fail the work for a problem you found, never for a check you were not allowed to run. Do not commit or push.\nAnswer in under 150 words and end with one line, exactly \"VERDICT: PASS\" or \"VERDICT: FAIL\".{rust}{seen}")) }
    fn tidy(&self, t: &Task, wd: &str) { let v = t.lock().unwrap().clone(); let f = text(&v, "folder"); let _ = git_for(f, &["worktree", "remove", "--force", wd], 60, &[]); let _ = git(f, &["update-ref", "-d", &format!("refs/tokenling/{}", text(&v, "id"))]); }
    /// Your own folder follows only when it is on the main version and nothing in it is unsaved.
    fn follow(&self, folder: &str, main: &str, to: &str) -> &'static str {
        if git(folder, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default() != main { return " Your own folder is on another branch, so it stays as it is."; } if git(folder, &["status", "--porcelain", "-uno"]).unwrap_or_else(|_| "x".into()) != "" { return " Your own folder has unsaved work, so it stays as it is."; }
        if git_for(folder, &["merge", "--ff-only", "-q", to], 60, &[]).is_ok() { "" } else { " Your own folder has work of its own, so it stays as it is." }
    }
    fn landed(&self, t: &Task, wd: &str, main: &str, url: &str) -> R {
        self.moment("landed", t); let r = self.0.online.repo(url); let v = t.lock().unwrap().clone(); let (sent, site) = (text(&v, "sent").to_string(), text(&v, "site")); let own = self.follow(text(&v, "folder"), main, &format!("refs/remotes/origin/{main}"));
        let mut o = json!({ "stage": "done", "live": true, "joined": null, "approved": null, "commit": sent, "before": git(wd, &["rev-parse", &format!("{sent}~1")]).unwrap_or_default(), "sent": null, "own": own, "step": format!("{}.{own}", if site.is_empty() { "In the main version online".into() } else { format!("Live on {}", bare(site)) }), "link": if r.is_empty() { String::new() } else { format!("https://github.com/{r}/commit/{sent}") } });
        if !r.is_empty() { o["check"] = json!({ "repo": r, "main": main, "since": millis() }); } self.save(t, o); self.tidy(t, wd); if r.is_empty() { self.ended(t); } else { self.watch(t.clone()); } Ok(())
    }
    /// No online copy: the main version is the one in your own folder. Until the work is in there, it doesn't count as live.
    fn here(&self, t: &Task, a: &Value, wd: &str) -> R {
        let v = t.lock().unwrap().clone(); let (f, sent) = (text(&v, "folder"), text(&v, "sent")); let main = git(f, &["symbolic-ref", "--short", "HEAD"]).unwrap_or_default();
        if !main.is_empty() && git(f, &["status", "--porcelain", "-uno"]).is_ok_and(|x| x.is_empty()) { let tip = git_raw(f, &["rev-parse", "HEAD"], 15, &[])?; if git(f, &["merge-base", "--is-ancestor", sent, &tip]).is_err() && git_raw(wd, &["rev-parse", &format!("{sent}~1")], 15, &[])? != tip { return self.join(t, a, wd, &tip); } } // other work went in first
        let own = if main.is_empty() { " " } else { self.follow(f, &main, sent) }; if !own.is_empty() { self.save(t, json!({ "stage": "done", "live": false, "held": sent, "sent": null, "step": format!("Committed on {}.{own}", text(&v, "branch")) })); return Ok(()); }
        self.save(t, json!({ "stage": "done", "live": true, "held": null, "joined": null, "approved": null, "commit": sent, "before": git(f, &["rev-parse", &format!("{sent}~1")]).unwrap_or_default(), "sent": null, "step": "In the main version on your computer." })); self.tidy(t, wd); self.ended(t); Ok(())
    }
    /// The project itself only takes changes through a pull request. That rule stays: the work goes up on its own branch.
    fn aside(&self, t: &Task, a: &Value, wd: &str, url: &str) -> R {
        let b = text(&t.lock().unwrap(), "branch").to_string(); if let Err(e) = git_raw(wd, &["push", "-u", "origin", &b], 300, &[]) { return self.ask_again(t, a, "the push failed", &e); } let r = self.0.online.repo(url);
        self.save(t, json!({ "stage": "done", "live": false, "sent": null, "step": format!("This project only takes pull requests, so it is on {b}. Open the link to finish."), "link": if r.is_empty() { String::new() } else { format!("https://github.com/{r}/compare/{}?expand=1", b.replace('/', "%2F")) } })); self.tidy(t, wd); Ok(())
    }

    // ---- after the push: the online build
    fn watch(&self, t: Task) {
        let s = self.clone(); thread::spawn(move || {
            let v = t.lock().unwrap().clone(); let (repo, since, own, site) = (text(&v["check"], "repo"), v["check"]["since"].as_u64().unwrap_or(0), text(&v, "own"), text(&v, "site")); let base = if site.is_empty() { "In the main version online".to_string() } else { format!("Live on {}", bare(site)) }; let is = |x: &Value, k: &str| text(x, "state") == k; let every = s.0.every.as_millis() as u64;
            let (mut reached, mut tries) = (None::<u64>, 0u32); let over = |mut o: Value| { o["check"] = Value::Null; s.save(&t, o); s.ended(&t); }; let on = &s.0.online;
            loop {
                if s.0.closing.load(SeqCst) { return; } let l = match on.checks(repo, text(&v, "commit")) { Ok(l) => l, Err(e) => { // GitHub can't be reached: that says nothing about the build, so it is asked again, and less often after a while
                    tries += 1; let net = re!(r"(?i)connect|lookup|timeout|timed out|too long|network|no such host|reset by|TLS|EOF|50[0-9]|rate limit|stopped").is_match(&e); if !net && tries > 100 { return over(json!({ "step": format!("{base}. The online build couldn’t be checked.{own}") })); }
                    if tries == 12 { s.save(&t, json!({ "step": format!("{base}. GitHub can’t be reached, so the online build isn’t checked yet.{own}") })); } let until = millis() + every * if tries > 40 { 20 } else { 1 }; while millis() < until { if s.0.closing.load(SeqCst) { return; } thread::sleep(s.0.every.min(Duration::from_secs(1))); } continue; } };
                tries = 0; let old = millis().saturating_sub(since.max(*reached.get_or_insert_with(millis))); let bad: Vec<_> = l.iter().filter(|x| is(x, "bad")).cloned().collect();
                if !bad.is_empty() { let before = if text(&v, "before").is_empty() { vec![] } else { match on.checks(repo, text(&v, "before")) { Ok(l) => l, Err(_) if old < 100 * every => { thread::sleep(s.0.every); continue; } Err(_) => vec![] } }; let fresh: Vec<_> = bad.into_iter().filter(|x| !before.iter().any(|y| y["name"] == x["name"] && is(y, "bad"))).collect(); if fresh.is_empty() { return over(json!({ "step": format!("{base}. An online check fails, and it did before this too.{own}") })); } s.offer(&v, &json!(fresh), ""); return over(json!({ "live": false, "step": format!("The online build failed: {}", cut(&fresh.iter().map(|x| text(x, "name")).collect::<Vec<_>>().join(", "), 120)) })); }
                if !l.is_empty() && l.iter().all(|x| is(x, "good")) { return over(json!({ "step": format!("{base}. The online build passed.{own}") })); } if l.is_empty() && old > 12 * every { return over(json!({})); } if old > 100 * every { return over(json!({ "step": format!("{base}. The online build is still running.{own}") })); } thread::sleep(s.0.every);
            }
        });
    }
    fn offer(&self, t: &Value, bad: &Value, why: &str) { let none = bad.as_array().is_none_or(|l| l.is_empty());
        let id = format!("undo-{}", text(t, "id")); let _ = fs::remove_file(self.replied(&id)); let l = bad.as_array().into_iter().flatten().map(|x| { let k = text(x, "link"); format!("- {}{}", text(x, "name"), if k.is_empty() { String::new() } else { format!(": {k}") }) }).collect::<Vec<_>>().join("\n");
        let _ = write_json(&self.waiting(&id), &json!({ "id": id, "title": format!("{}: {}", if none { "Not undone" } else { "The online build failed" }, text(t, "title")), "kind": "Live", "project": t["project"], "yes": "Undo", "bad": bad, "detail": format!("{why}Undo takes this work back out of the main version. Change it starts an agent on what you say. No leaves it as it is."), "more": format!("{}Undo adds a commit that takes this work back out and pushes it. Nothing else is touched and nothing is lost.", if none { format!("{why}\n\n") } else { format!("What failed:\n{l}\n\n") }), "urgent": true, "updated": now() })); (self.0.changed)();
    }
    /// Your press on Undo for finished work that went well. It goes the same way as the Undo after a failed build.
    pub fn undo_done(&self, id: &str) -> Res<()> {
        let v = self.read(id)?; if v["runner"] != json!(true) || v["stage"] != "done" || v["live"] != json!(true) || text(&v, "commit").is_empty() || v["undone"] == json!(true) { return Err("There is nothing to take back out".into()); } if v["check"].is_object() { return Err("The online build is still being checked. Try again in a moment".into()); }
        let u = format!("undo-{id}"); if self.waiting(&u).exists() { return Err("It is on Your yes already".into()); } write_json(&self.replied(&u), &json!({ "id": u, "title": format!("Undo: {}", text(&v, "title")), "kind": "Live", "project": v["project"], "yes": "Undo", "bad": [], "answer": "approve", "answeredAt": now() }))?; self.answered(&u); Ok(())
    }
    /// Undo adds a commit that reverses this one. The history stays, and other people's work with it.
    fn take_back(&self, id: &str) {
        let (Some(a), Ok(v)) = (load(&self.replied(id)), self.read(&id[5..])) else { return }; let (folder, commit) = (text(&v, "folder").to_string(), text(&v, "commit").to_string()); if commit.is_empty() || v["undone"] == json!(true) || a["answer"] == "no" { return; } let t: Task = Arc::new(Mutex::new(v.clone()));
        if a["answer"] == "change" { if v["fixing"] == json!(true) { return; } let mut from = if v["from"].is_object() { v["from"].clone() } else { json!({}) }; from["fixes"] = v["id"].clone(); let names = a["bad"].as_array().into_iter().flatten().map(|x| text(x, "name")).collect::<Vec<_>>().join(", "); match self.create(text(&v, "project"), &folder, &format!("{}\n\nThis went live with \"{}\" (commit {}) and the online build failed: {names}. Find out why and fix it.", text(&a, "note"), text(&v, "title"), cut(&commit, 10)), from, "") { Ok(_) => self.save(&t, json!({ "fixing": true })), Err(e) => self.offer(&v, &a["bad"], &format!("No agent could start on it: {}. ", cut(&e, 160))) } return; }
        let l = self.line(&folder); let _one = l.lock().unwrap(); let wd = self.p("work").join(id).to_string_lossy().into_owned(); let clean = || { let _ = fs::remove_dir_all(&wd); let _ = git(&folder, &["worktree", "prune"]); }; self.save(&t, json!({ "step": "Taking it back out" })); clean();
        let local = git(&folder, &["remote", "get-url", "origin"]).unwrap_or_default().is_empty();
        let go = || -> R<String> { let (main, tip) = if local { (git(&folder, &["symbolic-ref", "--short", "HEAD"]).map_err(|_| Bad::from("Your own folder isn’t on a branch"))?, git_raw(&folder, &["rev-parse", "HEAD"], 15, &[])?) } else { self.newest(&folder)? }; if git_raw(&folder, &["log", "--format=%H", "-F", "--grep", &format!("This reverts commit {commit}"), &tip], 15, &[])?.is_empty() { fs::create_dir_all(self.p("work")).map_err(es)?; git_raw(&folder, &["worktree", "add", "--detach", &wd, &tip], 120, &[])?; git_raw(&wd, &["revert", "--no-edit", &commit], 60, &[])?; if local { let rev = git_raw(&wd, &["rev-parse", "HEAD"], 15, &[])?; let o = self.follow(&folder, &main, &rev); return if o.is_empty() { Ok(main) } else { Err(o.trim().trim_end_matches('.').to_string().into()) }; } git_raw(&wd, &["push", "origin", &format!("HEAD:refs/heads/{main}")], 300, &[])?; self.newest(&folder)?; } Ok(main) };
        let r = go(); clean(); match r { Ok(main) => { let o = if local { "" } else { self.follow(&folder, &main, &format!("refs/remotes/origin/{main}")) }; self.save(&t, json!({ "live": false, "undone": true, "step": format!("Taken back out of the main version.{o}") })) } Err(e) => { self.save(&t, json!({ "step": format!("Not taken back: {}", cut(&e.msg, 160)) })); self.offer(&v, &a["bad"], &format!("That didn’t work: {}. ", if re!(r"(?i)conflict|could not revert").is_match(e.all()) { "newer work is built on it".into() } else { cut(&e.msg, 160) })) } }
    }
}
/// The command a call or another part of Tokening starts Claude Code with.
pub fn cmd() -> Vec<String> { agents::claude_cmd() }
/// What Quit asks first with this many jobs running. With none there is nothing to ask.
pub fn ask_to_quit(n: usize) -> Option<String> { let (jobs, they) = match n { 0 => return None, 1 => ("1 job is".into(), "it stops"), n => (format!("{n} jobs are"), "they stop") }; Some(format!("{jobs} still running. If you quit now, {they}. You can press Carry on after the next start.")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ask_to_quit_counts_the_jobs() {
        assert_eq!(ask_to_quit(0), None);
        assert_eq!(ask_to_quit(1).unwrap(), "1 job is still running. If you quit now, it stops. You can press Carry on after the next start.");
        assert_eq!(ask_to_quit(2).unwrap(), "2 jobs are still running. If you quit now, they stop. You can press Carry on after the next start.");
        assert!(ask_to_quit(5).unwrap().starts_with("5 jobs are still running. If you quit now, they stop."));
    }
}
