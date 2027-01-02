//! A browser nobody sees. It opens a page at phone and desktop size, takes pictures and measures what is easy to miss.
//! It is the Chrome or Edge you already have, started with an empty profile of its own and no window.
use crate::{agents::Job, browser::Rules, store::text, sys::*};
use base64::Engine;
use serde_json::{json, Value};
use std::{collections::VecDeque, fs, net::TcpStream, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::Mutex, thread::sleep, time::{Duration, Instant}};
use tungstenite::{stream::MaybeTlsStream, Message, WebSocket};

const MEASURE: &str = r###"(() => { const v = innerWidth, seen = (e) => { const r = e.getBoundingClientRect(), s = getComputedStyle(e); return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none'; }, name = (e) => (e.innerText || e.getAttribute('aria-label') || e.tagName).trim().replace(/\s+/g, ' ').slice(0, 40), all = [...document.querySelectorAll('body *')].slice(0, 6000).filter(seen);
  return { title: document.title.slice(0, 80), lang: document.documentElement.lang, dir: document.documentElement.dir, words: (document.body.innerText || '').trim().split(/\s+/).length, widerThanScreenBy: Math.max(0, document.documentElement.scrollWidth - v), sticksOut: all.filter((e) => e.getBoundingClientRect().right > v + 4).map(name).slice(0, 6), smallToTap: all.filter((e) => /^(A|BUTTON|SELECT|INPUT)$/.test(e.tagName) && Math.min(e.getBoundingClientRect().height, e.getBoundingClientRect().width) < 24).map(name).slice(0, 8), smallText: all.filter((e) => e.children.length === 0 && e.innerText && parseFloat(getComputedStyle(e).fontSize) < 12).map(name).slice(0, 6), picturesWithoutText: [...document.images].filter((i) => !i.hasAttribute('alt')).length, brokenPictures: [...document.images].filter((i) => i.complete && !i.naturalWidth).length, fieldsWithoutName: [...document.querySelectorAll('input:not([type=hidden]),select,textarea')].filter((e) => !(e.labels && e.labels.length) && !e.getAttribute('aria-label') && !e.getAttribute('aria-labelledby') && !e.title).length,
    links: [...new Set([...document.links].map((a) => a.href.split('#')[0]).filter((h) => h.startsWith(location.origin) && h !== location.href.split('#')[0] && !/\.(pdf|zip|png|jpe?g|svg|ics)$|logout|sign-?out|delete/i.test(h)))].slice(0, 2) }; })()"###;
