//! What can be known about a project without an opinion. It reads your folder and never writes in it: building and opening the project
//! happens in a throwaway copy, without your .env files, so nothing there can reach your real accounts or data.
use crate::{agents::{find, Job}, clients::yes, github, online::repo, projects::{git, git_for}, store::{load, text}, sys::{cut, es, file_url, kill_tree, millis, quiet, Res}};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{fs, io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{Arc, LazyLock, Mutex}, thread, time::{Duration, Instant}};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
fn tail(s: &str, n: usize) -> String { let c = s.chars().count(); s.chars().skip(c.saturating_sub(n)).collect() }
fn plain(s: &str) -> String { re!(CODES, r"\x1b\[[0-9;?]*[A-Za-z]"); CODES.replace_all(s, "").into_owned() }
/// Only what a program needs to run at all, so none of your keys.
pub fn env() -> Vec<(String, String)> {
    re!(KEEP, r"(?i)^(path|pathext|systemroot|systemdrive|windir|comspec|temp|tmp|userprofile|homedrive|homepath|home|appdata|localappdata|programfiles.*|programdata|number_of_processors|processor_.*|os|lang|shell)$");
    let mut l: Vec<(String, String)> = std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).filter(|x| KEEP.is_match(&x.0)).collect(); l.extend([("CI", "1"), ("BROWSER", "none"), ("NEXT_TELEMETRY_DISABLED", "1"), ("npm_config_update_notifier", "false")].map(|(k, v)| (k.into(), v.into()))); l
}
/// npm is a script. It is started with node directly, so no shell is involved.
pub(crate) fn npm() -> Option<Vec<String>> { let n = find("node")?; let d = fs::canonicalize(&n[0]).ok()?.parent()?.to_path_buf(); let cli = |d: PathBuf| d.join("node_modules").join("npm").join("bin").join("npm-cli.js"); let f = [cli(d.clone()), cli(d.join("..").join("lib"))].into_iter().find(|f| f.exists())?; Some(vec![n[0].clone(), f.to_string_lossy().trim_start_matches(r"\\?\").into()]) }

pub(crate) struct Going { kid: Child, out: Arc<Mutex<String>>, readers: Vec<thread::JoinHandle<()>> }
pub(crate) fn begin(cmd: &[String], args: &[&str], cwd: &Path, more: &[(&str, &str)], job: &Job) -> Res<Going> {
    let mut c = Command::new(&cmd[0]); c.args(&cmd[1..]).args(args).current_dir(cwd).env_clear().envs(env()).envs(more.iter().copied()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()); #[cfg(unix)] { use std::os::unix::process::CommandExt; c.process_group(0); }
    let mut kid = quiet(&mut c).spawn().map_err(es)?; job.hold_tree(kid.id()); let out: Arc<Mutex<String>> = Default::default();
    fn follow(mut r: impl Read + Send + 'static, out: Arc<Mutex<String>>) -> thread::JoinHandle<()> { thread::spawn(move || { let mut b = [0u8; 8192]; while let Ok(n) = r.read(&mut b) { if n == 0 { break; } let mut o = out.lock().unwrap(); *o += &String::from_utf8_lossy(&b[..n]); if o.len() > 60_000 { *o = tail(&o, 8000); } } }) }
    let readers = vec![follow(kid.stdout.take().unwrap(), out.clone()), follow(kid.stderr.take().unwrap(), out.clone())]; Ok(Going { kid, out, readers })
}
impl Going {
    pub(crate) fn said(&self) -> String { plain(&self.out.lock().unwrap()) }
    pub(crate) fn over(&mut self) -> Option<bool> { self.kid.try_wait().ok().flatten().map(|s| s.success()) }
    pub(crate) fn end(mut self, job: &Job) { if self.over().is_none() { kill_tree(self.kid.id()); let _ = self.kid.kill(); } let _ = self.kid.wait(); job.drop_tree(self.kid.id()); }
}
/// One command to its end: did it work, was it too slow, and what it said last.
fn step(cmd: &[String], args: &[&str], cwd: &Path, limit: Duration, job: &Job) -> (bool, bool, String) {
    let mut g = match begin(cmd, args, cwd, &[], job) { Ok(g) => g, Err(e) => return (false, false, e) }; let (from, mut late) = (Instant::now(), false);
    let ok = loop { if let Some(ok) = g.over() { break ok; } if from.elapsed() > limit { late = true; break false; } if job.stopped() { break false; } thread::sleep(Duration::from_millis(20)); };
    if ok || !late { let until = Instant::now(); while g.readers.iter().any(|r| !r.is_finished()) && until.elapsed() < Duration::from_secs(2) { thread::sleep(Duration::from_millis(5)); } } let s = tail(&g.said(), 6000); g.end(job); (ok, late, s)
}
fn deps(pkg: &Value) -> Map<String, Value> { ["dependencies", "devDependencies"].iter().filter_map(|k| pkg[*k].as_object()).flatten().map(|(k, v)| (k.clone(), v.clone())).collect() }

/// Git, the README and the last online build.
pub fn facts(dir: &str) -> Res<Value> {
    re!(README, r"(?i)^readme"); re!(USES, r"^(next|react|vue|svelte|astro|vite|expo|electron|tailwindcss|@angular/core)$"); let g = |a: &[&str]| { let mut l = vec!["--no-optional-locks"]; l.extend(a); git(dir, &l).unwrap_or_default() }; let n = |s: &str| s.lines().filter(|l| !l.is_empty()).count(); let pkg = load(&Path::new(dir).join("package.json")).unwrap_or(Value::Null);
    let (st, remote) = (g(&["status", "--porcelain"]), g(&["remote"])); let first = remote.lines().find(|l| !l.is_empty()); let url = first.map(|r| g(&["remote", "get-url", r])).unwrap_or_default(); let secs = (millis() / 1000) as i64;
    let old: Vec<String> = g(&["for-each-ref", "refs/heads", "--format=%(refname:short)|%(committerdate:unix)|%(HEAD)"]).lines().filter_map(|l| { let p: Vec<_> = l.split('|').collect(); (p.len() > 2 && p[2] != "*" && secs - p[1].parse::<i64>().ok()? > 45 * 86400).then(|| p[0].to_string()) }).take(20).collect();
    let mut o = json!({ "unsaved": n(&st), "online": first.is_some(), "unpushed": first.map(|_| n(&g(&["log", "--branches", "--not", "--remotes", "--oneline", "-n", "200"]))), "lastSave": g(&["log", "-1", "--format=%cI"]), "oldBranches": old, "readme": fs::read_dir(dir).map_err(es)?.flatten().any(|e| README.is_match(&e.file_name().to_string_lossy())), "scripts": pkg["scripts"].as_object().map(|s| s.keys().cloned().collect::<Vec<_>>()).unwrap_or_default(), "uses": deps(&pkg).keys().filter(|k| USES.is_match(k)).collect::<Vec<_>>() });
    if url.contains("github.com") {
        let who = github::account(&repo(&url)); let gh = |a: &[&str]| github::gh(a, who.as_ref(), Some(dir), 20).ok().and_then(|o| serde_json::from_str::<Value>(&o).ok()).unwrap_or(Value::Null);
        let l = &gh(&["run", "list", "-L", "1", "--json", "conclusion,status,workflowName,createdAt"])[0]; if yes(l) { let c = text(l, "conclusion"); o["onlineBuild"] = json!(format!("{}, {}, {}", if c.is_empty() { text(l, "status") } else { c }, text(l, "workflowName"), cut(text(l, "createdAt"), 10))); } let h = gh(&["repo", "view", "--json", "homepageUrl"]); if text(&h, "homepageUrl").starts_with("https://") { o["site"] = h["homepageUrl"].clone(); }
    } Ok(o)
}

/// Builds and opens the last saved version in a copy. view(address) takes the pictures. Gives back what happened, in words.
pub fn open(dir: &str, copy: &Path, view: &dyn Fn(&str) -> Res<Value>, job: &Job, site: &str, on: &dyn Fn(&str)) -> Value {
    let home = Path::new(dir); let pkg = load(&home.join("package.json")).unwrap_or(Value::Null); let s = |k: &str| yes(&pkg["scripts"][k]); let d = deps(&pkg); let mut o = json!({});
    let look = |o: &mut Value, u: &str| { on("Opening it"); match view(u) { Ok(p) => { o["pages"] = p; o["opened"] = json!(if u.starts_with("file:") { "the page in the folder" } else { u }); } Err(e) => o["notOpened"] = json!(cut(&e, 200)) } };
    if !s("dev") && !s("build") && !s("start") { let f = ["index.html", "public/index.html"].iter().map(|x| home.join(x)).find(|f| f.exists()); if !site.is_empty() { look(&mut o, site); } else if let Some(f) = f { look(&mut o, &file_url(&f)); } else { o["notOpened"] = json!("there is no web page in it that starts by itself"); } return o; }
    let n = match npm() { Some(n) if !d.contains_key("electron") && !d.contains_key("expo") => n, n => { if !site.is_empty() { look(&mut o, site); } else { o["notOpened"] = json!(if n.is_none() { "npm wasn’t found" } else if d.contains_key("expo") { "it is a phone app, not a web page" } else { "it is a desktop app, not a web page" }); } return o; } };
    let mut server = None; let r = (|| -> Res<()> {
        re!(ENV, r"(^|/)\.env(\.|$)"); re!(SAMPLE, r"(?i)example|sample|template"); re!(URL, r#"https?://(?:localhost|127\.0\.0\.1|\[::1\]):\d+[^\s"')]*"#);
        gone(copy, 3); if let Some(d) = copy.parent() { fs::create_dir_all(d).map_err(es)?; } on("Making a copy to try"); let to = copy.to_string_lossy().into_owned(); git_for(dir, &["clone", "-q", "--no-hardlinks", "--depth", "1", &file_url(home), &to], 120, &[])?;
        for f in git(&to, &["ls-files"]).unwrap_or_default().lines() { if ENV.is_match(f) && !SAMPLE.is_match(f) { let _ = fs::remove_file(copy.join(f)); } }
        on("Installing its packages"); let lock = copy.join("package-lock.json").exists(); let mut a = vec![if lock { "ci" } else { "install" }, "--ignore-scripts", "--no-audit", "--no-fund"]; if !lock { a.push("--no-package-lock"); } let five = Duration::from_secs(300);
        let (ok, _, out) = step(&n, &a, copy, five, job); if job.stopped() { return Ok(()); } if !ok { o["install"] = json!(format!("failed: {}", tail(&out, 600))); if !site.is_empty() { look(&mut o, site); } return Ok(()); }
        if s("build") { on("Building it"); let (ok, late, out) = step(&n, &["run", "build"], copy, five, job); o["build"] = json!(if ok { "works".into() } else { format!("{}{}", if late { "took longer than five minutes. " } else { "failed without the .env files: " }, tail(&out, 900)) }); if job.stopped() { return Ok(()); } }
        let how = if s("dev") { "dev" } else { "start" }; if !s(how) { if !site.is_empty() { look(&mut o, site); } return Ok(()); } on("Starting it"); let port = (4300 + millis() % 600).to_string();
        let g = server.insert(begin(&n, &["run", how], copy, &[("PORT", &port)], job)?); let from = Instant::now();
        let u = loop { let out = g.said(); if let Some(m) = URL.find(&out) { thread::sleep(Duration::from_millis(2500)); break m.as_str().to_string(); } if g.over().is_some() { o["start"] = json!(format!("stopped by itself: {}", tail(&g.said(), 500))); break String::new(); } if job.stopped() || from.elapsed() > Duration::from_secs(60) { break String::new(); } thread::sleep(Duration::from_millis(40)); };
        if job.stopped() { return Ok(()); } if !u.is_empty() { look(&mut o, &u); } else if !site.is_empty() { look(&mut o, site); } else { o["notOpened"] = if yes(&o["start"]) { o["start"].clone() } else { json!("it didn’t start within a minute") }; } Ok(())
    })(); if let Err(e) = r { o["notOpened"] = json!(cut(&e, 200)); } if let Some(g) = server { g.end(job); } thread::sleep(Duration::from_millis(400)); gone(copy, 8); o
}
/// Removes a throwaway folder. Windows can hold on to it for a moment. Git keeps some files read only.
pub fn gone(d: &Path, tries: u32) {
    #[allow(clippy::permissions_set_readonly_false)] fn free(d: &Path) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let Ok(m) = e.path().symlink_metadata() else { continue }; if m.is_dir() { free(&e.path()); } else if cfg!(windows) && m.permissions().readonly() { let mut p = m.permissions(); p.set_readonly(false); let _ = fs::set_permissions(e.path(), p); } } }
    for i in 0..=tries { if !d.exists() { return; } free(d); if fs::remove_dir_all(d).is_ok() { return; } thread::sleep(Duration::from_millis(300 * (i as u64 + 1).min(4))); }
}
