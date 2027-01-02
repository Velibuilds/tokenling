//! The AI that does the thinking, run without a window. Claude Code unless you choose another one that is signed in on this computer.
use crate::{browser, settings, store::text, sys::{cut, es, home, quiet, Res}};
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Read, Write}, path::{Path, PathBuf}, process::{Child, ChildStdin, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, LazyLock, Mutex}, thread, time::Duration};

pub const LOOK: [&str; 6] = ["Read", "Glob", "Grep", "Bash(git diff *)", "Bash(git log *)", "Bash(git status *)"];
pub const CHECK: [&str; 27] = ["Bash(npm ci)", "Bash(npm run build *)", "Bash(npm run build)", "Bash(npm run lint)", "Bash(npm run typecheck)", "Bash(npm test)", "Bash(npm run test)", "Bash(yarn install --frozen-lockfile)", "Bash(yarn build)", "Bash(yarn lint)", "Bash(yarn test)", "Bash(yarn tsc --noEmit)", "Bash(npx tsc --noEmit)", "Bash(flutter analyze)", "Bash(flutter test)", "Bash(pnpm install --frozen-lockfile)", "Bash(pnpm build)", "Bash(pnpm lint)", "Bash(pnpm test)", "Bash(cargo build)", "Bash(cargo build *)", "Bash(cargo check)", "Bash(cargo check *)", "Bash(cargo test)", "Bash(cargo test *)", "Bash(cargo clippy)", "Bash(cargo clippy *)"];
pub const NEVER: [&str; 16] = ["Bash(git push *)", "Bash(git commit *)", "Bash(git checkout *)", "Bash(git reset *)", "Read(**/.env)", "Read(**/.env.*)", "Read(**/*creds*)", "Read(**/*credential*)", "Read(**/*password*)", "Read(**/*.pem)", "Edit(**/.env*)", "Read(**/documents/private/**)", "Read(**/.ssh/**)", "Read(**/.claude.json)", "WebFetch", "WebSearch"];
/// What a chat can do on top of looking at projects: the web, GitHub without changing anything, your skills, and files of its own in the folder made.
pub const REACH: [&str; 19] = ["WebSearch", "WebFetch", "Skill", "ToolSearch", "Bash(gh search *)", "Bash(gh repo view *)", "Bash(gh repo list *)", "Bash(gh issue view *)", "Bash(gh issue list *)", "Bash(gh pr view *)", "Bash(gh pr list *)", "Bash(gh pr diff *)", "Bash(gh release view *)", "Bash(gh release list *)", "Bash(gh run list *)", "Bash(gh run view *)", "Write(made/**)", "Edit(made/**)", "Bash(git show *)"];
/// In your connected apps a chat only looks. Sending, making and changing go through a line for Tokening, and your yes.
const SEEN: [&str; 5] = ["get_*", "list_*", "search_*", "read_*", "download_file_content"];
const UNSEEN: [&str; 3] = ["get_access_*", "get_or_create_*", "read_session_file"];
pub fn connected() -> Vec<String> {
    static L: Mutex<(u128, Vec<String>)> = Mutex::new((0, vec![])); let now = crate::sys::millis() as u128; { let l = L.lock().unwrap_or_else(|e| e.into_inner()); if !l.1.is_empty() && now < l.0 + 3_600_000 { return l.1.clone(); } }
    let got = settings::apps(&claude_cmd()); let mut l = L.lock().unwrap_or_else(|e| e.into_inner()); if !got.is_empty() { *l = (now, got); } l.1.clone()
}
pub fn looks(apps: &[String]) -> (Vec<String>, Vec<String>) { let f = |l: &[&str]| apps.iter().flat_map(|a| { let t = crate::mail::tools(a); l.iter().map(move |x| format!("{t}{x}")).collect::<Vec<_>>() }).collect(); (f(&SEEN), f(&UNSEEN)) }
/// For looking something up: the web, and files in the folder it runs in. It has no other tools at all.
pub const WEB: [&str; 3] = ["WebSearch", "WebFetch", "Read(./**)"];

/// For looking at pictures the app made itself: only the folder it runs in, and only reading.
pub const EYES: [&str; 1] = ["Read(./**)"];

