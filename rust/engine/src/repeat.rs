//! Jobs you set to repeat: every few hours, every day, or on days of the week. Each round is a normal job with its own plan, QA and your Approve.
//! They are kept in repeats.json in your own Tokening folder. Only you make one, on the channel's page or by asking for it in the chat.
//! One round at a time. What was missed while Tokening was closed isn't caught up on in a burst, and three rounds in a row that came to nothing pause it.
use crate::{board::parsed, channels::MAINID, clients::{bare, flat, list, yes}, papers::word, projects::{folders, has_first, norm}, store::{load, ok_id, text}, sys::{b36, cut, millis, write_json, Res}};
use chrono::{DateTime, Datelike, Days, Local, LocalResult, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use regex::Regex;
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex}};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
const HOUR: i64 = 3_600_000;
/// A missed round still runs when it is younger than this.
const LATE: i64 = 12 * HOUR;
const MOST: usize = 20;
const BAD: usize = 3;
/// The folder agents work in.
fn code(p: &Value) -> Option<String> { folders(p).into_iter().find(|d| has_first(d)) }
const NAMES: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

// ---- when. A repeat has "every": {"hours": 3}, or {"days": [1, 4], "at": "09:00"} with 1 for Monday. Days and times are those of this computer's clock.
/// The moment a clock here shows that time. When the clock jumps over it in spring it is the first moment after, and when it comes twice in autumn the first of the two.
fn moment<Z: TimeZone>(z: &Z, t: NaiveDateTime) -> i64 { (0..1500).find_map(|m| match z.from_local_datetime(&(t + TimeDelta::minutes(m))) { LocalResult::Single(x) | LocalResult::Ambiguous(x, _) => Some(x.timestamp_millis()), LocalResult::None => None }).unwrap_or_else(|| t.and_utc().timestamp_millis()) }
fn date<Z: TimeZone>(z: &Z, t: i64) -> NaiveDate { z.from_utc_datetime(&DateTime::from_timestamp_millis(t).unwrap_or_default().naive_utc()).date_naive() }
fn clock(s: &str) -> Option<NaiveTime> { NaiveTime::parse_from_str(s, "%H:%M").ok() }
fn days(r: &Value) -> Vec<u64> { list(&r["every"], "days").iter().filter_map(|d| d.as_u64()).collect() }
fn num(v: &Value) -> i64 { v.as_f64().unwrap_or(0.0) as i64 }
fn on_day<Z: TimeZone>(z: &Z, r: &Value, d: NaiveDate) -> Option<i64> { if !days(r).contains(&(d.weekday().number_from_monday() as u64)) { return None; } Some(moment(z, d.and_time(clock(text(&r["every"], "at"))?))) }
/// The first time after that moment.
fn after<Z: TimeZone>(z: &Z, r: &Value, t: i64) -> Option<i64> {
    let h = num(&r["every"]["hours"]) * HOUR; if h > 0 { let a = num(&r["from"]); return Some(a + ((t - a).div_euclid(h) + 1).max(1) * h); }
    let d = date(z, t); (0..9).filter_map(|i| on_day(z, r, d.checked_add_days(Days::new(i))?)).find(|x| *x > t)
}
/// The newest time up to that moment.
fn before<Z: TimeZone>(z: &Z, r: &Value, t: i64) -> Option<i64> {
    let h = num(&r["every"]["hours"]) * HOUR; if h > 0 { let a = num(&r["from"]); let k = (t - a).div_euclid(h); return (k > 0).then(|| a + k * h); }
    let d = date(z, t); (0..9).filter_map(|i| on_day(z, r, d.checked_sub_days(Days::new(i))?)).find(|x| *x <= t)
}
/// "end": {"never": true}, {"rounds": 10, "of": rounds there were before}, or {"date": "2027-04-02"}, that day included.
fn last<Z: TimeZone>(z: &Z, r: &Value) -> i64 { NaiveDate::parse_from_str(text(&r["end"], "date"), "%Y-%m-%d").ok().and_then(|d| d.checked_add_days(Days::new(1))).map_or(i64::MAX, |d| moment(z, d.and_time(NaiveTime::MIN)) - 1) }
fn full(r: &Value) -> bool { let n = num(&r["end"]["rounds"]); n > 0 && num(&r["count"]) - num(&r["end"]["of"]) >= n }
/// Three months from now: the same day of that month, or its last one.
fn usual(d: NaiveDate) -> NaiveDate { d.checked_add_months(Months::new(3)).unwrap_or(d) }
#[derive(Debug, PartialEq)]
enum Turn { Wait(i64), Due(i64), Missed(i64), Over }
fn turn<Z: TimeZone>(z: &Z, r: &Value, now: i64) -> Turn {
    if full(r) { return Turn::Over; } let (end, seen) = (last(z, r), num(&r["seen"]));
    if let Some(t) = before(z, r, now.min(end)).filter(|t| *t > seen) { return if now - t < LATE { Turn::Due(t) } else { Turn::Missed(t) }; }
    match after(z, r, now.max(seen)) { Some(t) if t <= end => Turn::Wait(t), _ => Turn::Over }
}

