//! An agent's own hidden browser. Claude Code starts one for every agent that works on a project with pages, and it goes away with the agent.
//! It is the Chrome or Edge you already have, with an empty profile and no window. It opens only the project that agent works on,
//! so nothing pressed there uses your accounts. Fonts, styles, scripts and pictures may load from outside, so a page looks the way people see it.
use crate::{agents::Job, inspect::{begin, npm, Going}, store::{load, text}, sys::*, view::{self, Open, Tab}};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, io::{BufRead, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, LazyLock, Mutex}, thread, time::{Duration, Instant}};
use url::Url;

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
const PAGE: &str = include_str!("browser-page.js"); const FLAG: &str = "--browser";
pub const HINT: &str = "\n\nYou have your own hidden browser for this project: the browser tools. If the task touches something people see, open it at phone and desktop size, try what changed, and judge the pictures. It needs the project's packages installed first. It only reaches this project, so sign-ins and outside services do not work there.";
static CAN: AtomicBool = AtomicBool::new(false);

/// How the project's pages open: its own dev server, a page in the folder, or not at all.
enum How { Run(&'static str), At(PathBuf) }
fn how(dir: &Path) -> Option<How> {
    let k = load(&dir.join("package.json")).unwrap_or(Value::Null); let d = |n: &str| k["dependencies"][n].is_string() || k["devDependencies"][n].is_string(); if d("electron") || d("expo") { return None; }
    if let Some(s) = ["dev", "start"].into_iter().find(|s| k["scripts"][*s].is_string()) { return Some(How::Run(s)); } [dir.to_path_buf(), dir.join("public")].into_iter().find(|p| p.join("index.html").is_file()).map(How::At)
}
/// Can an agent in this folder have one? `runs`: it may install packages and start the project. Otherwise only a page that opens by itself counts.
pub fn has(dir: &Path, runs: bool) -> bool { CAN.load(SeqCst) && view::browser().is_some() && match how(dir) { Some(How::At(_)) => true, Some(How::Run(_)) => runs, None => false } }
pub fn config(dir: &Path) -> Option<String> { let me = std::env::current_exe().ok()?; Some(json!({ "mcpServers": { "browser": { "command": me, "args": [FLAG, dir] } } }).to_string()) }
/// Called first by every program that runs agents. Started by Claude Code with this flag, the program is that agent's browser and nothing else.
pub fn offer() { let mut a = std::env::args_os().skip(1); if a.next().is_some_and(|x| x == FLAG) { let d = a.next().map(PathBuf::from).unwrap_or_default(); serve(&d); } CAN.store(true, SeqCst); }

/// What the open page may load.
pub struct Rules { dir: PathBuf, file: bool, ports: BTreeSet<u16> }
impl Rules {
    pub fn own(&self, url: &str, page: bool) -> bool {
        re!(ENV, r"(?i)(^|/)\.env(\.|$)|\.pem$"); re!(KEYS, r"(?i)(creds|credential|password)[^/]*\.(txt|json|ya?ml|csv|md|ini|cfg|key|js|ts)$"); let Ok(u) = Url::parse(url) else { return false };
        let secret = |p: &str| ENV.is_match(p) || page && KEYS.is_match(p);
        match u.scheme() {
            "data" | "blob" | "about" => true,
            "file" => self.file && u.to_file_path().ok().and_then(|p| fs::canonicalize(p).ok()).and_then(|p| p.strip_prefix(&self.dir).map(|r| r.to_string_lossy().replace('\\', "/")).ok()).is_some_and(|r| !secret(&r)),
            "http" | "https" => matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) && u.port_or_known_default().is_some_and(|p| self.ports.contains(&p)) && !secret(&percent(u.path())),
            _ => false,
        }
    }
    pub(crate) fn ports(&self) -> &BTreeSet<u16> { &self.ports }
    pub fn may(&self, p: &Value) -> bool { let (u, k) = (text(&p["request"], "url"), text(p, "resourceType")); self.own(u, k == "Document") || u.starts_with("https:") && p["request"]["method"] == "GET" && matches!(k, "Stylesheet" | "Font" | "Image" | "Script") }
}
pub(crate) fn percent(s: &str) -> String { let (b, mut o, mut i) = (s.as_bytes(), vec![], 0); while i < b.len() { if let Some(x) = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) { o.push(x); i += 3; } else { o.push(b[i]); i += 1; } } String::from_utf8_lossy(&o).into_owned() }
/// Tokening's own door for the phone is never the project.
fn mine(p: u16) -> bool { p == 4713 || std::env::var("TOKENLING_PORT").is_ok_and(|x| x == p.to_string()) }

