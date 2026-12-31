//! An agent's hidden browser, on small practice projects. Needs Chrome or Edge, and node for the one with its own server.
use serde_json::{json, Value};
use std::{fs, io::{BufRead, BufReader, Write}, net::{TcpListener, TcpStream}, path::{Path, PathBuf}, process::{Child, ChildStdin, ChildStdout, Command, Stdio}, thread::sleep, time::{Duration, Instant}};

const HOME: &str = r#"<!doctype html><html lang="en"><title>Try shop</title><style>body{font:16px sans-serif;margin:20px}.wide{width:700px}</style><h1>Shop</h1><div class="wide">Wide box</div><label>Name <input id="n"></label><select aria-label="Size"><option>Small</option><option>Large</option></select><button onclick="document.getElementById('o').setAttribute('aria-label','Hello '+document.getElementById('n').value)">Say hello</button><button id="o">Nobody</button><a href="https://example.com/">Outside</a> <a href="about.html">About</a> <a href="about.html" target="_blank">New tab</a> <a href="../outside.html">Up</a><script>fetch('https://example.com/x',{method:'POST',body:'a'}).catch(()=>{})</script></html>"#;
struct Dir(PathBuf); impl Drop for Dir { fn drop(&mut self) { for _ in 0..20 { if fs::remove_dir_all(&self.0).is_ok() { break; } sleep(Duration::from_millis(100)); } } }
fn project(name: &str, files: &[(&str, &str)]) -> Dir { let d = std::env::temp_dir().join(format!("tokenling-try-{name}-{}", std::process::id())); for (f, s) in files { let f = d.join("site").join(f); fs::create_dir_all(f.parent().unwrap()).unwrap(); fs::write(f, s).unwrap(); } fs::write(d.join("outside.html"), "<title>Outside the project</title>").unwrap(); Dir(d) }
struct Talk { kid: Child, to: Option<ChildStdin>, from: BufReader<ChildStdout>, id: u64 }
impl Talk {
    fn new(d: &Dir) -> Self { let t = d.0.join("temp"); fs::create_dir_all(&t).unwrap(); let mut kid = Command::new(env!("CARGO_BIN_EXE_runner")).arg("--browser").arg(d.0.join("site")).envs([("TEMP", &t), ("TMP", &t), ("TMPDIR", &t)]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); Talk { to: kid.stdin.take(), from: BufReader::new(kid.stdout.take().unwrap()), kid, id: 0 } }
    fn ask(&mut self, how: &str, p: Value) -> Value { self.id += 1; writeln!(self.to.as_mut().unwrap(), "{}", json!({ "jsonrpc": "2.0", "id": self.id, "method": how, "params": p })).unwrap(); let mut l = String::new(); self.from.read_line(&mut l).unwrap(); let v: Value = serde_json::from_str(&l).unwrap(); assert_eq!(v["id"], self.id); v["result"].clone() }
    /// Ok with the words of a page that came with a picture, or Err with what went wrong.
    fn tool(&mut self, name: &str, a: Value) -> Result<String, String> { let r = self.ask("tools/call", json!({ "name": name, "arguments": a })); let t = r["content"][0]["text"].as_str().unwrap().to_string(); if r["isError"] == true { return Err(t); } assert!(r["content"][1]["data"].as_str().unwrap().len() > 2000, "no picture"); Ok(t) }
    fn click(&mut self, page: &str, name: &str) -> String { let n = number(page, name); self.tool("click", json!({ "n": n })).unwrap() }
}
fn number(page: &str, name: &str) -> u64 { page.lines().find(|l| l.contains(&format!("\"{name}\""))).unwrap_or_else(|| panic!("no {name} in\n{page}")).split('.').next().unwrap().parse().unwrap() }
fn profiles(d: &Dir) -> Vec<PathBuf> { fs::read_dir(d.0.join("temp")).unwrap().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().contains("tokenling-look-")).collect() }
/// The port the hidden browser of this test listens on: closed means the browser is gone.
fn port(d: &Dir) -> u16 { fs::read_to_string(profiles(d)[0].join("DevToolsActivePort")).unwrap().lines().next().unwrap().parse().unwrap() }
fn open(p: u16) -> bool { TcpStream::connect_timeout(&([127, 0, 0, 1], p).into(), Duration::from_millis(300)).is_ok() }
fn until(what: &str, f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed() < Duration::from_secs(15), "{what}"); sleep(Duration::from_millis(100)); } }