// ---- in words, the same on the page and in the chat
fn when(r: &Value) -> String {
    let h = num(&r["every"]["hours"]); if h > 0 { return if h == 1 { "Every hour".into() } else { format!("Every {h} hours") }; }
    let (d, at) = (days(r), text(&r["every"], "at")); let n = match &d[..] { [1, 2, 3, 4, 5, 6, 7] => "day".into(), [1, 2, 3, 4, 5] => "weekday".into(), l => { let l: Vec<&str> = l.iter().filter_map(|i| NAMES.get((*i as usize).wrapping_sub(1)).copied()).collect(); match l.split_last() { Some((z, a)) if !a.is_empty() => format!("{} and {z}", a.join(", ")), _ => l.join("") } } }; format!("Every {n} at {at}")
}
fn ends(r: &Value) -> String { let n = num(&r["end"]["rounds"]); if n > 0 { return format!("Ends after {n} round{}", if n == 1 { "" } else { "s" }); } NaiveDate::parse_from_str(text(&r["end"], "date"), "%Y-%m-%d").map_or("No end".into(), |d| format!("Ends on {}", d.format("%-d %B %Y"))) }
fn said(t: i64) -> String { Local.timestamp_millis_opt(t).earliest().map(|t| t.format("%a %-d %b, %H:%M").to_string()).unwrap_or_default() }
/// From the page a small object, from the chat a few words.
fn every(v: &Value, at: &str) -> Res<Value> {
    re!(N, r"(\d+)\s*(h|hours?|hrs?|days?|weeks?|months?|minutes?|mins?)\b"); const HOW: &str = "It can repeat every few hours, every day, or on days of the week"; let hours = |h: i64| if (1..=720).contains(&h) { Ok(json!({ "hours": h })) } else { Err("Pick between 1 and 720 hours".to_string()) };
    let mut l: Vec<u64> = if v.is_object() { if yes(&v["hours"]) { return hours(num(&v["hours"])); } days(&json!({ "every": v })) } else {
        let s = word(v).to_lowercase(); if let Some(m) = N.captures(&s) { if !m[2].starts_with('h') { return Err(HOW.into()); } return hours(m[1].parse().unwrap_or(0)); } if s.contains("hour") { return hours(1); } if s.contains("month") || s.contains("year") || s.contains("minute") || s.contains("other") { return Err(HOW.into()); }
        let by: Vec<u64> = (1..8).filter(|i| s.contains(&NAMES[*i as usize - 1].to_lowercase()[..]) || s.split(|c: char| !c.is_alphabetic()).any(|w| w == &NAMES[*i as usize - 1].to_lowercase()[..3])).collect();
        if !by.is_empty() { by } else if s.contains("weekday") || s.contains("workday") || s.contains("working day") { (1..6).collect() } else if s.contains("weekend") { vec![6, 7] } else if s.contains("week") { vec![Local::now().weekday().number_from_monday() as u64] } else if s.contains("day") || s.contains("daily") || s.contains("morning") || s.contains("evening") || s.contains("night") { (1..8).collect() } else { return Err(HOW.into()); } };
    l.retain(|d| (1..8).contains(d)); l.sort(); l.dedup(); if l.is_empty() { return Err("Pick at least one day".into()); } let a = at.trim(); let a = if a.is_empty() { "09:00" } else { a }; let t = clock(a).ok_or("Write the time like 09:00")?; Ok(json!({ "days": l, "at": t.format("%H:%M").to_string() }))
}
fn end(v: &Value, count: i64, today: NaiveDate) -> Res<Value> {
    re!(N, r"^(\d+)\s*(?:rounds?|times?)?$"); let rounds = |n: i64| if (1..=1000).contains(&n) { Ok(json!({ "rounds": n, "of": count })) } else { Err("Pick between 1 and 1000 rounds".to_string()) }; let on = |s: &str| { let d = NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| "Pick the day it ends")?; if d < today { return Err("That day is over already".into()); } Ok(json!({ "date": d.format("%Y-%m-%d").to_string() })) };
    if v.is_object() { return if v["never"] == json!(true) { Ok(json!({ "never": true })) } else if !v["rounds"].is_null() { rounds(num(&v["rounds"])) } else { on(text(v, "date")) }; } let s = word(v).trim().to_lowercase();
    if s.is_empty() { on(&usual(today).format("%Y-%m-%d").to_string()) } else if s == "never" { Ok(json!({ "never": true })) } else if let Some(m) = N.captures(&s) { rounds(m[1].parse().unwrap_or(0)) } else { on(&s) }
}

