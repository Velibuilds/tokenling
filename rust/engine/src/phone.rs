//! Your phone and tablet reach the cards through this. It listens on this computer only; Tailscale carries it to your own
//! devices over a private, encrypted connection. A device must be paired once with the code shown on the Phone card.
use crate::sys::*;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{BufRead, BufReader, Read, Write}, net::{TcpListener, TcpStream}, path::Path, process::Command, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, mpsc, Arc, Mutex}, thread, time::Duration};

macro_rules! re { ($n:ident, $r:expr) => { static $n: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new($r).unwrap()); } }
const FILES: [(&str, &str); 31] = [("/index.html", "index.html"), ("/place.js", "place.js"), ("/app.js", "app.js"), ("/home.js", "home.js"), ("/more.js", "more.js"), ("/chan.js", "chan.js"), ("/sprites.js", "sprites.js"), ("/style.css", "style.css"), ("/looks.css", "looks.css"), ("/tint.css", "tint.css"), ("/look.js", "look.js"), ("/web/web.js", "web/web.js"), ("/window.js", "window.js"), ("/window.css", "window.css"), ("/content.css", "content.css"), ("/content-page.js", "content-page.js"), ("/grow.js", "grow.js"), ("/repeat.js", "repeat.js"), ("/md.js", "md.js"), ("/web/live.js", "web/live.js"), ("/web/live.css", "web/live.css"), ("/web/app.js", "web/app.js"), ("/web/qrcode.js", "web/qrcode.js"), ("/web/phone.css", "web/phone.css"), ("/web/phone.js", "web/phone.js"), ("/web/pair.js", "web/pair.js"), ("/web/manifest.webmanifest", "web/manifest.webmanifest"), ("/web/icon.png", "web/icon.png"), ("/fonts/pixel.ttf", "fonts/pixel.ttf"), ("/fonts/mono.ttf", "fonts/mono.ttf"), ("/fonts/monob.ttf", "fonts/monob.ttf")];
/// What a device may load before it is paired.
const OPEN: [&str; 9] = ["/style.css", "/looks.css", "/web/phone.css", "/web/pair.js", "/web/manifest.webmanifest", "/web/icon.png", "/fonts/pixel.ttf", "/fonts/mono.ttf", "/fonts/monob.ttf"];
const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self'; manifest-src 'self'; frame-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'";
const LONGEST: usize = 65536;
/// A file from a paired device: 15 MB, as text.
const FILE: usize = 21 << 20;
fn kind(f: &str) -> &'static str { match f.rsplit('.').next().unwrap_or("") { "html" => "text/html; charset=utf-8", "js" => "text/javascript; charset=utf-8", "css" => "text/css; charset=utf-8", "ttf" => "font/ttf", "png" => "image/png", "webmanifest" => "application/manifest+json", _ => "application/octet-stream" } }
fn hash(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
fn secret(n: usize) -> String { let mut b = vec![0u8; n]; getrandom::fill(&mut b).expect("the computer gives random numbers"); b.iter().map(|b| format!("{b:02x}")).collect() }
fn six() -> String { loop { let mut b = [0u8; 4]; getrandom::fill(&mut b).expect("the computer gives random numbers"); let n = u32::from_le_bytes(b); if n < 4_294_000_000 { return format!("{:06}", n % 1_000_000); } } }
/// Takes as long for a wrong guess as for a right one.
fn same(a: &str, b: &str) -> bool { let (a, b) = (hash(a), hash(b)); a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| n | (x ^ y)) == 0 }
/// What goes on the <html> of a page the phone asks for.
pub fn mark(html: &str, look: &str) -> String { if look == "pixel" { html.into() } else { html.replacen("<html lang=\"en\"", &format!("<html lang=\"en\" data-look=\"{look}\" class=\"smooth\""), 1) } }

pub struct Around {
    /// One of the pages, by its name.
    pub page: Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>, pub look: Box<dyn Fn() -> String + Send + Sync>,
    /// What a paired device asks for. Nothing back means there is no such request.
    pub api: Box<dyn Fn(&str, &Value) -> Option<Value> + Send + Sync>, pub save: Box<dyn Fn(&[Value]) + Send + Sync>, pub paired: Box<dyn Fn() + Send + Sync>,
}
struct Code { code: String, until: u64, tries: u32 }
struct Stream { device: String, to: mpsc::Sender<String> }
pub struct In { a: Around, port: AtomicUsize, devices: Mutex<Vec<Value>>, code: Mutex<Code>, streams: Mutex<Vec<Stream>>, open: AtomicUsize, closing: AtomicBool }
#[derive(Clone)]
pub struct Phone(pub Arc<In>);

