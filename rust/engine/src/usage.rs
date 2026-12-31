//! How much Claude was used: reads Claude Code's own chat files, and OpenCode's store when there is one, and adds everything up for the usage card.
//! A file that didn't change isn't opened again, and one that grew is read from where it ended last time. What is known is kept in usage.json.
use crate::sys::{base, es, home, millis, Res};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, Timelike};
use indexmap::IndexMap;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, io::{BufRead, BufReader, Seek, SeekFrom}, path::{Path, PathBuf}, sync::LazyLock};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
const VERSION: u32 = 4;
const OVERLAP: i64 = 6 * 60 * 60 * 1000;
/// Dollars for a million tokens in and out, at what the API costs. On a subscription this is only what it would have cost.
fn rate(m: &str) -> (f64, f64, bool) { match m { "claude-fable-5" | "claude-mythos-5" => (10.0, 50.0, true), "claude-opus-5" | "claude-opus-4-8" | "claude-opus-4-7" | "claude-opus-4-6" | "claude-opus-4-5" => (5.0, 25.0, true), "claude-sonnet-5" | "claude-sonnet-4-6" | "claude-sonnet-4-5" => (3.0, 15.0, true), "claude-haiku-4-5" => (1.0, 5.0, true), _ => (5.0, 25.0, false) } }
/// The same model under its plain name.
pub fn model(id: &str) -> String { re!(A, r"\[[^\]]*\]$"); re!(B, r"^anthropic\."); re!(C, r"^(?:us|eu|apac)\."); re!(D, r"@\d{8}$"); re!(E, r"-\d{8}$"); if id.is_empty() { return "unknown".into(); } let mut s = id.to_string(); for r in [&A, &B, &C, &D, &E] { s = r.replace(&s, "").into_owned(); } s }
/// In, out, kept for 5 minutes, kept for an hour, read again, messages, and what was really paid (only OpenCode knows).
type Bucket = [f64; 7];
fn cost(m: &str, b: &Bucket) -> f64 { let (i, o, _) = rate(m); let a = b[0] * i + b[2] * i * 1.25 + b[3] * i * 2.0 + b[4] * i * 0.1; (a + b[1] * o) / 1e6 }
#[derive(Clone, Serialize, Deserialize)]
struct Session { d: String, m: f64, s: f64, e: f64, p: String }
#[derive(Clone, Default, Serialize, Deserialize)]
struct Agg { size: u64, offset: u64, buckets: IndexMap<String, Bucket>, projects: IndexMap<String, [f64; 2]>, hours: [f64; 24], sessions: IndexMap<String, Session> }
#[derive(Default, Serialize, Deserialize)]
struct Open { watermark: i64, recent: IndexMap<String, i64>, agg: Agg, messages: u64 }
#[derive(Default, Serialize, Deserialize)]
struct Cache { version: u32, files: IndexMap<String, Agg>, #[serde(default)] opencode: Open }

#[derive(Deserialize)]
struct Made { ephemeral_1h_input_tokens: Option<f64>, ephemeral_5m_input_tokens: Option<f64> }
#[derive(Deserialize)]
struct Used { cache_creation: Option<Made>, cache_creation_input_tokens: Option<f64>, input_tokens: Option<f64>, output_tokens: Option<f64>, cache_read_input_tokens: Option<f64> }
#[derive(Deserialize)]
struct Message { usage: Option<Used>, model: Option<String> }
#[derive(Deserialize)]
struct Entry { message: Option<Message>, timestamp: Option<String>, cwd: Option<String>, #[serde(rename = "sessionId")] a: Option<String>, session_id: Option<String> }

fn day(t: &DateTime<Local>) -> String { t.format("%Y-%m-%d").to_string() }
fn step(d: &str, n: i64) -> String { let Ok(x) = NaiveDate::parse_from_str(d, "%Y-%m-%d") else { return String::new() }; let y = if n < 0 { x.checked_sub_days(Days::new(-n as u64)) } else { x.checked_add_days(Days::new(n as u64)) }; y.map(|y| format!("{:04}-{:02}-{:02}", y.year(), y.month(), y.day())).unwrap_or_default() }
fn short(p: &str) -> String { let b = base(p.trim_end_matches(['/', '\\'])); if !b.is_empty() { b } else if p.is_empty() { "unknown".into() } else { p.into() } }
impl Agg {
    fn add(&mut self, at: DateTime<Local>, model: &str, src: &str, b: Bucket, cwd: &str, sid: Option<String>) {
        let d = day(&at); let t = self.buckets.entry(format!("{d}|{model}|{src}")).or_default(); for i in 0..7 { t[i] += b[i]; } self.hours[at.hour() as usize] += 1.0;
        if !cwd.is_empty() { let p = self.projects.entry(format!("{d}|{cwd}|{src}")).or_default(); p[0] += 1.0; p[1] += b[0] + b[1] + b[2] + b[3] + b[4]; }
        if let Some(k) = sid { let t = at.timestamp_millis() as f64; match self.sessions.get_mut(&k) { Some(s) => { s.m += 1.0; s.s = s.s.min(t); s.e = s.e.max(t); } None => { self.sessions.insert(k, Session { d, m: 1.0, s: t, e: t, p: cwd.into() }); } } }
    }
    fn line(&mut self, l: &[u8], none: &str) {
        static USAGE: LazyLock<regex::bytes::Regex> = LazyLock::new(|| regex::bytes::Regex::new("\"usage\"").unwrap()); if !USAGE.is_match(l) { return; } let Ok(e) = serde_json::from_slice::<Entry>(l) else { return }; let Some(m) = e.message else { return }; let Some(u) = m.usage else { return }; let Some(at) = e.timestamp.and_then(|t| DateTime::parse_from_rfc3339(&t).ok()) else { return };
        let (mut w5, w1) = u.cache_creation.map_or((0.0, 0.0), |c| (c.ephemeral_5m_input_tokens.unwrap_or(0.0), c.ephemeral_1h_input_tokens.unwrap_or(0.0))); if w5 == 0.0 && w1 == 0.0 { w5 = u.cache_creation_input_tokens.unwrap_or(0.0); }
        self.add(at.with_timezone(&Local), &model(&m.model.unwrap_or_default()), "claude", [u.input_tokens.unwrap_or(0.0), u.output_tokens.unwrap_or(0.0), w5, w1, u.cache_read_input_tokens.unwrap_or(0.0), 1.0, 0.0], &e.cwd.filter(|c| !c.is_empty()).unwrap_or_else(|| none.into()), e.a.or(e.session_id).filter(|s| !s.is_empty()).map(|s| format!("cc:{s}")));
    }
}
fn files(d: &Path, out: &mut Vec<PathBuf>) { for e in fs::read_dir(d).into_iter().flatten().flatten() { let Ok(t) = e.file_type() else { continue }; if t.is_dir() { files(&e.path(), out); } else if t.is_file() && e.file_name().to_string_lossy().ends_with(".jsonl") { out.push(e.path()); } } }
/// The folder a chat ran in, from the name Claude Code gives its folder. Only used for lines that don't say it themselves.
fn decoded(n: &str) -> String { re!(DRIVE, r"^([A-Za-z])--"); DRIVE.replace(n, "$1:\\").replace('-', "\\") }

pub struct Collector { file: PathBuf, chats: PathBuf, open: PathBuf, cache: Cache }
impl Collector {
    pub fn new(file: &Path) -> Self { let cache = fs::read(file).ok().and_then(|b| serde_json::from_slice::<Cache>(&b).ok()).filter(|c| c.version == VERSION).unwrap_or_else(|| Cache { version: VERSION, ..Default::default() }); Collector { file: file.into(), chats: home().join(".claude").join("projects"), open: home().join(".local/share/opencode/opencode.db"), cache } }
    /// progress(done, all): how far the reading is.
    pub fn refresh(&mut self, progress: &dyn Fn(usize, usize)) -> Res<Value> {
        let mut l = vec![]; files(&self.chats, &mut l); let (all, mut bytes, mut seen) = (l.len(), 0, HashSet::new()); progress(0, all); let mut news = false;
        for (i, f) in l.iter().enumerate() {
            let k = f.to_string_lossy().into_owned(); seen.insert(k.clone()); let Ok(m) = fs::metadata(f) else { continue }; bytes += m.len(); let old = self.cache.files.get(&k); if old.is_some_and(|a| a.size == m.len()) { continue; } news = true;
            let a = match self.cache.files.get_mut(&k) { Some(a) if m.len() > a.size && a.offset <= m.len() => { a.size = m.len(); a } _ => { self.cache.files.insert(k.clone(), Agg { size: m.len(), ..Default::default() }); &mut self.cache.files[&k] } };
            let none = decoded(&base(&f.parent().unwrap().to_string_lossy())); let mut h = fs::File::open(f).map_err(es)?; h.seek(SeekFrom::Start(a.offset)).map_err(es)?; let mut r = BufReader::with_capacity(1 << 18, h); let mut b = vec![]; loop { b.clear(); let n = r.read_until(b'\n', &mut b).map_err(es)?; if n == 0 || b.last() != Some(&b'\n') { break; } a.offset += n as u64; a.line(&b[..n - 1], &none); } if (i + 1) % 5 == 0 { progress(i + 1, all); }
        }
        let was = self.cache.files.len(); self.cache.files.retain(|k, _| seen.contains(k)); news |= was != self.cache.files.len(); match self.opencode() { Ok(n) => news |= n > 0, Err(e) => eprintln!("usage: {e}") }
        if news || !self.file.exists() { if let Some(d) = self.file.parent() { fs::create_dir_all(d).map_err(es)?; } fs::write(&self.file, serde_json::to_vec(&self.cache).map_err(es)?).map_err(es)?; } Ok(self.merge(all, bytes))
    }
    /// OpenCode's store is opened for reading only. A message counts once, when it is complete.
    fn opencode(&mut self) -> Res<usize> {
        if !self.open.exists() { return Ok(0); } let db = rusqlite::Connection::open_with_flags(&self.open, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(es)?; let o = &mut self.cache.opencode; let mut q = db.prepare("SELECT id, session_id, time_created, data FROM message WHERE time_created >= ?").map_err(es)?; let mut rows = q.query([(o.watermark - OVERLAP).max(0)]).map_err(es)?; let (mut n, mut top) = (0, o.watermark);
        while let Some(r) = rows.next().map_err(es)? {
            let (id, sid, at): (String, Option<String>, i64) = (r.get(0).map_err(es)?, r.get(1).unwrap_or(None), r.get(2).unwrap_or(0)); top = top.max(at); if o.recent.contains_key(&id) { continue; } let Ok(raw) = r.get::<_, String>(3) else { continue }; if !raw.contains("\"tokens\"") || !raw.contains("\"completed\"") { continue; } let Ok(e) = serde_json::from_str::<Value>(&raw) else { continue }; let yes = crate::clients::yes; if e["role"] != "assistant" || !yes(&e["tokens"]) || !yes(&e["time"]["completed"]) { continue; }
            let (t, f) = (&e["tokens"], |v: &Value| v.as_f64().unwrap_or(0.0)); let name = |k: &str| e[k].as_str().filter(|x| !x.is_empty()).unwrap_or("unknown").to_string(); let Some(when) = DateTime::from_timestamp_millis(at) else { continue };
            o.agg.add(when.with_timezone(&Local), &format!("{}/{}", name("providerID"), name("modelID")), "opencode", [f(&t["input"]), f(&t["output"]) + f(&t["reasoning"]), f(&t["cache"]["write"]), 0.0, f(&t["cache"]["read"]), 1.0, f(&e["cost"])], e["path"]["cwd"].as_str().unwrap_or(""), sid.filter(|s| !s.is_empty()).map(|s| format!("oc:{s}"))); o.recent.insert(id, at); o.messages += 1; n += 1;
        }
        o.watermark = top; o.recent.retain(|_, t| *t >= top - OVERLAP); Ok(n)
    }
    fn merge(&self, count: usize, bytes: u64) -> Value {
        let (mut by, mut proj, mut hours, mut sess) = (IndexMap::<&str, Bucket>::new(), IndexMap::<&str, [f64; 2]>::new(), [0.0; 24], IndexMap::<&str, Session>::new());
        for a in self.cache.files.values().chain([&self.cache.opencode.agg]) { for (k, b) in &a.buckets { let t = by.entry(k).or_default(); for i in 0..7 { t[i] += b[i]; } } for (k, p) in &a.projects { let t = proj.entry(k).or_default(); t[0] += p[0]; t[1] += p[1]; } for i in 0..24 { hours[i] += a.hours[i]; } for (k, s) in &a.sessions { match sess.get_mut(k.as_str()) { Some(c) => { c.m += s.m; c.s = c.s.min(s.s); c.e = c.e.max(s.e); } None => { sess.insert(k, s.clone()); } } } }
        fn parts(k: &str) -> (&str, &str, &str) { let (d, r) = k.split_once('|').unwrap_or((k, "")); let (m, s) = r.rsplit_once('|').unwrap_or((r, "claude")); (d, m, s) }
        /// Tokens and cost, for each of the two sources.
        #[derive(Default, Clone)] struct Day { t: [f64; 2], c: [f64; 2], tokens: f64, cost: f64, msgs: f64, i: f64, o: f64, read: f64, write: f64 }
        #[derive(Default)] struct Model { tokens: f64, cost: f64, msgs: f64, out: f64 }
        let (mut days, mut models) = (IndexMap::<&str, Day>::new(), IndexMap::<(&str, &str), Model>::new());
        for (k, b) in &by { let (d, m, s) = parts(k); let oc = s == "opencode"; let c = if oc { b[6] } else { cost(m, b) }; let t = b[0] + b[1] + b[2] + b[3] + b[4]; let x = days.entry(d).or_default(); x.tokens += t; x.cost += c; x.msgs += b[5]; x.i += b[0]; x.o += b[1]; x.read += b[4]; x.write += b[2] + b[3]; x.t[oc as usize] += t; x.c[oc as usize] += c; let y = models.entry((m, s)).or_default(); y.tokens += t; y.cost += c; y.msgs += b[5]; y.out += b[1]; }
        days.sort_keys(); let mut models: Vec<_> = models.into_iter().filter(|m| m.1.tokens > 0.0).collect(); models.sort_by(|a, b| b.1.tokens.total_cmp(&a.1.tokens)); let all = match models.iter().map(|m| m.1.tokens).sum::<f64>() { 0.0 => 1.0, x => x }; let priced = |m: &(&str, &str)| m.1 == "opencode" || rate(m.0).2; let loose = models.iter().any(|m| !priced(&m.0));
        let models: Vec<Value> = models.iter().map(|(k, m)| { let (p, n) = if k.1 == "opencode" { let (p, n) = k.0.split_once('/').unwrap_or(("", k.0)); (if p.is_empty() { "unknown" } else { p }, if n.is_empty() { k.0 } else { n }) } else { ("anthropic", k.0) }; json!({ "model": k.0, "source": k.1, "display": n, "provider": p, "tokens": m.tokens, "cost": m.cost, "msgs": m.msgs, "out": m.out, "priced": priced(k), "share": m.tokens / all }) }).collect();
        let today = day(&Local::now()); let week = step(&today, -6); let top = |from: &str| { let mut o = IndexMap::<&str, ([f64; 2], [f64; 2], &str)>::new(); for (k, v) in &proj { let (d, p, s) = parts(k); if d < from { continue; } let x = o.entry(p).or_insert(([0.0; 2], [0.0; 2], d)); x.0[0] += v[0]; x.0[1] += v[1]; x.1[(s == "opencode") as usize] += v[1]; if d > x.2 { x.2 = d; } } let mut l: Vec<_> = o.into_iter().collect(); l.sort_by(|a, b| b.1.0[1].total_cmp(&a.1.0[1])); l.into_iter().map(|(p, x)| json!({ "path": p, "name": short(p), "msgs": x.0[0], "tokens": x.0[1], "lastDate": x.2, "src": { "claude": x.1[0], "opencode": x.1[1] } })).collect::<Vec<_>>() };
        let mut long: Option<&Session> = None; for s in sess.values() { if s.e - s.s > long.map_or(0.0, |l| l.e - l.s) { long = Some(s); } } let on: HashSet<&str> = days.iter().filter(|d| d.1.msgs > 0.0).map(|d| *d.0).collect();
        let mut at = if on.contains(today.as_str()) { today.clone() } else { step(&today, -1) }; let mut streak = 0; while on.contains(at.as_str()) { streak += 1; at = step(&at, -1); } let (mut best, mut run, mut before) = (0, 0, ""); for (d, x) in &days { if x.msgs == 0.0 { continue; } run = if !before.is_empty() && step(before, 1) == **d { run + 1 } else { 1 }; best = best.max(run); before = d; }
        let mut sum = Day::default(); for d in days.values() { sum.tokens += d.tokens; sum.cost += d.cost; sum.msgs += d.msgs; sum.o += d.o; sum.read += d.read; }
        json!({ "generatedAt": millis(), "today": today, "days": days.iter().map(|(d, x)| json!({ "date": d, "tokens": x.tokens, "cost": x.cost, "msgs": x.msgs, "in": x.i, "out": x.o, "cacheRead": x.read, "cacheWrite": x.write, "src": { "claude": { "tokens": x.t[0], "cost": x.c[0] }, "opencode": { "tokens": x.t[1], "cost": x.c[1] } } })).collect::<Vec<_>>(), "models": models, "projects": top(""), "projects7": top(&week), "hours": hours, "totals": { "tokens": sum.tokens, "cost": sum.cost, "msgs": sum.msgs, "out": sum.o, "cacheRead": sum.read }, "anyUnpriced": loose,
            "sessions": { "count": sess.len(), "longestMs": long.map_or(0.0, |l| l.e - l.s), "longestProject": long.map(|l| short(&l.p)), "todayCount": sess.values().filter(|s| s.d == today).count() }, "streak": { "current": streak, "best": best }, "firstDate": days.first().map(|d| d.0), "lastDate": days.last().map(|d| d.0), "fileCount": count, "bytes": bytes, "opencodeMessages": self.cache.opencode.messages })
    }
}