/// How a round stands. One that an error cut off may still be carried on, so for a day it isn't over.
fn state(x: &Value, jobs: &[Value], now: i64) -> &'static str {
    if yes(&x["error"]) { return "failed"; } let Some(t) = jobs.iter().find(|t| yes(&x["job"]) && t["id"] == x["job"]) else { return "gone" };
    match text(t, "stage") { "done" if t["undone"] == json!(true) => "undone", "done" if text(t, "commit").is_empty() && text(t, "step").starts_with("Nothing needed changing") => "nothing", "done" => "done", "waiting" => "waiting", "stopped" if t["refused"] == json!(true) => "refused", "stopped" if t["cut"] == json!(true) && (t["until"].is_i64() || parsed(text(t, "updated")).is_some_and(|u| now - u < 24 * HOUR)) => "cut", "stopped" => "stopped", _ => "going" }
}
const OPEN: [&str; 3] = ["going", "waiting", "cut"];

/// list: your projects. chans: the channels this can be for. owner(project): its channel. start({project, folder, text, from}): begins a job and gives its id. jobs: all jobs. changed only rings a bell.
pub struct Around { pub list: Box<dyn Fn() -> Vec<Value> + Send + Sync>, pub chans: Box<dyn Fn() -> Vec<String> + Send + Sync>, pub owner: Box<dyn Fn(&Value) -> Option<String> + Send + Sync>, pub start: Box<dyn Fn(&Value) -> Res<String> + Send + Sync>, pub jobs: Box<dyn Fn() -> Vec<Value> + Send + Sync>, pub changed: Box<dyn Fn() + Send + Sync> }
pub struct In { root: PathBuf, a: Around, one: Mutex<()> }
#[derive(Clone)]
pub struct Repeat(pub Arc<In>);

impl Repeat {
    pub fn new(root: &Path, a: Around) -> Self { Repeat(Arc::new(In { root: root.into(), a, one: Mutex::new(()) })) }
    fn file(&self) -> PathBuf { self.0.root.join("repeats.json") }
    fn all(&self) -> Vec<Value> { load(&self.file()).map(|v| list(&v, "list").iter().filter(|r| ok_id(text(r, "id"))).cloned().collect()).unwrap_or_default() }
    /// A file that is there but can't be read is never written over.
    fn save(&self, l: &[Value]) -> Res<()> { let f = self.file(); if f.exists() && load(&f).is_none() { return Err("repeats.json can’t be read".into()); } write_json(&f, &json!({ "list": l })) }
    /// Only called while `one` is held.
    fn put(&self, r: &Value) -> Res<()> { let mut l = self.all(); match l.iter_mut().find(|x| x["id"] == r["id"]) { Some(x) => *x = r.clone(), None => l.push(r.clone()) } self.save(&l) }
    /// Its project, also when that got a new name or a new place on the list.
    fn project(&self, r: &Value, l: &[Value]) -> Option<(Value, String)> { let p = l.iter().find(|p| p["id"] == r["project"]).or_else(|| l.iter().find(|p| folders(p).iter().any(|f| norm(f) == norm(text(r, "folder")))))?; let f = code(p)?; Some((p.clone(), f)) }
    fn there(&self, ch: &str) -> bool { ch == MAINID || (self.0.a.chans)().iter().any(|c| c == ch) }
    /// The projects of a channel that agents can work on. Everything has all of them.
    fn mine(&self, ch: &str) -> Vec<Value> { (self.0.a.list)().into_iter().filter(|p| code(p).is_some() && (ch == MAINID || (self.0.a.owner)(p).as_deref() == Some(ch))).collect() }
    /// A repeat whose project is gone stays with the channel it was in.
    fn of(&self, ch: &str, r: &Value, l: &[Value]) -> bool { ch == MAINID || match self.project(r, l) { Some((p, _)) => (self.0.a.owner)(&p).as_deref() == Some(ch), None => r["channel"] == ch } }

