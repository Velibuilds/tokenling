//! Signing in to Claude with Claude Code's own login. The browser opens, you finish there, and Claude Code keeps the login by itself.
//! Tokenling never sees a password, a code or a key. It only asks Claude Code who is signed in.
use crate::{agents::claude_cmd, agents::there, store::text, sys::{cut, es, kill_tree, quiet, run, Res}};
use regex::Regex;
use serde_json::{json, Value};
use std::{io::{BufRead, BufReader, Read}, process::{Command, Stdio}, sync::{Arc, LazyLock, Mutex}, thread, time::{Duration, Instant}};

/// Words in an error that mean: nobody is signed in, or not any more.
pub fn needed(e: &str) -> bool { static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)not logged in|please run /login|run /login|invalid api key|invalid authentication|authentication_error|oauth token (has )?(expired|been revoked|revoked)|login (has )?expired|session expired|\b401\b.*auth").unwrap()); R.is_match(e) }
/// The same Claude Code, without keys from your system. Those would be used in place of your plan.
fn cmd(args: &[&str]) -> Command { let l = claude_cmd(); let mut c = Command::new(&l[0]); c.args(&l[1..]).args(args); for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "ELECTRON_RUN_AS_NODE", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"] { c.env_remove(k); } c }
/// Who is signed in: { state: in | out | missing | unknown, email, org, plan }.
pub fn status() -> Value {
    if !there("claude") { return json!({ "state": "missing" }); } let Ok(o) = run(&mut cmd(&["auth", "status", "--json"]), Duration::from_secs(30)) else { return json!({ "state": "missing" }) };
    let Some(v) = o.out.find('{').and_then(|i| serde_json::from_str::<Value>(o.out[i..].trim()).ok()) else { return json!({ "state": "unknown" }) }; if v["loggedIn"] != json!(true) { return json!({ "state": "out" }); }
    let plan = match text(&v, "subscriptionType") { "" => String::new(), p => { let mut c = p.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() } }; json!({ "state": "in", "email": cut(text(&v, "email"), 200), "org": cut(text(&v, "orgName"), 120), "plan": cut(&plan, 40) })
}

#[derive(Default)]
struct Now { pid: u32, turn: u64, link: String, stopped: bool }
type Tell = Box<dyn Fn(Value) + Send + Sync>;
/// One login at a time. tell gets every change: { state, busy, link, error, email, plan }.
#[derive(Clone)]
pub struct Login { now: Arc<Mutex<Now>>, tell: Arc<Tell> }
impl Login {
    pub fn new(tell: impl Fn(Value) + Send + Sync + 'static) -> Self { Login { now: Default::default(), tell: Arc::new(Box::new(tell)) } }
    fn say(&self, mut v: Value, busy: bool, error: &str) { for (k, x) in [("busy", json!(busy)), ("error", json!(error))] { v[k] = x; } (self.tell)(v); }
    pub fn look(&self) -> Value { let v = status(); if !self.busy() { self.say(v.clone(), false, ""); } v }
    pub fn busy(&self) -> bool { self.now.lock().unwrap().pid != 0 }
    /// The page to sign in on, for when the browser didn't open. Only Claude's own addresses.
    pub fn link(&self) -> String { self.now.lock().unwrap().link.clone() }
    /// Opens the browser and waits until you are done there, ten minutes at most. Until then an earlier login keeps working.
    pub fn start(&self) -> Res<()> {
        if !there("claude") { return Err("Claude Code isn’t on this computer yet. Install it from claude.com/claude-code first".into()); } let mut n = self.now.lock().unwrap(); if n.pid != 0 { return Err("The login is open in your browser already".into()); }
        let mut c = cmd(&["auth", "login", "--claudeai"]); c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()); #[cfg(unix)] { use std::os::unix::process::CommandExt; c.process_group(0); } let mut kid = quiet(&mut c).spawn().map_err(es)?;
        let pid = kid.id(); n.turn += 1; *n = Now { pid, turn: n.turn, link: String::new(), stopped: false }; drop(n); self.say(json!({ "state": "out" }), true, "");
        static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https://(?:[a-z0-9-]+\.)*(?:claude\.ai|claude\.com|anthropic\.com)/[^\s"'<>]+"#).unwrap());
        let (me, out) = (self.clone(), kid.stdout.take()); thread::spawn(move || for l in BufReader::new(out.unwrap()).lines().map_while(Result::ok) { if let Some(m) = LINK.find(&l) { me.now.lock().unwrap().link = m.as_str().into(); me.say(json!({ "state": "out", "link": true }), true, ""); } });
        let mut wrong = kid.stderr.take().unwrap(); let errs = thread::spawn(move || { let mut b = vec![]; let _ = wrong.read_to_end(&mut b); String::from_utf8_lossy(&b).into_owned() });
        let me = self.clone(); thread::spawn(move || {
            let from = Instant::now(); let mut late = false; let ok = loop { match kid.try_wait() { Ok(Some(s)) => break s.success(), Err(_) => break false, _ => {} } if from.elapsed() > Duration::from_secs(600) { late = true; kill_tree(pid); let _ = kid.wait(); break false; } thread::sleep(Duration::from_millis(150)); };
            let stopped = { let mut n = me.now.lock().unwrap(); let s = n.stopped; n.pid = 0; n.link.clear(); s }; let v = status(); let e = if ok || stopped { String::new() } else if late { "It took longer than ten minutes, so it was closed. Press it again when you’re ready".into() } else { let e = errs.join().unwrap_or_default(); let e = e.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string(); if e.is_empty() { "The login didn’t finish. Try again".into() } else { cut(&e, 160) } }; me.say(v, false, &e);
        }); Ok(())
    }
    pub fn stop(&self) { let pid = { let mut n = self.now.lock().unwrap(); n.stopped = true; n.pid }; if pid != 0 { kill_tree(pid); } }
    /// For all of Claude Code on this computer, so it is asked first.
    pub fn out(&self) -> Res<()> { if self.busy() { return Err("Finish or stop the login first".into()); } let o = run(&mut cmd(&["auth", "logout"]), Duration::from_secs(30)).map_err(es)?; let v = self.look(); if v["state"] == "in" { Err(if o.err.trim().is_empty() { "Claude Code is still signed in".into() } else { cut(o.err.trim(), 160) }) } else { Ok(()) } }
}
#[cfg(test)]
mod tests { #[test] fn which_errors_need_a_login() { for e in ["Not logged in · Please run /login", "Invalid API key · Please run /login", "OAuth token has expired. Please obtain a new token"] { assert!(super::needed(e), "{e}"); } for e in ["You have hit your limit", "It took too long", "git said no"] { assert!(!super::needed(e), "{e}"); } } }