pub(crate) fn browser() -> Option<PathBuf> { let mut l: Vec<PathBuf> = std::env::var_os("CHROME_PATH").map(PathBuf::from).into_iter().collect(); l.extend(["C:/Program Files/Google/Chrome/Application/chrome.exe", "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe", "C:/Program Files/Microsoft/Edge/Application/msedge.exe", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge", "/usr/bin/google-chrome", "/usr/bin/chromium"].map(PathBuf::from)); l.into_iter().find(|p| p.is_file()) }
/// Closed and cleaned up whatever happens.
pub(crate) struct Open { kid: Child, dir: PathBuf }
impl Drop for Open { fn drop(&mut self) { kill_tree(self.kid.id()); let _ = self.kid.kill(); let _ = self.kid.wait(); for _ in 0..20 { if fs::remove_dir_all(&self.dir).is_ok() || !self.dir.exists() { break; } sleep(Duration::from_millis(100)); } } }
pub(crate) struct Tab { ws: WebSocket<MaybeTlsStream<TcpStream>>, id: u64, session: String, news: VecDeque<Value>, pub errors: Vec<String>, rules: Option<Rules>, target: String, pub closed: bool }
impl Tab {
    /// One message, or nothing after a quarter of a second.
    pub fn hear(&mut self) -> Res<Option<Value>> {
        let m = match self.ws.read() { Ok(Message::Text(t)) => t, Ok(Message::Close(_)) => { self.closed = true; return Err("The browser closed".into()) }, Ok(_) => return Ok(None), Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None), Err(e) => { self.closed = true; return Err(cut(&e.to_string(), 160)) } };
        let v: Value = serde_json::from_str(m.as_str()).map_err(es)?; let p = &v["params"]; let bad = match text(&v, "method") {
            "Runtime.consoleAPICalled" if p["type"] == "error" => p["args"].as_array().into_iter().flatten().map(|a| a["value"].as_str().map(String::from).unwrap_or_else(|| text(a, "description").into())).collect::<Vec<_>>().join(" "),
            "Runtime.exceptionThrown" => format!("Uncaught {}", [text(&p["exceptionDetails"]["exception"], "description"), text(&p["exceptionDetails"], "text")].into_iter().find(|s| !s.is_empty()).unwrap_or("")), "Log.entryAdded" if p["entry"]["level"] == "error" => text(&p["entry"], "text").into(), _ => String::new() };
        if !bad.is_empty() && !bad.contains("BLOCKED_BY_CLIENT") { self.note(&bad); } if self.rules.is_some() { self.guard(&v)?; }
        if text(&v, "method") == "Page.javascriptDialogOpening" { self.say("Page.handleJavaScriptDialog", json!({ "accept": false }))?; } Ok(Some(v))
    }
    fn say(&mut self, how: &str, p: Value) -> Res<u64> { self.id += 1; let mut o = json!({ "id": self.id, "method": how, "params": p }); if !self.session.is_empty() { o["sessionId"] = json!(self.session); } self.ws.send(Message::text(o.to_string())).map_err(es)?; Ok(self.id) }
    pub fn ask(&mut self, how: &str, p: Value) -> Res<Value> { let (id, from) = (self.say(how, p)?, Instant::now()); loop { if from.elapsed() > Duration::from_secs(45) { return Err("The page took too long".into()); } if let Some(mut v) = self.hear()? { if v["id"] == id { return if v["error"].is_object() { Err(cut(text(&v["error"], "message"), 160)) } else { Ok(v["result"].take()) }; } self.news.push_back(v); if self.news.len() > 400 { self.news.pop_front(); } } } }
    pub fn js(&mut self, code: &str) -> Res<Value> { let mut r = self.ask("Runtime.evaluate", json!({ "expression": code, "returnByValue": true, "awaitPromise": true }))?; if r["exceptionDetails"].is_object() { return Err("The page couldn’t be measured".into()); } Ok(r["result"]["value"].take()) }
    pub fn rest(&mut self, ms: u64) -> Res<()> { let from = Instant::now(); while from.elapsed() < Duration::from_millis(ms) { self.hear()?; } Ok(()) }
    pub fn go(&mut self, url: &str) -> Res<()> {
        self.news.clear(); let r = self.ask("Page.navigate", json!({ "url": url }))?; let e = text(&r, "errorText"); if !e.is_empty() { return Err(format!("{} loading '{}'", e.trim_start_matches("net::"), cut(url, 120))); } let from = Instant::now();
        loop { while let Some(v) = self.news.pop_front() { if text(&v, "method") == "Page.loadEventFired" { return self.rest(2500); } } if from.elapsed() > Duration::from_secs(45) { return Err("The page took too long".into()); } if let Some(v) = self.hear()? { self.news.push_back(v); } }
    }
    fn note(&mut self, s: &str) { let s = cut(s, 160); if self.errors.len() < 6 && !(self.rules.is_some() && self.errors.contains(&s)) { self.errors.push(s); } }
    fn ws_fast(&mut self) { if let MaybeTlsStream::Plain(s) = self.ws.get_mut() { let _ = s.set_read_timeout(Some(Duration::from_millis(40))); } }
    /// To the browser itself, not the page.
    fn top(&mut self, how: &str, p: Value) -> Res<u64> { let s = std::mem::take(&mut self.session); let r = self.say(how, p); self.session = s; r }
    fn guard(&mut self, v: &Value) -> Res<()> {
        let p = &v["params"]; match text(v, "method") {
            "Fetch.requestPaused" => { let id = &p["requestId"]; if self.rules.as_ref().is_some_and(|r| r.may(p)) { self.say("Fetch.continueRequest", json!({ "requestId": id }))?; } else { self.note(&format!("Blocked, it is outside this project: {} {}", text(&p["request"], "method"), text(&p["request"], "url"))); self.say("Fetch.failRequest", json!({ "requestId": id, "errorReason": "BlockedByClient" }))?; } }
            "Target.attachedToTarget" if p["targetInfo"]["type"] == "page" && text(&p["targetInfo"], "targetId") != self.target => { if p["waitingForDebugger"] == true { self.note("It opened a new tab, which stays closed here"); } self.top("Target.closeTarget", json!({ "targetId": p["targetInfo"]["targetId"] }))?; }
            "Page.javascriptDialogOpening" => self.note(&format!("The page asked \"{}\" and got No", text(p, "message"))), _ => {}
        } Ok(())
    }
    /// Real screens, one below the other: a stretched window would blow up full-height headers.
    fn shot(&mut self, dir: &Path, name: &str, w: u32, h: u32, screens: u32) -> Res<Value> {
        self.ask("Emulation.setDeviceMetricsOverride", json!({ "width": w, "height": h, "deviceScaleFactor": 1, "mobile": false }))?; self.js("window.scrollTo(0, 0)")?; self.rest(900)?; let m = self.js(MEASURE)?; let tall = self.js("document.documentElement.scrollHeight")?.as_f64().unwrap_or(0.0);
        for i in 0..screens { if i > 0 { if (i * h) as f64 >= tall - 40.0 { break; } self.js(&format!("window.scrollTo({{ top: {}, behavior: 'instant' }})", i * h))?; self.rest(900)?; } let p = self.ask("Page.captureScreenshot", json!({ "format": "png" }))?; let b = base64::engine::general_purpose::STANDARD.decode(text(&p, "data")).map_err(es)?; fs::write(dir.join(format!("{name}-{}.png", i + 1)), b).map_err(es)?; } Ok(m)
    }
}
/// The profiles this program made, for when it has to stop at once.
static OWN: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
pub(crate) fn sweep() { for d in OWN.lock().unwrap().iter() { for _ in 0..20 { if !d.exists() || fs::remove_dir_all(d).is_ok() { break; } sleep(Duration::from_millis(100)); } } }
fn start(job: Option<&Job>, more: &[&str]) -> Res<(Tab, Open)> {
    let exe = browser().ok_or("Chrome or Edge is needed to look at pages")?; let own = std::env::temp_dir().join(format!("tokenling-look-{}-{}{}", std::process::id(), b36(millis()), dice(4))); fs::create_dir_all(&own).map_err(es)?; let mut c = Command::new(exe); quiet(&mut c); #[cfg(unix)] { use std::os::unix::process::CommandExt; c.process_group(0); }
    c.arg(format!("--user-data-dir={}", own.display())).args(["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--disable-background-networking", "--disable-component-update", "--mute-audio", "--hide-scrollbars", "--window-size=1280,900"]).args(more).arg("about:blank").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    OWN.lock().unwrap().push(own.clone()); let open = Open { kid: c.spawn().map_err(es)?, dir: own.clone() }; if let Some(j) = job { j.hold_tree(open.kid.id()); } let from = Instant::now(); let (port, path) = loop { if let Some((p, q)) = fs::read_to_string(own.join("DevToolsActivePort")).ok().and_then(|s| { let (p, q) = s.trim().split_once('\n')?; Some((p.trim().parse::<u16>().ok()?, q.trim().to_string())) }) { break (p, q); } if from.elapsed() > Duration::from_secs(30) { return Err("The browser didn’t start".into()); } sleep(Duration::from_millis(80)); };
    let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}{path}")).map_err(|e| cut(&e.to_string(), 160))?; if let MaybeTlsStream::Plain(s) = ws.get_mut() { let _ = s.set_read_timeout(Some(Duration::from_millis(250))); }
    let mut t = Tab { ws, id: 0, session: String::new(), news: VecDeque::new(), errors: vec![], rules: None, target: String::new(), closed: false }; t.ask("Browser.setDownloadBehavior", json!({ "behavior": "deny" }))?; let id = t.ask("Target.createTarget", json!({ "url": "about:blank" }))?["targetId"].clone(); t.target = id.as_str().unwrap_or("").into(); t.session = text(&t.ask("Target.attachToTarget", json!({ "targetId": id, "flatten": true }))?, "sessionId").into();
    for k in ["Page", "Runtime", "Log"] { t.ask(&format!("{k}.enable"), json!({}))?; } t.ask("Emulation.setDeviceMetricsOverride", json!({ "width": 1280, "height": 900, "deviceScaleFactor": 1, "mobile": false }))?; Ok((t, open))
}
/// For a page of the app's own, such as the cutting table. Nobody else can reach it.
pub(crate) fn own() -> Res<(Tab, Open)> { start(None, &[]) }
/// For a page out of a design kit: it reaches this computer’s own address and nothing else. Everything else would go through a door that isn’t there.
pub(crate) fn sealed() -> Res<(Tab, Open)> { let (mut t, open) = start(None, &["--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1", "--proxy-server=127.0.0.1:1", "--proxy-bypass-list=127.0.0.1", "--force-webrtc-ip-handling-policy=disable_non_proxied_udp"])?; t.ws_fast(); t.ask("Page.addScriptToEvaluateOnNewDocument", json!({ "source": "delete window.RTCPeerConnection;delete window.webkitRTCPeerConnection;window.open=()=>null" }))?; Ok((t, open)) }
/// One that only loads what the rules allow. A new tab is closed before it loads anything.
pub(crate) fn guarded(rules: Rules, job: &Job) -> Res<(Tab, Open)> {
    let ports = json!(rules.ports()); let (mut t, open) = start(Some(job), &[])?; t.rules = Some(rules); t.ws_fast(); t.top("Target.setAutoAttach", json!({ "autoAttach": true, "waitForDebuggerOnStart": true, "flatten": true }))?;
    t.ask("Network.enable", json!({}))?; t.ask("Network.setBypassServiceWorker", json!({ "bypass": true }))?; t.ask("Fetch.enable", json!({ "patterns": [{ "urlPattern": "*" }] }))?;
    t.ask("Page.addScriptToEvaluateOnNewDocument", json!({ "source": GUARD.replace("PORTS", &ports.to_string()) }))?; Ok((t, open))
}
/// One for pages this program wrote itself, with no way to the internet.
pub(crate) fn alone() -> Res<(Tab, Open)> { let (mut t, open) = start(None, &[])?; t.ws_fast(); t.ask("Network.enable", json!({}))?; t.ask("Network.setBlockedURLs", json!({ "urls": ["http://*", "https://*", "ws://*", "wss://*", "ftp://*"] }))?; t.ask("Network.emulateNetworkConditions", json!({ "offline": true, "latency": 0, "downloadThroughput": -1, "uploadThroughput": -1 }))?; Ok((t, open)) }
/// Live connections don't pass the rules, so they are held back in the page itself.
const GUARD: &str = r"{const W=WebSocket,ok=PORTS;window.WebSocket=new Proxy(W,{construct(t,a){const u=new URL(a[0],location.href);if(!/^(localhost|127\.0\.0\.1|\[::1\])$/.test(u.hostname)||!ok.includes(+u.port))throw new DOMException('Not from this browser','SecurityError');return new t(...a)}});delete window.RTCPeerConnection;delete window.webkitRTCPeerConnection}";
pub fn view(url: &str, dir: &Path) -> Res<Value> {
    let (mut t, open) = start(None, &[])?;
    t.go(url)?; let a = t.shot(dir, "1-desktop", 1280, 900, 2)?; let b = t.shot(dir, "1-phone", 390, 844, 3)?; let links: Vec<String> = a["links"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect(); let bare = |mut v: Value| { if let Some(o) = v.as_object_mut() { o.shift_remove("links"); } v };
    let mut out = vec![json!({ "page": "first page", "desktop": bare(a), "phone": bare(b) })]; let mut n = 2;
    if url.starts_with("http:") || url.starts_with("https:") { for l in links { if t.go(&l).is_err() { continue; } let name = format!("{n}-phone"); n += 1; if let Ok(m) = t.shot(dir, &name, 390, 844, 2) { let p = l.splitn(4, '/').nth(3).unwrap_or(""); out.push(json!({ "page": format!("/{}", p.split(['?', '#']).next().unwrap_or("")), "phone": bare(m) })); } } }
    let errors = std::mem::take(&mut t.errors); let _ = t.say("Browser.close", json!({})); drop(t); drop(open); Ok(json!({ "pages": out, "errors": errors }))
}
