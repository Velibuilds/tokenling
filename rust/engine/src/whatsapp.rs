//! WhatsApp messages, without touching WhatsApp: Windows keeps the notifications it shows, and only the chats you picked are read from there.
//! Your own replies and chats that are open in front of you make no notification, so what comes in is a hint, never an agreement.
use crate::{store::{load, text}, sys::{es, millis, Res}};
use chrono::{Local, TimeZone};
use regex::{Captures, Regex};
use rusqlite::{Connection, OpenFlags};
use serde_json::{json, Value};
use std::{collections::{BTreeSet, HashSet}, fs, path::{Path, PathBuf}, sync::{LazyLock, Mutex}};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
/// Opens another program's list to look at it, never to change it.
pub fn look_in(f: &Path) -> Res<Connection> { Connection::open_with_flags(f, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(es) }
pub fn store_file() -> PathBuf { std::env::var_os("TOKENLING_NOTIFICATIONS").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Microsoft").join("Windows").join("Notifications").join("wpndatabase.db")) }
fn plain(s: &str) -> String {
    re!(TAG, r"<[^>]*>"); re!(HEX, r"(?i)&#x([0-9a-f]+);"); re!(DEC, r"&#([0-9]+);"); let ch = |n: Option<u32>| n.and_then(char::from_u32).map(String::from).unwrap_or_default();
    let s = TAG.replace_all(s, ""); let s = HEX.replace_all(&s, |m: &Captures| ch(u32::from_str_radix(&m[1], 16).ok())); let s = DEC.replace_all(&s, |m: &Captures| ch(m[1].parse().ok()));
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn number_of(o: &Value, k: &str) -> i64 { o[k].as_f64().unwrap_or(0.0) as i64 }

#[derive(Default)]
struct Seen { names: BTreeSet<String>, had: HashSet<String>, error: String }
/// chats: the names you picked. root: where picked messages wait until they are read.
pub struct WhatsApp { root: PathBuf, chats: Box<dyn Fn() -> Vec<String> + Send + Sync>, store: PathBuf, from: i64, seen: Mutex<Seen> }
impl WhatsApp {
    pub fn new(root: &Path, store: PathBuf, from: i64, chats: impl Fn() -> Vec<String> + Send + Sync + 'static) -> Self { WhatsApp { root: root.into(), chats: Box::new(chats), store, from, seen: Default::default() } }
    fn dir(&self) -> PathBuf { self.root.join("meetings").join("whatsapp") }
    pub fn found(&self) -> bool { self.store.exists() }
    pub fn names(&self) -> Vec<String> { self.seen.lock().unwrap().names.iter().cloned().collect() }
    pub fn error(&self) -> String { self.seen.lock().unwrap().error.clone() }
    pub fn notes(&self) -> Res<Vec<Value>> {
        re!(TEXT, r"(?s)<text\b[^>]*>(.*?)</text>"); re!(MORE, r"(?i)\s*\(\d+ (new )?messages?\)$"); re!(EMPTY, r"(?i)^(\d+ (new )?messages?|checking for new messages|.{0,3}(incoming|missed|ongoing) (voice|video|group)? ?call.*)$");
        let db = look_in(&self.store)?; let mut q = db.prepare("select n.Id, n.Payload, n.ArrivalTime from Notification n join NotificationHandler h on h.RecordId = n.HandlerId where h.PrimaryId like '%.WhatsAppDesktop%' and n.Type = 'toast' order by n.ArrivalTime").map_err(es)?;
        let l = q.query_map([], |r| { let p = match r.get_ref(1)? { rusqlite::types::ValueRef::Blob(b) | rusqlite::types::ValueRef::Text(b) => String::from_utf8_lossy(b).into_owned(), _ => String::new() }; Ok((r.get::<_, i64>(0)?, p, r.get::<_, i64>(2)?)) }).map_err(es)?;
        let mut out = vec![]; for x in l { let (id, p, at) = x.map_err(es)?; let l: Vec<String> = TEXT.captures_iter(&p).map(|m| plain(&m[1])).filter(|s| !s.is_empty()).collect(); let chat = MORE.replace(l.first().map_or("", |s| s), "").trim().to_string(); let words = l.iter().skip(1).cloned().collect::<Vec<_>>().join(" "); if !chat.is_empty() && !words.is_empty() && !EMPTY.is_match(&words) { out.push(json!({ "key": format!("{id}-{at}"), "at": at / 10_000 - 11_644_473_600_000, "chat": chat, "text": words })); } } Ok(out)
    }
    /// Called every few seconds. From chats you didn't pick only the name is remembered, until Tokenling closes, so you can pick it.
    pub fn look(&self, names: bool) {
        let want = (self.chats)(); if (want.is_empty() && !names) || !self.found() { return; } let l = self.notes(); let mut s = self.seen.lock().unwrap(); let l = match l { Ok(l) => { s.error.clear(); l } Err(e) => { s.error = e; return; } };
        for n in l { let (chat, key) = (text(&n, "chat").to_string(), text(&n, "key").to_string()); s.names.insert(chat.clone()); if !s.had.insert(key.clone()) || number_of(&n, "at") < self.from || !want.contains(&chat) { continue; } let mut o = self.open(&chat); let Some(l) = o["lines"].as_array_mut() else { continue }; if l.iter().any(|x| text(x, "key") == key) { continue; } l.push(n); o["last"] = json!(millis()); if let Err(e) = self.keep(&o) { s.error = e; } }
    }
    fn file(&self, chat: &str) -> PathBuf { use sha1::{Digest, Sha1}; let h = Sha1::digest(chat.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>(); self.dir().join(format!("now-{}.json", &h[..12])) }
    fn open(&self, chat: &str) -> Value { load(&self.file(chat)).unwrap_or_else(|| json!({ "chat": chat, "first": millis(), "last": millis(), "lines": [] })) }
    fn keep(&self, o: &Value) -> Res<()> { crate::sys::write_json(&self.file(text(o, "chat")), o) }
    /// A chat that has been quiet for five minutes, or going for an hour, is read in one go.
    pub fn finished(&self, now: i64) -> Vec<Value> {
        let names = || { let mut l: Vec<String> = fs::read_dir(self.dir()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".json")).collect(); l.sort(); l }; let _one = self.seen.lock().unwrap();
        for n in names().iter().filter(|n| n.starts_with("now-")) { let f = self.dir().join(n); let Some(o) = load(&f) else { continue }; if now - number_of(&o, "last") > 5 * 60_000 || now - number_of(&o, "first") > 3_600_000 { let k: String = text(&o["lines"][0], "key").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').collect(); if !k.is_empty() { let _ = fs::rename(&f, self.dir().join(format!("read-{k}.json"))); } } }
        names().iter().filter(|n| n.starts_with("read-")).filter_map(|n| { let o = load(&self.dir().join(n))?; let (chat, l) = (text(&o, "chat"), o["lines"].as_array()?); let t = l.iter().map(|x| format!("[{}] {chat}: {}", Local.timestamp_millis_opt(number_of(x, "at")).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default(), text(x, "text"))).collect::<Vec<_>>().join("\n"); Some(json!({ "id": format!("whatsapp-{}", &n[5..n.len() - 5]), "title": format!("WhatsApp {chat}"), "at": l.first()?["at"], "exact": true, "chat": true, "text": t })) }).collect()
    }
    pub fn drop(&self, id: &str) { if let Some(k) = id.strip_prefix("whatsapp-").filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')) { let _ = fs::remove_file(self.dir().join(format!("read-{k}.json"))); } }
}
pub fn digits(s: &str) -> String { s.chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - 0x660) as u8), '۰'..='۹' => char::from(b'0' + (c as u32 - 0x6f0) as u8), c => c }).collect() }
/// A phone number with its country, only digits. Empty when it isn't one.
pub fn phone(s: &str) -> String { let d = digits(s); let d = d.trim(); let d = d.strip_prefix("00").map(|r| format!("+{r}")).unwrap_or_else(|| d.into()); let n: String = d.chars().filter(|c| c.is_ascii_digit()).collect(); if d.starts_with('+') && (8..=15).contains(&n.len()) { n } else { String::new() } }
/// For a web address, the way browsers do it.
pub fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect() }
/// Opens the chat with the words typed in. Sending is your press, in WhatsApp.
pub fn link(to: &str, words: &str) -> String { format!("whatsapp://send?phone={to}&text={}", encode(&words.chars().take(3000).collect::<String>())) }
