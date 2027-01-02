//! Small things every part needs: running a program without a window, writing a file in one go, paths.
use serde_json::Value;
use std::{fs, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

pub type Res<T> = Result<T, String>;
/// Something went wrong. `full` is there when git itself said so, with all of its words.
#[derive(Debug, Clone)]
pub struct Bad { pub msg: String, pub full: Option<String> }
impl From<String> for Bad { fn from(msg: String) -> Self { Bad { msg, full: None } } }
impl From<&str> for Bad { fn from(m: &str) -> Self { m.to_string().into() } }
impl From<Bad> for String { fn from(b: Bad) -> Self { b.msg } }
impl Bad { pub fn all(&self) -> &str { self.full.as_deref().unwrap_or(&self.msg) } }
pub fn b36(mut n: u64) -> String { let mut s = vec![]; loop { s.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]); n /= 36; if n == 0 { break; } } s.reverse(); String::from_utf8(s).unwrap() }
/// Letters and numbers from a name, for a file or a branch.
pub fn slug(s: &str, n: usize, none: &str) -> String {
    use unicode_normalization::UnicodeNormalization; let mut o = String::new();
    for c in s.to_lowercase().nfkd() { if c.is_ascii_lowercase() || c.is_ascii_digit() { o.push(c); } else if !o.ends_with('-') { o.push('-'); } }
    let o: String = o.trim_matches('-').chars().take(n).collect(); let o = o.trim_end_matches('-'); if o.is_empty() { none.into() } else { o.into() }
}
pub fn es<E: std::fmt::Display>(e: E) -> String { e.to_string() }
pub fn home() -> PathBuf { std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default() }
pub fn millis() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
pub fn base(p: &str) -> String { p.trim_end_matches(['\\', '/']).rsplit(['\\', '/']).next().unwrap_or("").to_string() }
/// The first lines of a longer text, ending at a sentence or a word.
pub fn brief(s: &str, n: usize) -> String { let t = s.replace('`', "").replace("**", "").trim().to_string(); if t.chars().count() <= n { return t; } let c = cut(&t, n); match c.rfind(". ") { Some(d) if c[..d].chars().count() > n / 2 => c[..=d].into(), _ => format!("{}…", c.rfind(' ').filter(|w| *w > 0).map_or(&c[..], |w| &c[..w])) } }
/// The most you can write in one go: about forty pages. Longer than this is refused with a word about it, never cut in silence.
pub const WORDS: usize = 100_000;
pub fn cut(s: &str, n: usize) -> String { s.chars().take(n).collect() }
pub fn is_dir(p: impl AsRef<Path>) -> bool { p.as_ref().is_dir() }
pub fn quiet(c: &mut Command) -> &mut Command { #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } c }

/// The new file is complete before it takes the place of the old one.
pub fn write_json(f: &Path, v: &Value) -> Res<()> {
    if let Some(d) = f.parent() { fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let mut n = f.as_os_str().to_owned(); n.push(".new");
    fs::write(&n, serde_json::to_string_pretty(v).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(&n, f).map_err(|e| e.to_string())
}

pub struct Out { pub ok: bool, pub out: String, pub err: String }
/// Runs a program to its end, or stops it when it takes too long.
pub fn run(c: &mut Command, limit: Duration) -> std::io::Result<Out> {
    let mut p = quiet(c).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    fn all(mut r: impl Read + Send + 'static) -> thread::JoinHandle<Vec<u8>> { thread::spawn(move || { let mut b = vec![]; let _ = r.read_to_end(&mut b); b }) }
    let (o, e) = (all(p.stdout.take().unwrap()), all(p.stderr.take().unwrap()));
    let (from, mut late) = (Instant::now(), false);
    let st = loop { if let Some(s) = p.try_wait()? { break s; } if from.elapsed() > limit { late = true; let _ = p.kill(); break p.wait()?; } thread::sleep(Duration::from_millis(4)); };
    let s = |h: thread::JoinHandle<Vec<u8>>| String::from_utf8_lossy(&h.join().unwrap_or_default()).into_owned();
    let (out, err) = (s(o), s(e)); Ok(Out { ok: st.success() && !late, out, err: if late { "It took too long".into() } else { err } })
}
/// Puts a file in the place of another one.
pub fn rename_over(from: &Path, to: &Path) -> Res<()> { if let Some(d) = to.parent() { fs::create_dir_all(d).map_err(es)?; } fs::rename(from, to).map_err(es) }
/// A few letters that make a name unlike any other. TOKENLING_DICE fixes them for a test.
pub fn dice(n: usize) -> String { use std::hash::{BuildHasher, Hasher}; if let Ok(s) = std::env::var("TOKENLING_DICE") { return s; } let x = std::collections::hash_map::RandomState::new().build_hasher().finish(); let s = b36(x); s[s.len().saturating_sub(n)..].to_string() }
/// Stops a program and everything it started. On a Mac or Linux it has to be the head of its own group.
/// Sends a signal to a program; 0 only asks whether it is there. Windows has no signals, so there it can only ask.
pub fn signal(pid: u32, n: i32) -> bool {
    #[cfg(unix)] { extern "C" { fn kill(pid: i32, n: i32) -> i32; } i32::try_from(pid).is_ok_and(|p| p > 0 && unsafe { kill(p, n) } == 0) }
    #[cfg(windows)] { #[link(name = "kernel32")] extern "system" { fn OpenProcess(a: u32, b: i32, pid: u32) -> isize; fn GetExitCodeProcess(h: isize, c: *mut u32) -> i32; fn CloseHandle(h: isize) -> i32; } unsafe { let h = OpenProcess(0x1000, 0, pid); if h == 0 { return false; } let mut c = 0; let ok = GetExitCodeProcess(h, &mut c) != 0 && c == 259; CloseHandle(h); ok && n == 0 } }
}
pub fn kill_tree(pid: u32) { let p = pid.to_string(); let mut c = if cfg!(windows) { let mut c = Command::new("taskkill"); c.args(["/pid", &p, "/T", "/F"]); c } else { let mut c = Command::new("kill"); c.args(["-KILL", "--", &format!("-{p}")]); c }; let _ = run(&mut c, Duration::from_secs(20)); }
/// A file as an address a browser or git understands.
pub fn file_url(p: &Path) -> String { let s = p.to_string_lossy().replace('\\', "/"); let s = s.strip_prefix("//?/").unwrap_or(&s); let e: String = s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()/:@&=+$,;".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect(); format!("file://{}{e}", if e.starts_with('/') { "" } else { "/" }) }
/// Is Tokening already open there? Another program that answers and is clearly something else doesn't count. In doubt it is Tokening, so two never write in the same folder.
pub fn ours_at(port: u16) -> bool {
    use std::io::{Read, Write}; let Ok(mut s) = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(400)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2))); let _ = s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n").as_bytes()); let mut b = vec![]; let _ = s.take(20_000).read_to_end(&mut b); let t = String::from_utf8_lossy(&b); !t.starts_with("HTTP/") || t.contains("Token")
}
#[cfg(test)]
mod tests {
    use std::{io::{Read, Write}, net::TcpListener, thread};
    fn says(answer: &'static str) -> bool { let l = TcpListener::bind("127.0.0.1:0").unwrap(); let p = l.local_addr().unwrap().port(); thread::spawn(move || { let (mut s, _) = l.accept().unwrap(); let _ = s.read(&mut [0; 500]); let _ = s.write_all(answer.as_bytes()); }); super::ours_at(p) }
    #[test]
    fn knows_itself_from_another_program() {
        assert!(says("HTTP/1.1 200 OK\r\n\r\n<title>Tokening</title>")); assert!(says("HTTP/1.1 200 OK\r\n\r\n<title>Tokenling</title>")); assert!(says("")); assert!(!says("HTTP/1.1 404 Not Found\r\n\r\nnothing"));
        let free = { let l = TcpListener::bind("127.0.0.1:0").unwrap(); l.local_addr().unwrap().port() }; assert!(!super::ours_at(free));
    }
}