    /// Every half minute.
    pub fn look(&self, now: i64) {
        let _one = self.0.one.lock().unwrap(); let l = self.all(); if !l.iter().any(|r| r["on"] == json!(true)) { return; } let projects = (self.0.a.list)(); let mut moved = false;
        for mut r in l.into_iter().filter(|r| r["on"] == json!(true)) {
            let jobs = (self.0.a.jobs)(); let at = num(&r["fresh"]); let tail: Vec<(Value, &str)> = list(&r, "rounds").iter().filter(|x| num(&x["n"]) > at).map(|x| (x.clone(), state(x, &jobs, now))).collect();
            if tail.len() >= BAD && tail[tail.len() - BAD..].iter().all(|x| ["refused", "stopped", "failed"].contains(&x.1)) { r["on"] = json!(false); r["why"] = json!(format!("It paused itself: {BAD} rounds in a row stopped or got a No. The last one: {}", self.says(&tail[tail.len() - 1].0, tail[tail.len() - 1].1, &jobs))); moved |= self.kept(&r); continue; }
            match turn(&Local, &r, now) {
                Turn::Wait(_) => continue,
                Turn::Over => { r["on"] = json!(false); r["over"] = json!(true); }
                Turn::Missed(t) => { r["seen"] = json!(t); r["skip"] = json!({ "at": t, "why": "Tokening was closed at that time" }); }
                Turn::Due(t) => { r["seen"] = json!(t); if let Some(x) = tail.iter().rev().find(|x| OPEN.contains(&x.1)) { r["skip"] = json!({ "at": t, "why": if x.1 == "waiting" { "The round before still waits for your yes" } else { "The round before wasn’t over yet" } }); } else if self.project(&r, &projects).is_none() { r["skip"] = json!({ "at": t, "why": "Its project isn’t on your list" }); } else if self.kept(&r) { let _ = self.round(&mut r, &projects, now); } } // noted first, so closing right here never gives the same round twice
            }
            moved |= self.kept(&r);
        }
        if moved { (self.0.a.changed)(); }
    }
    fn kept(&self, r: &Value) -> bool { self.put(r).map_err(|e| eprintln!("repeat: {e}")).is_ok() }
    /// One round: a job like any other.
    fn round(&self, r: &mut Value, l: &[Value], now: i64) -> Res<()> {
        let (p, f) = self.project(r, l).ok_or("Its project isn’t on your list any more")?; let n = num(&r["count"]) + 1; r["count"] = json!(n); if let Some(o) = r.as_object_mut() { o.shift_remove("skip"); } r["folder"] = json!(f);
        let words = format!("{}\n\nThis job repeats ({}), and this is round {n}. Look at how things are now. If nothing needs changing, change nothing and say what you found in two sentences.", text(r, "text"), when(r));
        let (x, e) = match (self.0.a.start)(&json!({ "project": p["name"], "folder": f, "text": words, "from": { "repeat": r["id"] } })) { Ok(id) => (json!({ "job": id, "at": now, "n": n }), None), Err(e) => (json!({ "error": flat(&e, 160), "at": now, "n": n }), Some(e)) };
        let mut h = list(r, "rounds").to_vec(); h.push(x); r["rounds"] = json!(h[h.len().saturating_sub(12)..]); e.map_or(Ok(()), Err)
    }
    /// What came out of a round, in a sentence.
    fn says(&self, x: &Value, s: &str, jobs: &[Value]) -> String {
        if s == "failed" { return format!("It couldn’t start: {}", text(x, "error")); } let Some(t) = jobs.iter().find(|t| t["id"] == x["job"]) else { return String::new() };
        match s { "refused" => { let n = load(&self.0.root.join("approvals").join("answered").join(format!("{}.json", text(t, "id")))).map(|a| flat(&word(&a["note"]), 160)).unwrap_or_default(); if n.is_empty() { "You said no".into() } else { format!("You said no: {n}") } } "nothing" => { let m = text(t, "summary"); flat(if m.is_empty() { text(t, "step") } else { m }, 400) } "done" | "undone" | "waiting" => flat(text(t, "summary"), 400), _ => flat(text(t, "step"), 200) }
    }

