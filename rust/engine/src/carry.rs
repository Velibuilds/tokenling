//! Carries on a finished Claude Code chat with what you write. While another program has that chat open it goes on in a copy, because two programs writing in one chat split it.
use crate::{agents::claude_cmd, projects as P, store::text, sys::{es, is_dir, millis, quiet, signal, Res}, talk};
use serde_json::{json, Value};
use std::{collections::HashMap, io::{BufRead, BufReader, Read, Write}, path::Path, process::{Child, ChildStdin, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, LazyLock, Mutex, MutexGuard}, thread, time::Duration};

struct Run { pipe: Mutex<(Option<ChildStdin>, usize)>, kid: Mutex<Child>, stopped: AtomicBool, over: AtomicBool }
static RUNS: LazyLock<Mutex<HashMap<String, Arc<Run>>>> = LazyLock::new(Default::default);
static ENDED: LazyLock<Mutex<HashMap<String, (u64, String)>>> = LazyLock::new(Default::default);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn put(p: &mut ChildStdin, v: &Value) { let _ = p.write_all(format!("{v}\n").as_bytes()).and_then(|_| p.flush()); }
impl Run {
    fn say(&self, s: &str) -> bool { let mut p = lock(&self.pipe); let Some(i) = p.0.as_mut() else { return false }; put(i, &json!({ "type": "user", "message": { "role": "user", "content": s } })); p.1 += 1; true }
    fn kill(&self) { let mut k = lock(&self.kid); if matches!(k.try_wait(), Ok(None)) && !signal(k.id(), 15) { let _ = k.kill(); } } // asked first, so Claude Code can tidy up
}
/// Without the list of open chats nobody can tell, and then a copy is the safe way.
fn holder(id: &str) -> Option<Value> { P::open().map_or_else(|| Some(json!({})), |mut m| m.remove(id)) }
pub fn elsewhere(id: &str) -> bool { !lock(&RUNS).contains_key(id) && holder(id).is_some() }
/// Its file alone can't tell that a run broke off.
pub fn mark(mut c: Value) -> Value {
    let id = text(&c, "id").to_string(); if lock(&RUNS).contains_key(&id) { c["state"] = json!("working"); c["mine"] = json!(true); return c; }
    if let Some((at, why)) = lock(&ENDED).get(&id) { if c["at"].as_u64().unwrap_or(0) < at + 1000 { c["state"] = json!("waiting"); if !why.is_empty() { c["error"] = json!(why); } } } c
}
/// c: the chat as the list has it, f: its file. Comes back when Claude Code has your message.
pub fn send(c: Option<(Value, &Path)>, id: &str, words: &str, changed: impl Fn() + Send + 'static) -> Res<Value> {
    let on = lock(&RUNS).get(id).cloned(); if let Some(r) = on { return if r.say(words) { Ok(json!({ "id": id, "copy": false })) } else { Err("It’s just finishing. Send it again in a moment".into()) }; } // read after the step it is on
    let (c, f) = c.ok_or("This chat isn’t on the list any more. You’ll find it under History")?; let (held, dir) = (holder(id), text(&c, "cwd"));
    if c["state"] == "working" || held.as_ref().is_some_and(|h| !["", "idle"].contains(&text(h, "status"))) { return Err("It’s still working. Write to it when it’s done".into()); } if !is_dir(dir) { return Err("The folder of this chat isn’t there any more".into()); }
    // It keeps the permissions it had, except that nothing runs unchecked from here: what would need a yes is refused.
    let t = talk::talk(f, id)?; let mode = match text(&t, "mode") { "bypassPermissions" => "auto", "" => "default", m => m }; let (cmd, title) = (claude_cmd(), text(&c, "title")); let mut k = Command::new(&cmd[0]);
    k.args(&cmd[1..]).args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--replay-user-messages", "--verbose", "--strict-mcp-config", "--mcp-config", r#"{"mcpServers":{}}"#, "--permission-prompts", "none", "--permission-mode", mode, "--resume", id]);
    if held.is_some() { k.args(["--fork-session".to_string(), format!("--name={} (copy)", title.strip_suffix(" (copy)").unwrap_or(title))]); }
    for x in ["CLAUDECODE", "ELECTRON_RUN_AS_NODE", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] { k.env_remove(x); } // its own mark, because chats marked as started by a script are left out of the lists
    let mut kid = quiet(k.current_dir(dir).env("CLAUDE_CODE_ENTRYPOINT", "tokenling").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())).spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "Claude Code wasn’t found on this computer".into() } else { es(e) })?;
    let (input, out, mut wrong) = (kid.stdin.take().unwrap(), kid.stdout.take().unwrap(), kid.stderr.take().unwrap()); let run = Arc::new(Run { pipe: Mutex::new((Some(input), 0)), kid: Mutex::new(kid), stopped: AtomicBool::new(false), over: AtomicBool::new(false) });
    lock(&RUNS).insert(id.into(), run.clone()); run.say(words); let errs = thread::spawn(move || { let mut b = vec![]; let _ = wrong.read_to_end(&mut b); let s = String::from_utf8_lossy(&b).trim().to_string(); s.chars().skip(s.chars().count().saturating_sub(500)).collect::<String>() });
    let (tell, told) = mpsc::channel::<Res<String>>(); let from = id.to_string();
    thread::spawn(move || {
        let (mut at, mut bad, mut heard) = (from.clone(), String::new(), 0);
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let Ok(e) = serde_json::from_slice::<Value>(&l) else { continue }; let ty = text(&e, "type");
            if ty == "system" && e["subtype"] == "init" && e["session_id"].as_str().is_some_and(|s| s != at) { let mut m = lock(&RUNS); m.remove(&at); at = text(&e, "session_id").into(); m.insert(at.clone(), run.clone()); }
            if ty == "user" && e["isReplay"] == true { heard += 1; if heard == 1 { changed(); let _ = tell.send(Ok(at.clone())); } }
            if ty == "result" && e["is_error"] != true && e["num_turns"].as_u64().unwrap_or(0) == 0 && heard < lock(&run.pipe).1 { heard += 1; if heard == 1 { let _ = tell.send(Ok(at.clone())); } } // a command like /context is answered without being said back
            if ty == "result" { let mut p = lock(&run.pipe); if e["is_error"] == true { bad = [text(&e, "result"), text(&e, "subtype")].into_iter().find(|x| !x.is_empty()).unwrap_or("Claude Code ended early").into(); p.0 = None; } else if heard >= p.1 { p.0 = None; } }
        }
        let code = lock(&run.kid).wait().ok().and_then(|s| s.code()).unwrap_or(0); run.over.store(true, SeqCst); lock(&run.pipe).0 = None; let err = errs.join().unwrap_or_default();
        let why = if !bad.is_empty() { bad } else if code == 0 { String::new() } else if err.is_empty() { format!("Claude Code ended early ({code})") } else { err };
        if heard > 0 { lock(&ENDED).insert(at.clone(), (millis(), if run.stopped.load(SeqCst) { String::new() } else { why })); } else { let _ = tell.send(Err(if why.is_empty() { "Claude Code ended early".into() } else { why })); }
        { let mut m = lock(&RUNS); m.remove(&from); m.remove(&at); } changed();
    });
    let at = told.recv().map_err(|_| "Claude Code ended early")??; Ok(json!({ "copy": at != id, "id": at }))
}
pub fn stop(id: &str) {
    let Some(r) = lock(&RUNS).get(id).cloned() else { return }; if r.stopped.swap(true, SeqCst) { return; } if let Some(i) = lock(&r.pipe).0.as_mut() { put(i, &json!({ "type": "control_request", "request_id": "stop", "request": { "subtype": "interrupt" } })); }
    thread::spawn(move || { thread::sleep(Duration::from_secs(5)); if !r.over.load(SeqCst) { r.kill(); } });
}
pub fn stop_all() { let l: Vec<_> = lock(&RUNS).values().cloned().collect(); for r in l { r.kill(); } }