/// Installed by npm, a program is a small .cmd file on Windows. The script behind it is started directly, so nothing you type passes through a shell.
pub fn find(name: &str) -> Option<Vec<String>> { let mut d = vec![home().join(".local/bin")]; d.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())); find_in(name, &d) }
pub fn find_in(name: &str, dirs: &[PathBuf]) -> Option<Vec<String>> {
    static CMD: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#""%(?:~dp0|dp0%)\\([^"%]+\.(?:[cm]?js|exe))"\s+%\*"#).unwrap()); let s = |p: PathBuf| p.to_string_lossy().into_owned();
    for d in dirs.iter().filter(|d| !d.as_os_str().is_empty()) {
        if !cfg!(windows) { let f = d.join(name); if f.is_file() { return Some(vec![s(f)]); } continue; } let f = d.join(format!("{name}.exe")); if f.is_file() { return Some(vec![s(f)]); }
        if let Some(m) = fs::read_to_string(d.join(format!("{name}.cmd"))).ok().and_then(|t| CMD.captures(&t).map(|m| m[1].to_string())) { let to = s(d.join(&m)); if to.ends_with(".exe") { return Some(vec![to]); } if name != "node" { if let Some(mut n) = find_in("node", dirs) { n.push(to); return Some(n); } } }
    }
    None
}
pub fn place(id: &str) -> Option<Vec<String>> { std::env::var(format!("TOKENLING_{}", id.to_uppercase())).ok().filter(|p| !p.is_empty() && Path::new(p).exists()).and_then(|p| if p.ends_with(".js") { find("node").map(|mut n| { n.push(p); n }) } else { Some(vec![p]) }).or_else(|| find(id)) }
pub fn there(id: &str) -> bool { place(id).is_some() }
/// The Claude Code command on this computer.
pub fn claude_cmd() -> Vec<String> { place("claude").unwrap_or_else(|| vec!["claude".into()]) }