    /// {channel, do: "make" | "change" | "on" | "off" | "now" | "remove", id, project, text, every, at, end}. From your phone only on, off and now.
    pub fn act(&self, o: &Value, desk: bool) -> Res<()> { let r = { let _one = self.0.one.lock().unwrap(); self.go(o, desk) }; (self.0.a.changed)(); r }
    fn go(&self, o: &Value, desk: bool) -> Res<()> {
        let (ch, what, now) = (text(o, "channel"), text(o, "do"), millis() as i64); if !self.there(ch) { return Err("Repeating jobs aren’t for this channel".into()); } if !desk && !["on", "off", "now"].contains(&what) { return Err("Change that on your computer".into()); }
        let has = |k: &str| o.get(k).is_some_and(|v| !v.is_null()); let today = Local::now().date_naive(); let words = |v: &Value| { let s = cut(word(v).trim(), 4000); if s.is_empty() { Err("Say what it has to do".to_string()) } else { Ok(s) } }; let projects = (self.0.a.list)();
        let find = |v: &Value| -> Res<Value> { let (l, n) = (self.mine(ch), word(v)); if n.trim().is_empty() { return if l.len() == 1 { Ok(l[0].clone()) } else { Err(if l.is_empty() { "There is no project with code here yet" } else { "Pick the project first" }.into()) }; } let by: Vec<&Value> = l.iter().filter(|p| bare(text(p, "name")) == bare(&n)).collect(); match (l.iter().find(|p| p["id"] == *n), &by[..]) { (Some(p), _) => Ok(p.clone()), (None, [p]) => Ok((*p).clone()), (None, []) => Err(format!("I couldn’t find a project with code called {} here", flat(&n, 60))), _ => Err(format!("There is more than one {}", flat(&n, 60))) } };
        if what == "make" {
            if self.all().len() >= MOST { return Err(format!("There are {MOST} repeating jobs already. Remove one first")); } let (t, p) = (words(&o["text"])?, find(&o["project"])?); let e = every(&o["every"], &word(&o["at"]))?; let z = end(&o["end"], 0, today)?;
            let mut n = now as u64; while self.all().iter().any(|r| r["id"] == b36(n)) { n += 1; } let r = json!({ "id": b36(n), "project": p["id"], "folder": code(&p), "channel": ch, "text": t, "every": e, "end": z, "on": true, "from": now, "seen": now, "fresh": 0, "count": 0, "rounds": [] });
            if after(&Local, &r, now).is_none_or(|t| t > last(&Local, &r)) { return Err("It would end before its first round. Pick a later end".into()); } return self.put(&r);
        }
        let mut r = self.all().into_iter().find(|r| r["id"] == o["id"] && self.of(ch, r, &projects)).ok_or("That repeating job isn’t there any more")?; let fits = |r: &Value| turn(&Local, r, now.max(num(&r["seen"]))) != Turn::Over;
        match what {
            "remove" => { let l: Vec<Value> = self.all().into_iter().filter(|x| x["id"] != r["id"]).collect(); return self.save(&l); }
            "off" => { r["on"] = json!(false); r["why"] = Value::Null; }
            "on" => { if r["on"] == json!(true) { return Ok(()); } r["seen"] = json!(now); if !fits(&r) { return Err(if desk { "It has ended. Choose a new end first" } else { "It has ended. Choose a new end on your computer" }.into()); } r["on"] = json!(true); r["fresh"] = r["count"].clone(); r["over"] = Value::Null; r["why"] = Value::Null; r["skip"] = Value::Null; }
            "now" => { let jobs = (self.0.a.jobs)(); if let Some(s) = list(&r, "rounds").iter().map(|x| state(x, &jobs, now)).find(|s| OPEN.contains(s)) { return Err(if s == "waiting" { "The last round still waits for your yes" } else { "The last round isn’t over yet" }.into()); } let e = self.round(&mut r, &projects, now); self.put(&r)?; return e; }
            "change" => {
                if has("text") { r["text"] = json!(words(&o["text"])?); } if has("project") { let p = find(&o["project"])?; r["folder"] = json!(code(&p)); r["project"] = p["id"].clone(); if ch != MAINID { r["channel"] = json!(ch); } }
                if has("every") || has("at") { let old = r["every"].clone(); let at = if has("at") { word(&o["at"]) } else { text(&old, "at").into() }; let e = every(if has("every") { &o["every"] } else { &old }, &at)?; if e != old { r["every"] = e; r["from"] = json!(now); r["seen"] = json!(now); } }
                if has("end") { let e = end(&o["end"], num(&r["count"]), today)?; if e["rounds"].is_null() || e["rounds"] != r["end"]["rounds"] || r["over"] == json!(true) { r["end"] = e; } } if !fits(&r) { return Err("It would end before its next round. Pick a later end".into()); }
                // A new end is how one that ended goes on.
                if r["over"] == json!(true) { r["on"] = json!(true); r["over"] = Value::Null; r["seen"] = json!(now); r["fresh"] = r["count"].clone(); }
            }
            _ => return Err("That isn’t something a repeating job can do".into()),
        }
        if let Some(m) = r.as_object_mut() { m.retain(|_, v| !v.is_null()); } self.put(&r)
    }