#[test]
fn a_page_in_the_folder() {
    let d = project("page", &[("index.html", HOME), ("about.html", "<!doctype html><html lang=en><title>About</title><h1>About us</h1></html>"), ("forgot-password.html", "<title>Forgot</title>"), (".env", "A=practice"), ("passwords.txt", "practice")]); let mut t = Talk::new(&d);
    assert_eq!(t.ask("initialize", json!({ "protocolVersion": "2025-06-18" }))["serverInfo"]["name"], "tokenling-browser"); assert_eq!(t.ask("tools/list", json!({}))["tools"].as_array().unwrap().len(), 4); assert!(t.tool("look", json!({})).is_err());
    let from = Instant::now(); let p = t.tool("open", json!({ "size": "phone" })).unwrap(); println!("first page after {} ms\n{p}", from.elapsed().as_millis()); assert!(p.contains("wider than the screen") && p.contains("390 by 844")); assert!(p.contains("Blocked, it is outside this project: POST https://example.com/x"));
    let p = t.tool("type", json!({ "n": number(&p, "Name"), "text": "Sam" })).unwrap(); assert!(p.contains("= \"Sam\"")); assert!(t.tool("type", json!({ "n": number(&p, "Size"), "text": "Huge" })).is_err()); let p = t.tool("type", json!({ "n": number(&p, "Size"), "text": "Large" })).unwrap(); assert!(p.contains("= \"Large\"")); let p = t.click(&p, "Say hello"); assert!(p.contains("Hello Sam"), "{p}");
    let o = t.click(&p, "Outside"); assert!(o.contains("Blocked"), "{o}"); let p = t.tool("open", json!({})).unwrap(); let q = t.click(&p, "New tab"); assert!(q.contains("new tab"), "{q}"); let u = t.click(&q, "Up"); assert!(!u.contains("Outside the project"), "{u}");
    let p = t.tool("open", json!({ "size": "desktop" })).unwrap(); assert!(p.contains("1280 by 900")); assert!(t.click(&p, "About").starts_with("About |")); assert!(t.tool("open", json!({ "path": "/forgot-password.html" })).is_ok());
    for p in ["/.env", "/passwords.txt", "/../outside.html", "/%2e%2e/outside.html", "//example.com", "https://example.com", "/\\example.com"] { assert!(t.tool("open", json!({ "path": p })).is_err(), "opened {p}"); } assert!(t.tool("click", json!({ "n": 99 })).is_err());
    let at = port(&d); assert!(open(at)); drop(t.to.take()); until("it stays after the agent", || !open(at)); assert!(t.kid.wait().unwrap().success()); assert!(profiles(&d).is_empty(), "it left its profile behind");
}

const SERVER: &str = r#"const http=require('http');http.createServer((q,s)=>{s.setHeader('content-type',q.url.endsWith('.js')?'text/javascript':'text/html');if(q.url==='/w.js')return s.end("fetch('http://127.0.0.1:OUT/worker',{method:'POST',body:'a',mode:'no-cors'}).catch(()=>{})");s.end('<!doctype html><html lang=en><title>Served '+(process.env.PRACTICE_KEY||'without keys')+'</title><script src="/PasswordField.js"></script><script>new Worker("/w.js");fetch("http://127.0.0.1:OUT/page",{method:"POST",mode:"no-cors"}).catch(()=>{});try{new WebSocket("ws://127.0.0.1:OUT/")}catch(e){console.error("ws held")}</script><h1>Hi</h1></html>')}).listen(process.env.PORT,()=>console.log('Ready on http://localhost:'+process.env.PORT))"#;
fn served(name: &str, out: u16) -> Dir { project(name, &[("package.json", r#"{"scripts":{"dev":"node server.js"}}"#), ("server.js", &SERVER.replace("OUT", &out.to_string()))]) }

#[test]
fn a_project_with_its_own_server() {
    let other = TcpListener::bind("127.0.0.1:0").unwrap(); other.set_nonblocking(true).unwrap(); let d = served("server", other.local_addr().unwrap().port()); let mut t = Talk::new(&d); let p = t.tool("open", json!({})).unwrap(); println!("{p}"); assert!(p.starts_with("Served without keys")); assert!(p.contains("ws held")); assert!(!p.contains("PasswordField"), "a login page has to work");
    sleep(Duration::from_millis(1500)); while let Ok((mut c, _)) = other.accept() { use std::io::Read; let mut b = [0; 200]; c.set_nonblocking(false).unwrap(); let _ = c.set_read_timeout(Some(Duration::from_millis(500))); let n = c.read(&mut b).unwrap_or(0); assert_eq!(n, 0, "something got out: {}", String::from_utf8_lossy(&b[..n])); }
    assert!(!Path::new(&d.0.join("site/.env")).exists()); fs::write(d.0.join("site/.env"), "A=practice").unwrap(); let mut u = Talk::new(&d); assert!(u.tool("open", json!({})).unwrap_err().contains(".env")); 
}

#[test]
fn stopped_from_outside() { let d = served("killed", 9); let mut t = Talk::new(&d); t.tool("open", json!({})).unwrap(); let at = port(&d); assert!(open(at)); let _ = t.kid.kill(); let _ = t.kid.wait(); if cfg!(windows) { until("the browser stayed open", || !open(at)); } }