pub struct Agent { pub id: &'static str, pub name: String, pub model: String, pub command: Vec<String> }
/// What was chosen: a name, {id, model}, or your own program: "agent": {"name": "My model", "command": ["ollama", "run", "some-model"]}.
pub fn chosen(root: &Path) -> Agent {
    let s = settings::read(root); let a = s.get("agent").cloned().unwrap_or(Value::Null);
    if let Some(c) = a["command"].as_array().filter(|c| !c.is_empty() && c.iter().all(|x| x.is_string())) { let n = text(&a, "name"); return Agent { id: "own", name: cut(if n.is_empty() { "Your own AI" } else { n }, 40), model: String::new(), command: c.iter().map(|x| x.as_str().unwrap().to_string()).collect() }; }
    let id = match a.as_str().unwrap_or(text(&a, "id")) { "claude" => "claude", "codex" => "codex", _ if there("claude") || !there("codex") => "claude", _ => "codex" }; Agent { id, name: if id == "claude" { "Claude Code" } else { "Codex" }.into(), model: text(&a, "model").into(), command: vec![] }
}

/// One piece of work that can be stopped. Several runs can belong to it.
#[derive(Default)]
pub struct Job { stop: AtomicBool, pub cut: AtomicBool, kids: Mutex<Vec<Arc<Mutex<Child>>>>, trees: Mutex<Vec<u32>> }
impl Job {
    /// A program that starts others, such as npm. All of them are stopped together.
    pub fn hold_tree(&self, pid: u32) { self.trees.lock().unwrap().push(pid); if self.stopped() { crate::sys::kill_tree(pid); } }
    pub fn drop_tree(&self, pid: u32) { self.trees.lock().unwrap().retain(|p| *p != pid); }
    pub fn stopped(&self) -> bool { self.stop.load(SeqCst) }
    pub fn check(&self) -> Res<()> { if self.stopped() { Err("stopped".into()) } else { Ok(()) } }
    pub fn kill(&self) { self.stop.store(true, SeqCst); for k in self.kids.lock().unwrap().iter() { let _ = k.lock().unwrap().kill(); } for p in self.trees.lock().unwrap().iter() { crate::sys::kill_tree(*p); } }
    fn hold(&self, c: &Arc<Mutex<Child>>) { self.kids.lock().unwrap().push(c.clone()); if self.stopped() { let _ = c.lock().unwrap().kill(); } }
    fn drop_kid(&self, c: &Arc<Mutex<Child>>) { self.kids.lock().unwrap().retain(|k| !Arc::ptr_eq(k, c)); }
}
/// A chat stays open for more: what you send while it works is read after the step it is on.
pub struct Chat { pipe: Mutex<(Option<ChildStdin>, u32)>, typed: Box<dyn Fn(Option<&str>) + Send + Sync> }
impl Chat {
    pub fn new(typed: impl Fn(Option<&str>) + Send + Sync + 'static) -> Self { Chat { pipe: Mutex::new((None, 0)), typed: Box::new(typed) } }
    /// False when the answer is already finished, so the message has to wait for a new one.
    pub fn say(&self, s: &str) -> bool { let mut p = self.pipe.lock().unwrap(); let Some(i) = p.0.as_mut() else { return false }; let l = json!({ "type": "user", "message": { "role": "user", "content": s } }).to_string() + "\n"; if i.write_all(l.as_bytes()).and_then(|_| i.flush()).is_err() { return false; } p.1 += 1; true }
}
pub struct Answer { pub text: String, pub session: String }
pub struct Run<'a> { pub cwd: &'a Path, pub mode: &'a str, pub allow: Vec<&'a str>, pub turns: u32, pub prompt: String, pub resume: String, pub job: &'a Job, pub log: Option<PathBuf>, pub chat: Option<&'a Chat>, pub browser: bool, /** Your connected apps, only to look. They take a moment to open, so only when they are needed. */ pub apps: bool, /** Gets the id of this chat as soon as it is known, so that work that is cut off can go on in it. */ pub session: Option<&'a Mutex<String>> }
impl<'a> Run<'a> { pub fn new(cwd: &'a Path, job: &'a Job, prompt: String) -> Self { Run { cwd, mode: "dontAsk", allow: LOOK.to_vec(), turns: 40, prompt, resume: String::new(), job, log: None, chat: None, browser: false, apps: false, session: None } } }

/// Runs the AI you chose. No connected apps (mail, calendar, drive) are available to it. `saw` gets the parts of each message as it works.
pub fn think(root: &Path, r: Run, saw: &mut dyn FnMut(&[Value])) -> Res<Answer> {
    let a = chosen(root); let level = if r.allow.is_empty() { "none" } else if r.mode == "acceptEdits" { "write" } else if r.allow.iter().any(|x| x.contains("npm test")) { "check" } else { "read" };
    let missing = || format!("{} wasn’t found on this computer", a.name); let mut args: Vec<String> = vec![]; let mut add = |l: &[&str]| args.extend(l.iter().map(|x| x.to_string())); let mut prompt = r.prompt.clone(); let cwd = r.cwd.to_string_lossy().into_owned();
    let cmd = match a.id {
        "claude" => {
            let own = Some(r.cwd).filter(|_| r.browser).and_then(browser::config); if own.is_some() { prompt += browser::HINT; } let mut l = r.allow.clone(); if own.is_some() { l.push("mcp__browser"); } let tools = own.unwrap_or_else(|| r#"{"mcpServers":{}}"#.into());
            let (see, not) = if r.apps { looks(&connected()) } else { Default::default() }; l.extend(see.iter().map(String::as_str)); let (turns, allow, never) = (r.turns.to_string(), l.join(","), NEVER.iter().filter(|x| !r.allow.contains(x)).copied().chain(not.iter().map(String::as_str)).collect::<Vec<_>>().join(",")); add(&["-p", "--output-format", "stream-json", "--verbose", "--permission-mode", r.mode, "--max-turns", &turns]); if !r.apps { add(&["--strict-mcp-config"]); } add(&["--mcp-config", &tools]);
            if r.allow.is_empty() { add(&["--tools", ""]); } else { if r.allow == WEB { add(&["--tools", "WebSearch,WebFetch,Read"]); } else if r.allow == EYES { add(&["--tools", "Read"]); } add(&["--allowedTools", &allow]); } add(&["--disallowedTools", &never]); if !a.model.is_empty() { add(&["--model", &a.model]); }
            if r.chat.is_some() { add(&["--input-format", "stream-json", "--replay-user-messages", "--include-partial-messages"]); } if !r.resume.is_empty() { add(&["--resume", &r.resume]); } claude_cmd()
        }
        // Codex keeps its own fence: writing only inside this folder, so it can't commit. Your other Codex settings and connected apps stay out.
        "codex" => {
            let b = if level == "write" || level == "check" { "workspace-write" } else { "read-only" }; let mode = format!("sandbox_mode=\"{b}\""); add(&["exec"]); if !r.resume.is_empty() { add(&["resume"]); }
            add(&["--json", "--skip-git-repo-check", "--ignore-user-config", "--web-search", "disabled", "-c", "approval_policy=\"never\"", "-c", "windows.sandbox=\"unelevated\"", "-c", "sandbox_workspace_write.exclude_tmpdir_env_var=true", "-c", "sandbox_workspace_write.exclude_slash_tmp=true", "-c", "sandbox_workspace_write.network_access=false", "--disable", "apps", "--disable", "plugins"]);
            if level == "none" { add(&["--disable", "shell_tool"]); } if !a.model.is_empty() { add(&["-m", &a.model]); } if r.resume.is_empty() { add(&["-s", b, "-C", &cwd, "-"]); } else { add(&["-c", &mode, &r.resume, "-"]); } place("codex").ok_or_else(missing)?
        }
        _ => { if level == "write" { return Err(format!("{} can answer and write documents, but not change projects. Choose Claude Code for that", a.name)); } let c = &a.command[0]; let at = find(c).or_else(|| (Path::new(c).is_absolute() && Path::new(c).exists()).then(|| vec![c.clone()])).ok_or_else(missing)?; args.extend(a.command[1..].iter().cloned()); at }
    };
    let mut c = Command::new(&cmd[0]); c.args(&cmd[1..]).args(&args).current_dir(r.cwd).env_remove("CLAUDECODE").env_remove("CLAUDE_CODE_ENTRYPOINT").env_remove("ELECTRON_RUN_AS_NODE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if a.id == "claude" { c.env_remove("ANTHROPIC_API_KEY").env_remove("ANTHROPIC_AUTH_TOKEN"); } else { c.env_remove("OPENAI_API_KEY").env("GIT_CONFIG_PARAMETERS", "'protocol.allow=never'"); if level == "none" { prompt = format!("Answer from the words below only. Do not open files or run anything.\n\n{prompt}"); } } // git can't reach any other copy from there, so nothing is pushed
    let mut kid = quiet(&mut c).spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { missing() } else { es(e) })?;
    let (mut input, out, mut wrong) = (kid.stdin.take().unwrap(), kid.stdout.take().unwrap(), kid.stderr.take().unwrap()); let kid = Arc::new(Mutex::new(kid)); r.job.hold(&kid);
    let errs = thread::spawn(move || { let mut b = vec![]; let _ = wrong.read_to_end(&mut b); let s = String::from_utf8_lossy(&b).into_owned(); s.chars().skip(s.chars().count().saturating_sub(500)).collect::<String>() });
    let late = Arc::new(AtomicBool::new(false)); let (done, over) = mpsc::channel::<()>(); { let (k, l) = (kid.clone(), late.clone()); thread::spawn(move || if over.recv_timeout(Duration::from_secs(45 * 60)) == Err(mpsc::RecvTimeoutError::Timeout) { l.store(true, SeqCst); let _ = k.lock().unwrap().kill(); }); }
    let chat = r.chat.filter(|_| a.id == "claude"); if let Some(ch) = chat { *ch.pipe.lock().unwrap() = (Some(input), 0); ch.say(&prompt); } else { thread::spawn(move || { let _ = input.write_all(prompt.as_bytes()); }); }
    let mut log = r.log.as_ref().and_then(|f| fs::OpenOptions::new().append(true).create(true).open(f).ok()); let (mut heard, mut texts, mut res, mut all, mut ans, mut bad, mut fin) = (0u32, vec![], Value::Null, String::new(), Answer { text: String::new(), session: String::new() }, String::new(), false);
    let mut rd = BufReader::new(out); let mut line = vec![]; while { line.clear(); rd.read_until(b'\n', &mut line).unwrap_or(0) > 0 } {
        if let Some(l) = log.as_mut() { let _ = l.write_all(&line); } let l = String::from_utf8_lossy(&line); if a.id == "own" { all.push_str(&l); continue; } let Ok(e) = serde_json::from_str::<Value>(&l) else { continue }; let kind = text(&e, "type");
        if let Some(s) = r.session { let n = text(&e, if a.id == "codex" { "thread_id" } else { "session_id" }); if !n.is_empty() { *s.lock().unwrap() = n.into(); } }
        if a.id == "codex" {
            let i = &e["item"]; match kind { "thread.started" => ans.session = text(&e, "thread_id").into(), "turn.completed" => fin = true, "turn.failed" | "error" => { bad = [text(&e["error"], "message"), text(&e, "message"), "Codex stopped"].into_iter().find(|x| !x.is_empty()).unwrap().into(); } "item.completed" if i["type"] == "agent_message" => ans.text = text(i, "text").into(),
                "item.started" if i["type"] == "command_execution" => saw(&[json!({ "type": "tool_use", "name": "Bash", "input": { "description": cut(text(i, "command"), 80) } })]), "item.started" if i["type"] == "file_change" => saw(&[json!({ "type": "tool_use", "name": "Edit", "input": {} })]), _ => {} } continue;
        }
        if let Some(ch) = chat { // Claude says each message back when it has read it, so nothing is lost at the end
            if kind == "user" && e["isReplay"] == json!(true) { heard += 1; }
            if kind == "stream_event" { let v = &e["event"]; if v["type"] == "message_start" { (ch.typed)(None); } else if v["type"] == "content_block_delta" && v["delta"]["type"] == "text_delta" { (ch.typed)(v["delta"]["text"].as_str()); } continue; }
            if kind == "result" { let wrong = e["is_error"] == json!(true); if let (false, Some(t)) = (wrong, e["result"].as_str()) { texts.push(t.to_string()); } let mut p = ch.pipe.lock().unwrap(); if wrong || heard >= p.1 { p.0 = None; } }
        }
        if e["subtype"] == "api_retry" && e["attempt"].as_i64() > Some(1) { saw(&[json!({ "type": "tool_use", "name": "Retry", "input": { "busy": e["error_status"].is_number() } })]); } // no answer from Claude: say so instead of staying silent
        if kind == "result" { res = e; } else if kind == "assistant" { if let Some(c) = e["message"]["content"].as_array() { saw(c); } }
    }
    if let Some(ch) = chat { ch.pipe.lock().unwrap().0 = None; } let st = kid.lock().unwrap().wait(); let _ = done.send(()); r.job.drop_kid(&kid); let err = if late.load(SeqCst) { "It took too long".into() } else { errs.join().unwrap_or_default().trim().to_string() }; let code = st.ok().and_then(|s| s.code()).map(|c| c.to_string()).unwrap_or_else(|| "null".into()); let early = || if err.is_empty() { format!("{} ended early ({code})", a.name) } else { err.clone() };
    if a.id == "claude" { return match res["result"].as_str() { Some(t) if res["is_error"] != json!(true) => Ok(Answer { text: if texts.len() > 1 { texts.join("\n\n") } else { t.into() }, session: text(&res, "session_id").into() }), t => Err([t.unwrap_or(""), text(&res, "subtype")].into_iter().find(|x| !x.is_empty()).map(|x| x.trim().to_string()).unwrap_or_else(early)) }; }
    if a.id == "own" { if code != "0" { return Err(cut(&early(), 300)); } ans.text = all.trim().into(); } else if !bad.is_empty() || !fin { return Err(cut(&if bad.is_empty() { early() } else { bad }, 300)); } if ans.text.trim().is_empty() { return Err(format!("{} gave no answer", a.name)); } Ok(ans)
}