type Made = Vec<Value>;
struct Browser { dir: PathBuf, job: Arc<Job>, rules: Rules, base: Option<Url>, server: Option<Going>, tab: Option<(Tab, Open)>, phone: bool }
impl Browser {
    fn new(dir: &Path, job: Arc<Job>) -> Res<Self> { let dir = fs::canonicalize(dir).map_err(es)?; Ok(Browser { rules: Rules { dir: dir.clone(), file: false, ports: BTreeSet::new() }, dir, job, base: None, server: None, tab: None, phone: false }) }
    /// Starts the project the way its own dev command does, without any of your keys.
    fn start(&mut self) -> Res<()> {
        let run = match how(&self.dir).ok_or("This project has no web page that opens by itself")? { How::At(d) => { self.rules.file = true; self.base = Some(Url::parse(&(file_url(&d) + "/")).map_err(es)?); return Ok(()); } How::Run(s) => s };
        re!(ENV, r"^\.env(\.|$)"); re!(SAMPLE, r"(?i)example|sample|template"); re!(AT, r"(https?)://(localhost|127\.0\.0\.1|\[::1\]|0\.0\.0\.0):(\d+)");
        if let Some(f) = fs::read_dir(&self.dir).map_err(es)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|f| ENV.is_match(f) && !SAMPLE.is_match(f)) { return Err(format!("There is a {f} file here with real settings, so the browser stays closed. Check the work without it")); }
        let n = npm().ok_or("npm wasn’t found")?; let k = load(&self.dir.join("package.json")).unwrap_or(Value::Null); let needs = ["dependencies", "devDependencies"].iter().any(|x| k[*x].as_object().is_some_and(|o| !o.is_empty())); if needs && !self.dir.join("node_modules").is_dir() { return Err("Install the packages first, for example with npm ci, and try again".into()); }
        let port = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(es)?.port(); let cwd = PathBuf::from(self.dir.to_string_lossy().trim_start_matches(r"\\?\")); let mut g = begin(&n, &["run", run], &cwd, &[("PORT", &port.to_string())], &self.job)?; let from = Instant::now();
        let why = loop {
            let said = g.said(); let l: Vec<(String, u16)> = AT.captures_iter(&said).filter_map(|c| Some((format!("{}://{}:{}/", &c[1], c[2].replace("0.0.0.0", "localhost"), &c[3]), c[3].parse().ok()?))).filter(|x| !mine(x.1)).collect();
            if let Some(f) = l.first() { self.base = Some(Url::parse(&f.0).map_err(es)?); self.rules.ports.extend(l.iter().map(|x| x.1)); thread::sleep(Duration::from_millis(1500)); break String::new(); }
            if g.over().is_some() { break "The project stopped by itself: ".into(); } if from.elapsed() > Duration::from_secs(60) { break "The project didn’t start within a minute: ".into(); }
            if from.elapsed() > Duration::from_secs(2) && TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(200)).is_ok() { self.rules.ports.insert(port); self.base = Some(Url::parse(&format!("http://127.0.0.1:{port}/")).map_err(es)?); break String::new(); } thread::sleep(Duration::from_millis(100));
        };
        if why.is_empty() { self.server = Some(g); Ok(()) } else { let s = g.said(); g.end(&self.job); Err(why + &s.chars().skip(s.chars().count().saturating_sub(600)).collect::<String>()) }
    }
    fn tab(&mut self) -> Res<&mut Tab> { self.tab.as_mut().map(|t| &mut t.0).ok_or("Use open first".into()) }
    fn show(&mut self) -> Res<Made> {
        let t = self.tab()?; let p = t.js(PAGE)?; let s = t.ask("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 72 }))?; let e = std::mem::take(&mut t.errors);
        Ok(vec![json!({ "type": "text", "text": text(&p, "text").to_string() + &if e.is_empty() { String::new() } else { format!("\n\nWent wrong on the page:\n- {}", e.join("\n- ")) } }), json!({ "type": "image", "data": s["data"], "mimeType": "image/jpeg" })])
    }
    fn fit(&mut self) -> Res<()> { let (w, h) = if self.phone { (390, 844) } else { (1280, 900) }; self.tab()?.ask("Emulation.setDeviceMetricsOverride", json!({ "width": w, "height": h, "deviceScaleFactor": 1, "mobile": false })).map(|_| ()) }
    /// Presses the middle of a thing on the list.
    fn press(&mut self, n: u64) -> Res<()> {
        let t = self.tab()?; let at = t.js(&format!("(()=>{{const e=(window.__agentItems||[])[{n}-1];if(!e||!e.isConnected)return null;e.scrollIntoView({{block:'center',behavior:'instant'}});const r=e.getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]}})()"))?; let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) else { return Err("That number isn’t on the page any more. Use look for a new list".into()) }; t.rest(150)?;
        for (k, b, c) in [("mouseMoved", "none", 0), ("mousePressed", "left", 1), ("mouseReleased", "left", 1)] { t.ask("Input.dispatchMouseEvent", json!({ "type": k, "x": x, "y": y, "button": b, "clickCount": c }))?; } Ok(())
    }
    fn call(&mut self, name: &str, a: &Value) -> Res<Made> {
        let size = match text(a, "size") { "" => None, "phone" => Some(true), "desktop" => Some(false), _ => return Err("size is phone or desktop".into()) }; let n = a["n"].as_u64().unwrap_or(0);
        if name == "open" {
            let p = match text(a, "path") { "" => "/", p => p }; if !p.starts_with('/') || p[1..].starts_with(['/', '\\']) { return Err("path starts with one /, such as /about".into()); } if let Some(s) = size { self.phone = s; }
            if self.server.as_mut().is_some_and(|g| g.over().is_some()) { if let Some(g) = self.server.take() { g.end(&self.job); } self.base = None; self.tab = None; self.rules.ports.clear(); } // the project stopped, so it is started again
            if self.base.is_none() { self.start()?; } let u = self.base.as_ref().unwrap().join(if self.rules.file && p == "/" { "index.html" } else { &p[1..] }).map_err(es)?; if !self.rules.own(u.as_str(), true) { return Err("That page isn’t in this project".into()); }
            if self.tab.is_none() { let r = Rules { dir: self.rules.dir.clone(), file: self.rules.file, ports: self.rules.ports.clone() }; self.tab = Some(view::guarded(r, &self.job)?); } self.fit()?; let r = self.tab()?.go(u.as_str()); if r.is_err() && self.tab()?.closed { self.tab = None; } r?; return self.show();
        }
        self.tab()?; if let Some(s) = size { self.phone = s; self.fit()?; self.tab()?.rest(600)?; }
        match name {
            "look" => { let to = match text(a, "scroll") { "top" => "0", "bottom" => "document.documentElement.scrollHeight", "down" => "scrollY+innerHeight*0.9", "up" => "scrollY-innerHeight*0.9", _ => "" }; if !to.is_empty() { let t = self.tab()?; t.js(&format!("window.scrollTo({{top:{to},behavior:'instant'}})"))?; t.rest(700)?; } }
            "click" => { self.press(n)?; self.tab()?.rest(1200)?; }
            "type" => {
                self.press(n)?; let (t, s) = (self.tab()?, text(a, "text")); let q = json!(s);
                let list = t.js(&format!("(()=>{{const e=window.__agentItems[{n}-1];if(e.tagName!=='SELECT'){{if(e.select)e.select();return 0}}const o=[...e.options].find((o)=>o.text.trim()==={q}||o.value==={q});if(!o)return 1;e.value=o.value;e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));return 2}})()"))?; if list == 1 { return Err("That choice isn’t in the list".into()); }
                if list == 0 { t.ask("Input.insertText", json!({ "text": cut(s, 5000) }))?; } if a["enter"] == json!(true) { t.ask("Input.dispatchKeyEvent", json!({ "type": "keyDown", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "text": "\r" }))?; t.ask("Input.dispatchKeyEvent", json!({ "type": "keyUp", "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13 }))?; } t.rest(900)?;
            }
            _ => return Err("There is no such tool".into()),
        } self.show()
    }
}
fn tools() -> Value {
    let size = json!({ "type": "string", "enum": ["phone", "desktop"], "description": "Screen size. It stays until you change it" }); let n = json!({ "type": "integer", "description": "The number from the list" }); let t = |name: &str, d: &str, p: Value, r: &[&str]| json!({ "name": name, "description": d, "inputSchema": { "type": "object", "properties": p, "required": r } });
    json!([t("open", "Open a page of this project in your own hidden browser. Starts the project if needed. Gives back a picture, what can be pressed, and what is wrong with the page.", json!({ "path": { "type": "string", "description": "Such as / or /about" }, "size": size }), &[]), t("look", "Look again at the page that is open, in another size or further down.", json!({ "size": size, "scroll": { "type": "string", "enum": ["top", "down", "up", "bottom"] } }), &[]), t("click", "Press something on the page.", json!({ "n": n }), &["n"]), t("type", "Fill in a field or pick from a list. Replaces what is in it.", json!({ "n": n, "text": { "type": "string" }, "enter": { "type": "boolean", "description": "Press Enter after it" } }), &["n", "text"])])
}

/// Everything this program starts ends with it, also when it is stopped from outside.
#[cfg(windows)]
fn together() { unsafe extern "system" { fn GetCurrentProcess() -> *mut std::ffi::c_void; } tied(unsafe { GetCurrentProcess() }); }
/// The same for one program it started.
#[cfg(windows)]
pub(crate) fn tie(kid: &std::process::Child) { use std::os::windows::io::AsRawHandle; tied(kid.as_raw_handle().cast()); }
#[cfg(unix)]
pub(crate) fn tie(_: &std::process::Child) {}
#[cfg(windows)]
fn tied(who: *mut std::ffi::c_void) {
    use std::ffi::c_void; #[link(name = "kernel32")] unsafe extern "system" { fn CreateJobObjectW(a: *const c_void, n: *const u16) -> *mut c_void; fn SetInformationJobObject(j: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32; fn AssignProcessToJobObject(j: *mut c_void, p: *mut c_void) -> i32; }
    #[repr(C)] #[derive(Default)] struct Limits { times: [i64; 2], flags: u32, sizes: [usize; 2], active: u32, affinity: usize, class: [u32; 2], io: [u64; 6], memory: [usize; 4] }
    let l = Limits { flags: 0x2000, ..Default::default() }; // end them all when the last handle closes. The handle is ours, and stays open until we are gone
    unsafe { let j = CreateJobObjectW(std::ptr::null(), std::ptr::null()); if !j.is_null() && SetInformationJobObject(j, 9, (&raw const l).cast(), size_of::<Limits>() as u32) != 0 { AssignProcessToJobObject(j, who); } }
}
#[cfg(unix)] static ASKED: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
fn together() { extern "C" fn heard(_: i32) { ASKED.store(true, SeqCst); } unsafe extern "C" { fn signal(n: i32, f: extern "C" fn(i32)) -> usize; } unsafe { for n in [1, 2, 15] { signal(n, heard); } } }

/// Talks with Claude Code: one JSON message on each line.
fn serve(dir: &Path) -> ! {
    together(); let job: Arc<Job> = Default::default(); let out = Arc::new(Mutex::new(std::io::stdout())); let say = { let out = out.clone(); move |mut o: Value| { o["jsonrpc"] = json!("2.0"); let mut w = out.lock().unwrap(); let _ = writeln!(w, "{o}").and_then(|_| w.flush()); } };
    let (to, calls) = mpsc::channel::<Value>(); { let (job, say, dir) = (job.clone(), say.clone(), dir.to_path_buf()); thread::spawn(move || {
        let mut b = Browser::new(&dir, job); loop {
            // Between two calls the page goes on, so what it asks for is still answered.
            let m = match &mut b { Ok(Browser { tab: Some((t, _)), .. }) if !t.closed => match calls.try_recv() { Ok(m) => m, Err(mpsc::TryRecvError::Empty) => { let _ = t.hear(); continue; } Err(_) => return }, _ => match calls.recv() { Ok(m) => m, Err(_) => return } };
            let p = &m["params"]; let r = match &mut b { Ok(b) => { if b.tab.as_ref().is_some_and(|t| t.0.closed) { b.tab = None; } b.call(text(p, "name"), &p["arguments"]) } Err(e) => Err(e.clone()) };
            say(json!({ "id": m["id"], "result": match r { Ok(c) => json!({ "content": c }), Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }) } }));
        } }); }
    let end = { let job = job.clone(); move || -> ! { job.kill(); view::sweep(); std::process::exit(0) } }; #[cfg(unix)] { let end = end.clone(); thread::spawn(move || loop { if ASKED.load(SeqCst) { end(); } thread::sleep(Duration::from_millis(50)); }); }
    for l in std::io::stdin().lock().lines() {
        let Ok(l) = l else { break }; let Ok(m) = serde_json::from_str::<Value>(&l) else { continue }; if m["id"].is_null() { continue; } let id = &m["id"];
        match text(&m, "method") {
            "initialize" => say(json!({ "id": id, "result": { "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"), "capabilities": { "tools": {} }, "serverInfo": { "name": "tokenling-browser", "version": env!("CARGO_PKG_VERSION") } } })), "ping" => say(json!({ "id": id, "result": {} })),
            "tools/list" => say(json!({ "id": id, "result": { "tools": tools() } })), "tools/call" => { let _ = to.send(m); } _ => say(json!({ "id": id, "error": { "code": -32601, "message": "Unknown" } })),
        }
    } end()
}