struct Ask { how: String, path: String, heads: Vec<(String, String)>, body: Vec<u8> }
impl Ask { fn head(&self, k: &str) -> &str { self.heads.iter().find(|h| h.0 == k).map(|h| h.1.as_str()).unwrap_or("") } }
enum Bad { Gone, Say(u16, &'static str) }
fn line(r: &mut impl BufRead, left: &mut usize) -> Result<String, Bad> { let mut b = vec![]; let n = r.by_ref().take(*left as u64 + 1).read_until(b'\n', &mut b).map_err(|_| Bad::Gone)?; if n == 0 { return Err(Bad::Gone); } if n > *left { return Err(Bad::Say(431, "Too long")); } *left -= n; Ok(String::from_utf8_lossy(&b).trim_end_matches(['\r', '\n']).to_string()) }
fn read(r: &mut impl BufRead, most: impl Fn(&Ask) -> usize) -> Result<Ask, Bad> {
    let mut left = 32768; let first = line(r, &mut left)?; let mut p = first.split(' '); let (Some(how), Some(at), Some(v)) = (p.next(), p.next(), p.next()) else { return Err(Bad::Say(400, "Not here")) }; if !v.starts_with("HTTP/1.") { return Err(Bad::Say(400, "Not here")); }
    let mut heads: Vec<(String, String)> = vec![]; loop { let l = line(r, &mut left)?; if l.is_empty() { break; } let Some((k, v)) = l.split_once(':') else { return Err(Bad::Say(400, "Not here")) }; heads.push((k.trim().to_ascii_lowercase(), v.trim().into())); }
    let path = at.split(['?', '#']).next().unwrap_or("").to_string(); let mut a = Ask { how: how.into(), path, heads, body: vec![] }; if a.heads.iter().filter(|h| h.0 == "host").count() != 1 { return Err(Bad::Say(400, "Not here")); } if a.how != "POST" { return Ok(a); } let most = most(&a);
    if a.head("transfer-encoding").eq_ignore_ascii_case("chunked") { loop { let mut l = 64; let n = usize::from_str_radix(line(r, &mut l)?.split(';').next().unwrap_or("").trim(), 16).map_err(|_| Bad::Say(400, "Not here"))?; if a.body.len().saturating_add(n) > most { return Err(Bad::Say(413, "Too long")); } let was = a.body.len(); a.body.resize(was + n, 0); r.read_exact(&mut a.body[was..]).map_err(|_| Bad::Gone)?; let _ = line(r, &mut l); if n == 0 { break; } } }
    else { let n = match a.head("content-length") { "" => 0, s => s.parse::<usize>().map_err(|_| Bad::Say(400, "Not here"))? }; if n > most { return Err(Bad::Say(413, "Too long")); } a.body = vec![0; n]; r.read_exact(&mut a.body).map_err(|_| Bad::Gone)?; } Ok(a)
}
fn give(w: &mut TcpStream, code: u16, heads: &[(&str, &str)], body: &[u8]) {
    let why = match code { 200 => "OK", 400 => "Bad Request", 401 => "Unauthorized", 403 => "Forbidden", 404 => "Not Found", 413 => "Payload Too Large", 431 => "Request Header Fields Too Large", 503 => "Service Unavailable", _ => "Error" };
    let mut s = format!("HTTP/1.1 {code} {why}\r\nx-content-type-options: nosniff\r\nreferrer-policy: no-referrer\r\nconnection: close\r\ncontent-length: {}\r\n", body.len()); for (k, v) in heads { s.push_str(&format!("{k}: {v}\r\n")); } s.push_str("\r\n"); let mut b = s.into_bytes(); b.extend_from_slice(body); let _ = w.write_all(&b); let _ = w.flush();
}
fn say(w: &mut TcpStream, code: u16, v: &Value, more: &[(&str, &str)]) { let mut h = vec![("content-type", "application/json"), ("cache-control", "no-store")]; h.extend_from_slice(more); give(w, code, &h, v.to_string().as_bytes()); }

/// The key a device was given when it was paired.
fn key(a: &Ask) -> Option<String> { re!(LB, r"(?:^|;\s*)lb=([a-f0-9]{64})"); Some(LB.captures(a.head("cookie"))?[1].to_string()) }
/// Lax, so the page also knows you when it is opened from the home screen or another app. Requests from other sites are refused by where they come from.
fn cookie(a: &Ask, k: &str) -> String { format!("lb={k}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000{}", if a.head("x-forwarded-proto") == "https" { "; Secure" } else { "" }) }

impl Phone {
    pub fn new(port: u16, devices: Vec<Value>, a: Around) -> Self { let p = Phone(Arc::new(In { a, port: AtomicUsize::new(port as usize), devices: Mutex::new(devices), code: Mutex::new(Code { code: String::new(), until: 0, tries: 0 }), streams: Default::default(), open: Default::default(), closing: Default::default() })); p.new_code(); p }
    pub fn port(&self) -> u16 { self.0.port.load(SeqCst) as u16 }
    pub fn new_code(&self) { *self.0.code.lock().unwrap() = Code { code: six(), until: millis() + 600_000, tries: 0 }; }
    fn fresh_code(&self) { if millis() > self.0.code.lock().unwrap().until { self.new_code(); } }
    pub fn current(&self) -> Value { self.fresh_code(); let c = self.0.code.lock().unwrap(); json!({ "code": c.code, "until": c.until, "port": self.port(), "devices": self.0.devices.lock().unwrap().iter().map(|d| json!({ "id": d["id"], "name": d["name"], "seen": d["seen"] })).collect::<Vec<_>>() }) }
    fn change(&self, f: impl FnOnce(&mut Vec<Value>)) { let l = { let mut d = self.0.devices.lock().unwrap(); f(&mut d); d.clone() }; (self.0.a.save)(&l); }
    pub fn remove(&self, id: &str) { self.change(|l| l.retain(|d| d["id"] != id)); self.0.streams.lock().unwrap().retain(|s| s.device != id); }
    /// News for every open page.
    pub fn send(&self, name: &str, v: &Value) { let mut l = self.0.streams.lock().unwrap(); if l.is_empty() { return; } let m = format!("event: {name}\ndata: {v}\n\n"); l.retain(|s| s.to.send(m.clone()).is_ok()); }
    pub fn close(&self) { self.0.closing.store(true, SeqCst); self.0.streams.lock().unwrap().clear(); let _ = TcpStream::connect_timeout(&([127, 0, 0, 1], self.port()).into(), Duration::from_millis(300)); }
    pub fn listen(&self) -> bool {
        let l = match TcpListener::bind(("127.0.0.1", self.port())) { Ok(l) => l, Err(e) => { eprintln!("phone: {e}"); return false; } }; if let Ok(a) = l.local_addr() { self.0.port.store(a.port() as usize, SeqCst); }
        let me = self.clone(); thread::spawn(move || for c in l.incoming() { if me.0.closing.load(SeqCst) { return; } let Ok(mut c) = c else { thread::sleep(Duration::from_millis(100)); continue }; if me.0.open.fetch_add(1, SeqCst) >= 128 { me.0.open.fetch_sub(1, SeqCst); give(&mut c, 503, &[], b""); continue; }
            let p = me.clone(); let go = move || { struct Done(Arc<In>); impl Drop for Done { fn drop(&mut self) { self.0.open.fetch_sub(1, SeqCst); } } let _d = Done(p.0.clone()); p.handle(c); }; if thread::Builder::new().stack_size(1 << 20).spawn(go).is_err() { me.0.open.fetch_sub(1, SeqCst); } }); true
    }
    fn who(&self, a: &Ask) -> Option<String> {
        let h = hash(&key(a)?); let (id, seen) = { let l = self.0.devices.lock().unwrap(); let d = l.iter().find(|d| d["hash"] == h.as_str())?; (d["id"].as_str()?.to_string(), d["seen"].as_u64().unwrap_or(0)) };
        if millis().saturating_sub(seen) > 3_600_000 { self.change(|l| for d in l { if d["id"] == id.as_str() { d["seen"] = json!(millis()); } }); } Some(id)
    }
    fn handle(&self, c: TcpStream) {
        let _ = c.set_read_timeout(Some(Duration::from_secs(20))); let _ = c.set_write_timeout(Some(Duration::from_secs(20))); let _ = c.set_nodelay(true); let Ok(mut w) = c.try_clone() else { return }; let mut r = BufReader::new(c); let no = |w: &mut TcpStream, code, t: &str| say(w, code, &json!({ "error": t }), &[]);
        let a = match read(&mut r, |a| if a.path == "/api/addfile" && self.who(a).is_some() { FILE } else { LONGEST }) { Ok(a) => a, Err(Bad::Gone) => return, Err(Bad::Say(n, t)) => { no(&mut w, n, t); let _ = w.shutdown(std::net::Shutdown::Write); let _ = r.get_ref().set_read_timeout(Some(Duration::from_millis(500))); let mut b = [0u8; 8192]; for _ in 0..64 { if !matches!(r.read(&mut b), Ok(n) if n > 0) { break; } } return; } };
        re!(PORT, r":\d+$"); let h = a.head("host").to_lowercase(); let h = PORT.replace(&h, ""); if !(h == "localhost" || h == "127.0.0.1" || h.ends_with(".ts.net")) { return no(&mut w, 403, "Not here"); }
        let (me, p) = (self.who(&a), a.path.as_str());
        if a.how == "GET" {
            let file = |w: &mut TcpStream, f: &str, k: &str| { let Some(mut b) = (self.0.a.page)(f) else { return no(w, 404, "Not here") }; if f.ends_with(".html") { b = mark(&String::from_utf8_lossy(&b), &(self.0.a.look)()).into_bytes(); } let mut h = vec![("content-type", kind(f)), ("content-security-policy", CSP), ("cache-control", if f == "web/pair.html" || !k.is_empty() { "no-store" } else { "no-cache" })]; if !k.is_empty() { h.push(("set-cookie", k)); } give(w, 200, &h, &b); };
            if p == "/" { let Some((_, k)) = me.as_ref().zip(key(&a)) else { return file(&mut w, "web/pair.html", "") }; return file(&mut w, "web/app.html", &cookie(&a, &k)); }
            if let Some((_, f)) = FILES.iter().find(|x| x.0 == p) { return if me.is_some() || OPEN.contains(&p) { file(&mut w, f, "") } else { no(&mut w, 401, "Pair first") }; }
            if p == "/events" { let Some(id) = me else { return no(&mut w, 401, "Pair first") }; return self.stream(w, id); } return no(&mut w, 404, "Not here");
        }
        if a.how != "POST" || !p.starts_with("/api/") { return no(&mut w, 404, "Not here"); } re!(FROM, r"^https?://([^/?#@]+)$"); let from = a.head("origin").to_lowercase(); let from = FROM.captures(&from).map(|c| c[1].to_string()).unwrap_or_default();
        if from.is_empty() || from != a.head("host").to_lowercase() || !a.head("content-type").starts_with("application/json") { return no(&mut w, 403, "Not here"); }
        let v: Value = if a.body.is_empty() { json!({}) } else { match serde_json::from_slice(&a.body) { Ok(v) => v, Err(_) => return no(&mut w, 400, "Not here") } };
        if p == "/api/pair" {
            self.fresh_code(); let given = plain(&v["code"]); let right = { let mut c = self.0.code.lock().unwrap(); let ok = given.chars().count() == 6 && same(&given, &c.code); if ok { c.until = 0; } else { c.tries += 1; if c.tries >= 5 { c.until = 0; } } ok }; self.fresh_code();
            if !right { return no(&mut w, 403, "That code isn’t right. Check the Phone card on your computer."); }
            let (token, id) = (secret(32), secret(4)); let name = cut(Some(plain(&v["name"])).filter(|s| !s.is_empty()).as_deref().unwrap_or("Phone"), 40); self.change(|l| l.push(json!({ "id": id, "name": name, "hash": hash(&token), "seen": millis() }))); (self.0.a.paired)();
            return say(&mut w, 200, &json!({ "ok": true }), &[("set-cookie", &cookie(&a, &token))]);
        }
        if me.is_none() { return no(&mut w, 401, "Pair first"); } match (self.0.a.api)(&p[5..], &v) { None => no(&mut w, 404, "Not here"), Some(Value::Null) => say(&mut w, 200, &json!({ "ok": true }), &[]), Some(o) => say(&mut w, 200, &o, &[]) }
    }
    fn stream(&self, mut w: TcpStream, device: String) {
        let head = "HTTP/1.1 200 OK\r\nx-content-type-options: nosniff\r\nreferrer-policy: no-referrer\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\nx-accel-buffering: no\r\nconnection: close\r\n\r\n: \n\n"; let (to, from) = mpsc::channel(); self.0.streams.lock().unwrap().push(Stream { device, to }); if w.write_all(head.as_bytes()).is_err() { return; }
        loop { let m = match from.recv_timeout(Duration::from_secs(25)) { Ok(m) => m, Err(mpsc::RecvTimeoutError::Timeout) => ": \n\n".into(), Err(_) => return }; if w.write_all(m.as_bytes()).is_err() { return; } }
    }
}
fn plain(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null | Value::Bool(false) => String::new(), Value::Number(n) if n.as_f64() == Some(0.0) => String::new(), v => v.to_string() } }

// ---- Tailscale, through its own command
fn parse(s: &str) -> Option<Value> { serde_json::from_str(s).ok().or_else(|| serde_json::from_str(&s[s.find('{')?..]).ok()) }
fn exe() -> String { std::env::var("TOKENLING_TAILSCALE").ok().filter(|s| !s.is_empty()).or_else(|| ["C:\\Program Files\\Tailscale\\tailscale.exe", "C:\\Program Files (x86)\\Tailscale\\tailscale.exe", "/Applications/Tailscale.app/Contents/MacOS/Tailscale"].into_iter().find(|p| Path::new(p).exists()).map(String::from)).unwrap_or_else(|| "tailscale".into()) }
fn cmd(e: &str, args: &[&str], secs: u64) -> Option<Out> { let mut c = Command::new(e); c.args(args).env("TAILSCALE_BE_CLI", "1"); match run(&mut c, Duration::from_secs(secs)) { Ok(o) => Some(o), Err(x) if x.kind() == std::io::ErrorKind::NotFound => None, Err(x) => Some(Out { ok: false, out: String::new(), err: x.to_string() }) } }
pub fn tail(port: u16) -> Value {
    let Some(s) = cmd(&exe(), &["status", "--json"], 12) else { return json!({ "tail": "missing" }) }; let Some(j) = parse(&s.out).filter(|j| j["BackendState"] == "Running" && j["Self"].is_object()) else { return json!({ "tail": "off" }) };
    let host = j["Self"]["DNSName"].as_str().unwrap_or("").trim_end_matches('.').to_string(); let v = cmd(&exe(), &["serve", "status", "--json"], 12).and_then(|o| parse(&o.out)).unwrap_or_default(); let own = Regex::new(&format!(r"(127\.0\.0\.1|localhost):{port}/?$")).unwrap(); let web = v["Web"].as_object();
    for (k, w) in web.into_iter().flatten() { if w["Handlers"].as_object().into_iter().flatten().any(|h| own.is_match(h.1["Proxy"].as_str().unwrap_or(""))) { return json!({ "tail": "on", "url": format!("https://{}", k.strip_suffix(":443").unwrap_or(k)) }); } }
    json!({ "tail": "ready", "host": host, "taken": web.is_some_and(|w| w.keys().any(|k| k.ends_with(":443"))) || v["TCP"]["443"].is_object() })
}
/// Private to your own devices. This never uses Funnel, which would open it to the internet.
pub fn tail_on(port: u16, taken: bool) -> Value {
    let p = port.to_string(); let mut args = vec!["serve", "--bg"]; if taken { args.push("--https=8443"); } args.push(&p); let r = cmd(&exe(), &args, 20).unwrap_or(Out { ok: false, out: String::new(), err: "Tailscale isn’t installed".into() }); if r.ok { return json!({}); }
    re!(LINK, r"https://login\.tailscale\.com/\S+"); let all = format!("{}{}", r.out, r.err); if let Some(m) = LINK.find(&all) { return json!({ "link": m.as_str() }); }
    if cfg!(windows) { let q = |x: &str| format!("'{}'", x.replace('\'', "''")); let l: Vec<String> = args.iter().map(|x| q(x)).collect(); if cmd("powershell.exe", &["-NoProfile", "-Command", &format!("Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -WindowStyle Hidden", q(&exe()), l.join(","))], 60).is_some_and(|o| o.ok) { return json!({}); } }
    let t = [r.err, r.out].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| "Tailscale said no".into()); json!({ "error": cut(t.trim().lines().last().unwrap_or(""), 90) })
}