    /// What the page shows. `desk`: on this computer, where they are made and changed.
    pub fn view(&self, ch: &str, desk: bool) -> Res<Value> {
        if !self.there(ch) { return Err("Not for this channel".into()); } let (now, projects, jobs) = (millis() as i64, (self.0.a.list)(), (self.0.a.jobs)()); let all = self.all();
        let l: Vec<Value> = all.iter().filter(|r| self.of(ch, r, &projects)).map(|r| {
            let p = self.project(r, &projects); let on = r["on"] == json!(true); let rounds: Vec<Value> = list(r, "rounds").iter().rev().take(5).map(|x| { let s = state(x, &jobs, now); json!({ "at": x["at"], "job": x["job"], "state": s, "says": self.says(x, s, &jobs) }) }).collect();
            json!({ "id": r["id"], "text": r["text"], "project": p.as_ref().map_or(&r["project"], |p| &p.0["id"]), "name": p.as_ref().map_or("", |p| text(&p.0, "name")), "lost": p.is_none(), "on": on, "over": r["over"] == json!(true), "when": when(r), "ends": ends(r), "every": r["every"], "end": r["end"], "next": match turn(&Local, r, now) { Turn::Wait(t) if on => json!(t), Turn::Due(_) if on => json!(now), _ => Value::Null }, "why": text(r, "why"), "skip": r["skip"], "count": num(&r["count"]), "open": rounds.iter().any(|x| OPEN.contains(&text(x, "state"))), "rounds": rounds })
        }).collect();
        Ok(json!({ "ok": true, "id": ch, "desk": desk, "projects": self.mine(ch).iter().map(|p| json!({ "id": p["id"], "name": p["name"] })).collect::<Vec<_>>(), "list": l, "full": all.len() >= MOST, "usual": usual(Local::now().date_naive()).format("%Y-%m-%d").to_string() }))
    }
    /// For the chat, when there are any.
    pub fn told(&self, only: Option<&str>) -> String {
        let Ok(v) = self.view(only.unwrap_or(MAINID), true) else { return String::new() }; let l: Vec<String> = list(&v, "list").iter().map(|r| format!("{} | {} | {} | {} | {} | {}", text(r, "id"), if r["lost"] == json!(true) { "project not on the list" } else { text(r, "name") }, flat(text(r, "text"), 160), when(r), ends(r), if r["over"] == json!(true) { "ended".into() } else if r["on"] != json!(true) { format!("off. {}", text(r, "why")) } else { format!("next {}", said(num(&r["next"]))) })).collect();
        if l.is_empty() { String::new() } else { format!("Repeating jobs (id | project | what | when | end | now):\n{}\n", l.join("\n")) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;
    /// A clock like in much of Europe: an hour ahead from 01:00 UTC on 28 March to 01:00 UTC on 31 October 2027.
    #[derive(Clone)]
    struct Summer;
    impl Summer { fn is(u: &NaiveDateTime) -> FixedOffset { let d = |m, d| NaiveDate::from_ymd_opt(2027, m, d).unwrap().and_hms_opt(1, 0, 0).unwrap(); FixedOffset::east_opt(if *u >= d(3, 28) && *u < d(10, 31) { 7200 } else { 3600 }).unwrap() } }
    impl TimeZone for Summer {
        type Offset = FixedOffset;
        fn from_offset(_: &FixedOffset) -> Self { Summer }
        fn offset_from_local_date(&self, d: &NaiveDate) -> LocalResult<FixedOffset> { self.offset_from_local_datetime(&d.and_time(NaiveTime::MIN)) }
        fn offset_from_local_datetime(&self, t: &NaiveDateTime) -> LocalResult<FixedOffset> { let l: Vec<_> = [7200, 3600].into_iter().filter_map(FixedOffset::east_opt).filter(|o| Summer::is(&(*t - *o)) == *o).collect(); match l[..] { [a] => LocalResult::Single(a), [a, b] => LocalResult::Ambiguous(a, b), _ => LocalResult::None } }
        fn offset_from_utc_date(&self, d: &NaiveDate) -> FixedOffset { Summer::is(&d.and_time(NaiveTime::MIN)) }
        fn offset_from_utc_datetime(&self, t: &NaiveDateTime) -> FixedOffset { Summer::is(t) }
    }
    fn at(s: &str) -> i64 { moment(&Summer, NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()) }
    fn on(d: &[u64], t: &str) -> Value { json!({ "every": { "days": d, "at": t }, "seen": 0 }) }
    fn show(t: Option<i64>) -> String { Summer.timestamp_millis_opt(t.unwrap()).unwrap().naive_local().format("%Y-%m-%d %H:%M").to_string() }
    const ALL: [u64; 7] = [1, 2, 3, 4, 5, 6, 7];
    #[test]
    fn the_next_one() {
        let m = on(&[1], "09:00"); assert_eq!(show(after(&Summer, &m, at("2027-01-04 08:59"))), "2027-01-04 09:00"); assert_eq!(show(after(&Summer, &m, at("2027-01-04 09:00"))), "2027-01-11 09:00"); assert_eq!(show(before(&Summer, &m, at("2027-01-04 09:00"))), "2027-01-04 09:00"); assert_eq!(show(before(&Summer, &m, at("2027-01-04 08:59"))), "2026-12-28 09:00");
        let d = on(&ALL, "23:30"); assert_eq!(show(after(&Summer, &d, at("2027-02-28 23:30"))), "2027-03-01 23:30"); assert_eq!(show(after(&Summer, &d, at("2027-12-31 23:45"))), "2028-01-01 23:30"); assert_eq!(show(after(&Summer, &on(&[2, 6], "07:15"), at("2027-04-30 12:00"))), "2027-05-01 07:15");
        let h = json!({ "every": { "hours": 3 }, "from": at("2027-01-31 22:00") }); assert_eq!(show(after(&Summer, &h, at("2027-01-31 22:00"))), "2027-02-01 01:00"); assert_eq!(show(after(&Summer, &h, at("2027-02-01 01:00"))), "2027-02-01 04:00"); assert_eq!(before(&Summer, &h, at("2027-02-01 00:59")), None); assert_eq!(show(before(&Summer, &h, at("2027-02-01 04:10"))), "2027-02-01 04:00");
    }
    #[test]
    fn when_the_clock_changes() {
        // In spring nine o'clock stays nine o'clock, and half past two, which isn't there, is three.
        let d = on(&ALL, "09:00"); let (a, b) = (after(&Summer, &d, at("2027-03-27 08:00")), after(&Summer, &d, at("2027-03-27 10:00"))); assert_eq!((show(a), show(b)), ("2027-03-27 09:00".into(), "2027-03-28 09:00".into())); assert_eq!(b.unwrap() - a.unwrap(), 23 * HOUR);
        let n = on(&ALL, "02:30"); let t = after(&Summer, &n, at("2027-03-27 12:00")); assert_eq!(show(t), "2027-03-28 03:00"); assert_eq!(show(after(&Summer, &n, t.unwrap())), "2027-03-29 02:30");
        // In autumn half past two comes twice, and only the first counts.
        let t = after(&Summer, &n, at("2027-10-30 12:00")).unwrap(); assert_eq!(show(Some(t)), "2027-10-31 02:30"); assert_eq!(show(after(&Summer, &n, t + HOUR)), "2027-11-01 02:30"); assert_eq!(after(&Summer, &n, t).unwrap() - t, 25 * HOUR); assert_eq!(before(&Summer, &n, t + HOUR), Some(t));
        // Every three hours is three hours, whatever the clock does.
        let h = json!({ "every": { "hours": 3 }, "from": at("2027-03-28 00:00") }); assert_eq!(show(after(&Summer, &h, at("2027-03-28 00:00"))), "2027-03-28 04:00");
    }
    #[test]
    fn missed_ones_come_once_or_not_at_all() {
        let mut d = on(&ALL, "09:00"); d["seen"] = json!(at("2027-01-04 09:00")); let t = |r: &Value, n: &str| turn(&Summer, r, at(n));
        assert_eq!(t(&d, "2027-01-04 20:00"), Turn::Wait(at("2027-01-05 09:00"))); assert_eq!(t(&d, "2027-01-08 09:00"), Turn::Due(at("2027-01-08 09:00"))); assert_eq!(t(&d, "2027-01-08 20:59"), Turn::Due(at("2027-01-08 09:00"))); assert_eq!(t(&d, "2027-01-08 21:00"), Turn::Missed(at("2027-01-08 09:00")));
        d["seen"] = json!(at("2027-01-08 09:00")); assert_eq!(t(&d, "2027-01-08 21:00"), Turn::Wait(at("2027-01-09 09:00"))); let h = json!({ "every": { "hours": 1 }, "from": at("2027-01-04 09:00"), "seen": at("2027-01-04 11:00") }); assert_eq!(t(&h, "2027-01-06 15:30"), Turn::Due(at("2027-01-06 15:00")));
        // A clock that was set back doesn't give a round twice.
        assert_eq!(t(&d, "2027-01-07 10:00"), Turn::Wait(at("2027-01-09 09:00")));
    }
    #[test]
    fn how_it_ends() {
        let t = |r: &Value, n: &str| turn(&Summer, r, at(n)); let mut d = on(&ALL, "09:00"); d["seen"] = json!(at("2027-01-30 09:00")); d["end"] = json!({ "date": "2027-01-31" });
        assert_eq!(t(&d, "2027-01-30 10:00"), Turn::Wait(at("2027-01-31 09:00"))); assert_eq!(t(&d, "2027-01-31 09:01"), Turn::Due(at("2027-01-31 09:00"))); assert_eq!(t(&d, "2027-02-01 09:01"), Turn::Missed(at("2027-01-31 09:00"))); d["seen"] = json!(at("2027-01-31 09:00")); assert_eq!(t(&d, "2027-01-31 09:02"), Turn::Over);
        d["end"] = json!({ "rounds": 3, "of": 2 }); d["count"] = json!(4); assert!(matches!(t(&d, "2027-01-31 10:00"), Turn::Wait(_))); d["count"] = json!(5); assert_eq!(t(&d, "2027-01-31 10:00"), Turn::Over); d["end"] = json!({ "never": true }); assert!(matches!(t(&d, "2031-01-31 08:00"), Turn::Missed(_)));
        let u = |y, m, d| usual(NaiveDate::from_ymd_opt(y, m, d).unwrap()).to_string(); assert_eq!([u(2027, 1, 2), u(2026, 11, 30), u(2027, 11, 30), u(2027, 1, 31)], ["2027-04-02", "2027-02-28", "2028-02-29", "2027-04-30"]);
    }
    #[test]
    fn what_people_say() {
        let e = |s: &str, a: &str| every(&json!(s), a).map(|e| when(&json!({ "every": e }))); let ok = |s: &str, a: &str| e(s, a).unwrap();
        assert_eq!([ok("3 hours", ""), ok("every hour", ""), ok("day", "7:30"), ok("every weekday", "18:00"), ok("Monday", "09:00"), ok("thu, mon", ""), ok("weekend", "10:00"), ok("monday, wednesday and friday", "")], ["Every 3 hours", "Every hour", "Every day at 07:30", "Every weekday at 18:00", "Every Monday at 09:00", "Every Monday and Thursday at 09:00", "Every Saturday and Sunday at 10:00", "Every Monday, Wednesday and Friday at 09:00"]);
        for bad in ["2 days", "month", "15 minutes", "other day", "", "0 hours", "never"] { assert!(e(bad, "").is_err(), "{bad}"); } assert!(e("day", "25:00").is_err()); assert!(every(&json!({ "days": [] }), "09:00").is_err()); assert!(every(&json!({ "days": [9] }), "09:00").is_err());
        let d = NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(); let z = |v: Value| end(&v, 4, d).map(|e| ends(&json!({ "end": e }))); assert_eq!([z(Value::Null), z(json!("never")), z(json!("10 rounds")), z(json!({ "date": "2027-01-02" })), z(json!({ "rounds": 1 }))].map(|x| x.unwrap()), ["Ends on 2 April 2027", "No end", "Ends after 10 rounds", "Ends on 2 January 2027", "Ends after 1 round"]); for bad in [json!("2027-01-01"), json!("soon"), json!({ "rounds": 0 }), json!({ "date": "" })] { assert!(z(bad.clone()).is_err(), "{bad}"); }
    }
}
