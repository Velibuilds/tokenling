//! The numbers of your accounts, read from Buffer: how every post did, how this week went next to the one before, and what stands out.
//! It only reads there. What it read stays in results.json in the pipeline's folder, so the history grows beyond the month Buffer gives.
use super::*;
use std::collections::{BTreeMap, HashMap};

const MONTH: i64 = 31 * DAY - HOUR; // what every plan of Buffer gives
const FAR: i64 = 90 * DAY; // the first time
const AGAIN: i64 = 35 * DAY; // every time after that
const CUT: &str = "Buffer’s answer was too long and came cut off, so I didn’t use it";
const PIC: usize = 3 << 20;
const ENOUGH: usize = 5; // fewer posts than this say nothing
const KINDS: [(&str, &str); 9] = [("views", "views"), ("impressions", "views"), ("reach", "reach"), ("reactions", "reactions"), ("comments", "comments"), ("shares", "shares"), ("saves", "saves"), ("engagementRate", "rate"), ("averageTimeWatched", "watch")];
const SUMS: [&str; 7] = ["views", "reach", "reactions", "comments", "shares", "saves", "watched"];

/// What came back from Buffer for some accounts, and whether that was all of it.
#[derive(Default)]
struct Pages { posts: Vec<(String, Value)>, pics: Vec<(String, String)>, from: i64, whole: bool, error: Option<String> }
/// The first value in a text. Buffer can say something about its limits after it.
pub(super) fn first(t: &str) -> Option<Value> { serde_json::Deserializer::from_str(t.trim_start()).into_iter::<Value>().next()?.ok() }
fn plain(id: &str) -> bool { re!(ID, r"^[A-Za-z0-9_-]{8,64}$"); ID.is_match(id) }
fn when(v: &Value) -> Option<i64> { v.as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| d.timestamp_millis()) }
fn amount(v: &Value) -> Option<f64> { v.as_f64().or_else(|| v.as_str()?.trim().parse().ok()).filter(|n| n.is_finite()) }
/// 12 and not 12.0.
fn tidy(n: f64) -> Value { let n = (n * 100.0).round() / 100.0; if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) } }
fn head(t: &str) -> String { flat(t.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), 140) }
/// The word people are asked to send: DM me "BREAD", or ابعتلي كلمة خبز.
pub(super) fn keyword(t: &str) -> String {
    re!(R, r#"(?i)(?:\bDM me\b(?:\s+(?:the\s+)?(?:word|keyword)\b)?|ابعت\s?لي\s+كلمة)[\s:\u{200e}\u{200f}]*(["“”„'‘’«*]*)([\p{L}\p{N}][\p{L}\p{M}\p{N}_-]{0,39})"#);
    const SMALL: [&str; 30] = ["a", "an", "the", "for", "and", "or", "if", "to", "at", "on", "in", "with", "about", "your", "when", "here", "now", "today", "anytime", "any", "anything", "what", "so", "directly", "first", "privately", "instead", "but", "we", "i"];
    R.captures_iter(t).find(|c| !c[1].is_empty() || !SMALL.contains(&&c[2].to_lowercase()[..])).map(|c| c[2].to_string()).unwrap_or_default()
}
/// What Buffer said about the posts, or why it can't be used. An answer that was cut off is never "no posts".
fn posts_in(t: &str) -> Res<Value> {
    re!(TORN, r"(?i)too large|too long|exceeds|truncated|saved to|persisted"); match first(t) { Some(v) if v["edges"].is_array() => Ok(v), Some(_) => Err("Buffer answered something I can’t read".into()), None if t.trim_start().starts_with('{') || TORN.is_match(t) => Err(CUT.into()), None => Err(format!("Buffer said: {}", flat(t, 140))) }
}
/// Only a real picture, and not a big one.
fn a_picture(b: &[u8]) -> bool { b.len() <= PIC && (b.starts_with(&[0xff, 0xd8, 0xff]) || b.starts_with(&[0x89, b'P', b'N', b'G']) || b.len() > 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP") }
fn on_the_web(u: &str) -> bool { url::Url::parse(u).is_ok_and(|u| u.scheme() == "https" && u.port().is_none() && u.username().is_empty() && u.password().is_none() && matches!(u.host(), Some(url::Host::Domain(h)) if h.contains('.'))) }
/// An address on the internet, and not on this computer or the network it is in.
fn public(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr::{V4, V6}; match ip.to_canonical() { V4(a) => { let o = a.octets(); !(a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_multicast() || a.is_broadcast() || o[0] == 0 || o[0] == 100 && (64..128).contains(&o[1])) } V6(a) => { let s = a.segments(); !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || s[0] & 0xfe00 == 0xfc00 || s[0] & 0xffc0 == 0xfe80 || s[0] & 0xffc0 == 0xfec0) } }
}
/// Looks a name up like always, and gives only addresses on the internet back. The connection uses exactly these.
#[derive(Debug)]
struct Outside;
impl ureq::unversioned::resolver::Resolver for Outside {
    fn resolve(&self, uri: &ureq::http::Uri, c: &ureq::config::Config, t: ureq::unversioned::transport::NextTimeout) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let l = ureq::unversioned::resolver::DefaultResolver::default().resolve(uri, c, t)?; let mut o = self.empty(); for a in l.iter().filter(|a| public(a.ip())) { o.push(*a); } if o.is_empty() { Err(ureq::Error::HostNotFound) } else { Ok(o) }
    }
}
/// A picture from the web, without following it anywhere else.
pub(super) fn fetch(u: &str) -> Res<Vec<u8>> {
    let c = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).max_redirects(0).http_status_as_error(false).https_only(true).proxy(None).build(); let a = ureq::Agent::with_parts(c, ureq::unversioned::transport::DefaultConnector::default(), Outside);
    let mut r = a.get(u).call().map_err(es)?; if r.status().as_u16() != 200 || !r.headers().get("content-type").and_then(|t| t.to_str().ok()).is_some_and(|t| t.starts_with("image/")) { return Err("That isn’t a picture".into()); } r.body_mut().with_config().limit(PIC as u64 + 1).read_to_vec().map_err(es)
}
fn middle(l: &[f64]) -> f64 { let mut l = l.to_vec(); l.sort_by(f64::total_cmp); let n = l.len(); if n == 0 { 0.0 } else if n % 2 == 1 { l[n / 2] } else { (l[n / 2 - 1] + l[n / 2]) / 2.0 } }
fn said(n: f64) -> String { let s = (n.round() as i64).to_string(); s.bytes().enumerate().map(|(i, b)| if i > 0 && (s.len() - i) % 3 == 0 { format!(",{}", b as char) } else { (b as char).to_string() }).collect() }
fn several(k: &str) -> &'static str { match k { "reel" => "reels", "story" => "stories", _ => "posts" } }
/// Under a day old when it was counted: too early to judge.
fn young(p: &Value, now: i64) -> bool { age(p, now) < DAY }
/// Views keep coming for days. Posts are only held against each other when each had a week, or last night’s reel looks worse than last month’s.
fn settled(p: &Value, now: i64) -> bool { age(p, now) >= 7 * DAY }
/// How old it was when it was counted.
fn age(p: &Value, now: i64) -> i64 { let at = num(p, "at"); [now, num(p, "got"), num(p, "fresh")].into_iter().filter(|t| *t > 0).min().unwrap_or(now) - at }
/// One post the way it is kept, from what Buffer says about it.
fn take(x: &Value, channel: &Value, now: i64) -> Option<(String, Value)> {
    let id = text(x, "id"); let at = when(&x["sentAt"]).or_else(|| when(&x["dueAt"]))?; if !plain(id) { return None; } let t = text(x, "text"); let mut m = json!({});
    for v in list(x, "metrics") { if let Some(n) = amount(&v["value"]) { if let Some((_, k)) = KINDS.iter().find(|k| v["type"] == k.0) { if v["type"] != "impressions" || m.get(*k).is_none() { m[*k] = tidy(n); } } else if v["type"] == "totalTimeWatched" { m["watched"] = tidy(n); } } }
    let (insta, a) = (channel["service"] == "instagram", list(x, "assets")); let film = a.len() == 1 && a[0]["type"] == "video"; let counted = m.as_object().is_some_and(|m| !m.is_empty());
    let kind = if insta && t.trim().is_empty() && counted && m.get("shares").is_none() && m.get("saves").is_none() { "story" } else if film && channel["service"] != "linkedin" || insta && m.get("watch").is_some() { "reel" } else { "post" };
    Some((id.into(), json!({ "account": channel["id"], "service": channel["service"], "at": at, "kind": kind, "text": cut(t, 3000), "m": m, "fresh": when(&x["metricsUpdatedAt"]), "got": now })))
}
/// The sum of some posts. What a service doesn't give stays empty, and a rate is the middle ground of the posts that are old enough.
fn total(l: &[&Value], now: i64) -> Value {
    let mut o = json!({ "posts": l.len() }); for k in SUMS { let n: Vec<f64> = l.iter().filter_map(|p| p["m"][k].as_f64()).collect(); o[k] = if n.is_empty() { Value::Null } else { tidy(n.iter().sum()) }; }
    let r: Vec<f64> = l.iter().filter(|p| !young(p, now)).filter_map(|p| p["m"]["rate"].as_f64()).collect(); o["rate"] = if r.is_empty() { Value::Null } else { tidy(r.iter().sum::<f64>() / r.len() as f64) }; o
}

impl Content {
    fn book(&self) -> Res<Value> { let f = self.dir().join("results.json"); match load(&f) { Some(v) if v.is_object() => Ok(v), None if !f.exists() => Ok(json!({})), _ => Err("results.json can’t be read, so I left it alone".into()) } }
    fn note(&self, f: impl FnOnce(&mut Value)) -> Res<()> { let _one = self.0.books.lock().unwrap(); let mut b = self.book()?; f(&mut b); write_json(&self.dir().join("results.json"), &b) }
    fn counting(&self) -> bool { self.0.busy.lock().unwrap().iter().any(|b| b.what == "numbers") || list(&self.state(), "jobs").iter().any(|j| j["what"] == "numbers") }
    /// Once a day, when somebody looks at the results. Also while Content itself is off.
    pub(super) fn daily(&self, now: i64) -> bool {
        if !self.dir().join("results.json").exists() || *self.0.working.lock().unwrap() { return false; } if self.counting() { return self.kick(); } let Ok(b) = self.book() else { return false }; let (at, tried) = (num(&b, "at"), num(&b, "tried"));
        if at == 0 && num(&b, "seen") == 0 || now - at < DAY || now - tried < DAY / 4 || (self.0.a.busy)() && now - at.max(num(&b, "seen")) < DAY * 3 / 2 { return false; } self.count().is_ok()
    }
    pub(super) fn count(&self) -> Res<()> { if self.counting() { return Err("It is counting already".into()); } self.book()?; self.queue(json!({ "what": "numbers" })) }
    /// Reads every account, one after the other. What it has read is kept, also when the next one doesn't work.
    pub(super) fn numbers(&self, id: &str, job: &Job) -> Res<()> {
        let now = self.now(); self.note(|b| b["tried"] = json!(now))?; let r = self.numbers_of(id, job, now); if !self.closing() { let e = r.as_ref().err().map(|e| flat(e, 300)).unwrap_or_default(); self.note(|b| b["error"] = json!(e))?; } r
    }
    fn numbers_of(&self, me: &str, job: &Job, now: i64) -> Res<()> {
        self.sow(); let l: Vec<Value> = self.channels().map_err(|m| m.why)?.into_iter().filter(|c| plain(text(c, "id"))).collect(); job.check()?; if l.is_empty() { return Err("There are no accounts in Buffer".into()); }
        let names: Vec<Value> = l.iter().map(|c| json!({ "id": c["id"], "name": flat(text(c, "name"), 80), "service": c["service"] })).collect(); self.note(|b| b["accounts"] = json!(names))?; let (mut bad, mut pics) = (vec![], vec![]);
        let mut orgs: Vec<&str> = vec![]; for c in &l { if !orgs.contains(&text(c, "org")) { orgs.push(text(c, "org")); } }
        for org in orgs {
            let on: Vec<&Value> = l.iter().filter(|c| c["org"] == org).collect(); self.say(me, "Reading the posts"); let b = self.book()?; let back = if on.iter().all(|c| num(&b["from"][text(c, "id")], "to") > now - MONTH) { AGAIN } else { FAR };
            let mut r = self.pages(org, &on, None, 100, 3, now - back, now, job); job.check()?; if r.posts.is_empty() && r.error.as_ref().is_some_and(|e| e.starts_with("Buffer said")) { r = self.pages(org, &on, None, 100, 3, now - MONTH, now, job); job.check()?; }
            if r.error.as_deref() == Some(CUT) { for c in on { self.say(me, &format!("Reading {}", flat(text(c, "name"), 60))); let r = self.pages(org, &[c], Some(text(c, "id")), 10, 12, now - MONTH, now, job); job.check()?; if let Some(e) = self.merge(&[c], r, now, &mut pics)? { bad.push(format!("{}: {e}", flat(text(c, "name"), 60))); } } } else if let Some(e) = self.merge(&on, r, now, &mut pics)? { bad.push(e); }
        }
        self.say(me, "Getting the covers"); let d = self.dir().join("look-results"); let b = self.book()?; let from = std::time::Instant::now(); let mut lost = vec![]; for (id, u) in pics { job.check()?; if from.elapsed() > Duration::from_secs(240) { break; } let f = d.join(format!("{id}.jpg")); if f.exists() || num(&b["nopic"], &id) >= 3 { continue; } let r = if on_the_web(&u) { (self.0.a.get)(&u).and_then(|b| if a_picture(&b) { Ok(b) } else { Err("That isn’t a picture".into()) }) } else { Err("That isn’t an address for a picture".into()) }; match r { Ok(p) => { fs::create_dir_all(&d).map_err(es)?; let n = d.join(format!("{id}.new")); fs::write(&n, p).map_err(es)?; crate::sys::rename_over(&n, &f)?; } Err(_) => lost.push(id) } }
        if !lost.is_empty() { self.note(|b| { if !b["nopic"].is_object() { b["nopic"] = json!({}); } for id in lost { b["nopic"][&id] = json!(num(&b["nopic"], &id) + 1); } })?; }
        if bad.is_empty() { Ok(()) } else { Err(bad.join(". ")) }
    }
    /// The posts since a day, newest first, page by page.
    #[allow(clippy::too_many_arguments)]
    fn pages(&self, org: &str, on: &[&Value], only: Option<&str>, each: usize, most: usize, from: i64, now: i64, job: &Job) -> Pages {
        let iso = |t: i64| DateTime::from_timestamp_millis(t).unwrap_or_default().format("%Y-%m-%dT%H:%M:%SZ").to_string(); let (mut next, mut seen, mut o) = (String::new(), HashSet::new(), Pages { from, ..Default::default() });
        for _ in 0..most {
            let mut want = json!({ "organizationId": org, "status": ["sent"], "includeMetrics": true, "first": each, "sort": [{ "field": "dueAt", "direction": "desc" }], "dueAt": { "start": iso(from), "end": iso(now) } }); if let Some(c) = only { want["channelIds"] = json!([c]); } if !next.is_empty() { want["after"] = json!(next); }
            let v = match self.buffer("list_posts", want).map_err(|m| m.why).and_then(|t| posts_in(&t)) { Ok(v) => v, Err(e) => { o.error = Some(e); break; } }; if job.check().is_err() { o.error = Some("It was stopped".into()); break; }
            for x in list(&v, "edges") { let x = &x["node"]; if let Some(p) = on.iter().find(|c| c["id"] == x["channelId"]).and_then(|c| take(x, c, now)) { if let Some(u) = list(x, "assets").first().map(|a| or(text(a, "thumbnail"), if a["type"] == "image" { text(a, "source") } else { "" })).filter(|u| !u.is_empty()) { o.pics.push((p.0.clone(), u.to_string())); } o.posts.push(p); } }
            next = text(&v["pageInfo"], "endCursor").into(); if v["pageInfo"]["hasNextPage"] != json!(true) { o.whole = true; break; } if next.is_empty() || !seen.insert(next.clone()) { break; }
        } o
    }
    /// Puts what it read with what was there. Gives back what you should know about it.
    fn merge(&self, on: &[&Value], r: Pages, now: i64, pics: &mut Vec<(String, String)>) -> Res<Option<String>> {
        pics.extend(r.pics); let last = r.posts.iter().map(|(_, p)| num(p, "at")).min(); let month = now - MONTH;
        // A plan that only gives a month doesn't say so. Without a post from before that, it isn't sure that there was none.
        let reach = if r.error.is_some() { None } else if !r.whole { last } else if last.is_some_and(|l| l < month - DAY) { Some(r.from) } else { Some(r.from.max(month)) };
        self.note(|b| {
            for k in ["posts", "from"] { if !b[k].is_object() { b[k] = json!({}); } } for (k, mut p) in r.posts { let old = &b["posts"][&k]; if p["m"].as_object().is_some_and(|m| m.is_empty()) && old["m"].as_object().is_some_and(|m| !m.is_empty()) { for x in ["m", "kind", "fresh", "got"] { p[x] = old[x].clone(); } } b["posts"][&k] = p; }
            // How far back nothing is missing. It grows as long as what it read each time touches what it had.
            if let Some(r) = reach { for c in on { let id = text(c, "id"); let o = &b["from"][id]; let start = if o["to"].as_i64().is_some_and(|t| t >= r) { r.min(num(o, "from")) } else { r }; b["from"][id] = json!({ "from": start, "to": now }); } b["at"] = json!(now); }
        })?;
        Ok(match r.error { Some(e) => Some(e.trim_end_matches('.').to_string()), None if !r.whole => last.filter(|l| *l > month + DAY).map(|l| format!("There are more posts than I read at once, so the numbers start at {}", day(l).format("%-d %b"))), None => None })
    }
    /// The posts that were tried out before, from a list on this computer. Only their first lines are kept.
    pub(super) fn sow(&self) {
        let s = self.settings(); let p = text(&s, "posted"); let l: Vec<String> = if p.is_empty() { vec![] } else { let Some(Value::Array(l)) = fs::metadata(p).ok().filter(|m| m.is_file() && m.len() < 20 << 20).and_then(|_| load(Path::new(p))) else { return }; l.iter().map(|x| bare(&head(text(x, "caption")))).filter(|x| !x.is_empty()).collect() };
        if self.book().is_ok_and(|b| json!(l) != if b["trials"].is_null() { json!([]) } else { b["trials"].clone() }) { let _ = self.note(|b| b["trials"] = json!(l)); }
    }
    pub(super) fn dms(&self, id: &str, n: &Value) -> Res<()> {
        let n = match n { Value::Null => None, n => Some(n.as_f64().filter(|n| (0.0..=1e6).contains(n) && n.fract() == 0.0).ok_or("Write a number")? as i64) }; if !plain(id) || !self.book()?["posts"][id].is_object() { return Err("That post isn’t there".into()); }
        self.note(|b| { if !b["dms"].is_object() { b["dms"] = json!({}); } match n { Some(n) => b["dms"][id] = json!(n), None => { b["dms"].as_object_mut().unwrap().shift_remove(id); } } })?; self.changed(); Ok(())
    }
    /// The cover of a post in the results.
    pub(super) fn cover(&self, id: &str, n: usize) -> Res<PathBuf> { let gone = || "That picture isn’t there".to_string(); if !plain(id) || n != 1 { return Err(gone()); } let d = self.dir().join("look-results"); let (f, home) = (fs::canonicalize(d.join(format!("{id}.jpg"))).map_err(|_| gone())?, fs::canonicalize(self.dir()).map_err(|_| gone())?); if f.starts_with(home) && f.is_file() { Ok(f) } else { Err(gone()) } }

    /// What the page shows. It never asks Buffer anything. A peek, for one line on another page, doesn't count as opening it.
    pub fn results(&self, o: &Value) -> Value { match self.shown(o) { Ok(v) => v, Err(e) => json!({ "ok": false, "error": flat(&e, 200) }) } }
    fn shown(&self, o: &Value) -> Res<Value> {
        let mut b = self.book()?; let now = self.now(); if num(&b, "seen") == 0 && !yes(&o["peek"]) { self.note(|b| b["seen"] = json!(now))?; b["seen"] = json!(now); } let days = match num(o, "days") { 7 => 7, 90 => 90, _ => 30 }; let who = text(o, "account");
        // Whole days, today included. The time before is exactly as long, up to the same hour.
        let start = moment(&format!("{}T00:00", (day(now).date_naive() - TimeDelta::days(days - 1)).format("%Y-%m-%d"))).map_or(now - days * DAY, |t| t.timestamp_millis()); let (was, till) = (start - days * DAY, now - days * DAY);
        let none = serde_json::Map::new(); let all = b["posts"].as_object().unwrap_or(&none); let within = |a: i64, z: i64| move |p: &Value| { let t = num(p, "at"); t >= a && t <= z }; let (this, before) = (within(start, now), within(was, till));
        let sum = |id: &str, service: &str| { let of = |f: &dyn Fn(&Value) -> bool| all.values().filter(|p| p["account"] == id && f(p)).collect::<Vec<_>>(); let mut t = total(&of(&this), now); if service == "linkedin" { t["seen"] = json!("impressions"); } let f = &b["from"][id]; t["before"] = if f["from"].as_i64().is_some_and(|f| f <= was) && num(f, "to") >= till { let x = total(&of(&before), now); json!({ "views": x["views"], "reach": x["reach"], "posts": x["posts"] }) } else { Value::Null }; t };
        let accounts: Vec<Value> = list(&b, "accounts").iter().map(|a| { let mut v = a.clone(); v.as_object_mut().unwrap().extend(sum(text(a, "id"), text(a, "service")).as_object().cloned().unwrap()); v }).collect(); let mine: Vec<&Value> = accounts.iter().filter(|a| who.is_empty() || a["id"] == who).collect();
        let ours = |p: &&Value| mine.iter().any(|a| a["id"] == p["account"]); let mut l: Vec<(&String, &Value)> = all.iter().filter(|(_, p)| this(p) && ours(p)).collect(); l.sort_by_key(|(_, p)| std::cmp::Reverse(num(p, "at"))); let seen: Vec<&Value> = l.iter().map(|x| x.1).collect();
        let mut whole = total(&seen, now); whole["before"] = if !mine.is_empty() && mine.iter().all(|a| a["before"].is_object()) { let x = total(&all.values().filter(|p| before(p)).filter(ours).collect::<Vec<_>>(), now); json!({ "views": x["views"], "reach": x["reach"], "posts": x["posts"] }) } else { Value::Null };
        let mut lines: BTreeMap<(String, &str), Vec<&Value>> = BTreeMap::new(); for p in &seen { lines.entry((day(num(p, "at")).format("%Y-%m-%d").to_string(), text(p, "account"))).or_default().push(p); } let daily: Vec<Value> = lines.into_iter().map(|((d, a), l)| json!({ "day": d, "account": a, "views": total(&l, now)["views"], "posts": l.len() })).collect();
        let own: HashMap<String, (String, bool)> = self.all("posts").iter().filter(|p| yes(&p["buffer"])).map(|p| (text(p, "buffer").to_string(), (text(p, "id").to_string(), yes(&p["trial"])))).collect(); let tried: HashSet<&str> = list(&b, "trials").iter().filter_map(|t| t.as_str()).collect(); let pics: HashSet<String> = names(&self.dir().join("look-results")).into_iter().collect();
        let posts: Vec<Value> = l.iter().take(500).map(|(id, p)| { let m = &p["m"]; let t = text(p, "text"); let h = head(t); let o = own.get(&id[..]); json!({ "id": id, "account": p["account"], "service": p["service"], "at": p["at"], "kind": p["kind"], "title": h, "text": t, "key": keyword(t), "views": m["views"], "reach": m["reach"], "reactions": m["reactions"], "comments": m["comments"], "shares": m["shares"], "saves": m["saves"], "rate": m["rate"], "watch": m["watch"], "dms": b["dms"][&id[..]], "young": young(p, now), "pic": pics.contains(&format!("{id}.jpg")), "trial": o.is_some_and(|o| o.1) || !h.is_empty() && tried.contains(&bare(&h)[..]), "mine": o.map_or("", |o| &o.0) }) }).collect();
        let fresh = seen.iter().filter_map(|p| p["fresh"].as_i64()).max(); let learn: Vec<Value> = learn(&seen, &mine, now).into_iter().map(|t| json!({ "text": t })).collect();
        Ok(json!({ "ok": true, "at": b["at"], "fresh": fresh, "busy": self.counting(), "error": text(&b, "error"), "days": days, "accounts": accounts, "total": whole, "daily": daily, "posts": posts, "learn": learn }))
    }
    /// What did well and badly lately, for Claude to think with. At most 8 lines, from accounts it writes for. Nothing when there is too little to say something.
    pub(super) fn lately(&self, channels: &[&str]) -> String {
        let (Ok(b), now) = (self.book(), self.now()) else { return String::new() }; let mut groups: BTreeMap<(&str, &str), Vec<&Value>> = BTreeMap::new(); for p in b["posts"].as_object().into_iter().flatten().map(|x| x.1) { if channels.contains(&text(p, "account")) && num(p, "at") > now - MONTH && p["kind"] != "story" && settled(p, now) && p["m"]["views"].is_number() { groups.entry((text(p, "account"), text(p, "kind"))).or_default().push(p); } }
        let mut l: Vec<(f64, String)> = vec![]; for ((a, k), g) in groups.into_iter().filter(|g| g.1.len() >= ENOUGH) { let mid = middle(&g.iter().filter_map(|p| p["m"]["views"].as_f64()).collect::<Vec<_>>()); let name = list(&b, "accounts").iter().find(|x| x["id"] == a).map(|x| text(x, "name")).unwrap_or(""); for p in g { let v = p["m"]["views"].as_f64().unwrap_or(0.0); let more = ["saves", "shares", "comments"].iter().filter_map(|k| p["m"][*k].as_f64().map(|n| format!(", {k} {}", said(n)))).collect::<String>(); l.push(((v + 1.0) / (mid + 1.0), format!("{} | {} | “{}” | views {}{more}, where the middle of its kind is {}", flat(name, 40), k, flat(&head(text(p, "text")), 90), said(v), said(mid)))); } }
        l.sort_by(|a, b| b.0.total_cmp(&a.0)); let well = l.iter().filter(|x| x.0 >= 1.25).take(4).map(|x| format!("- did well | {}", x.1)); let badly = l.iter().rev().filter(|x| x.0 <= 0.8).take(4).map(|x| format!("- did badly | {}", x.1)); well.chain(badly).collect::<Vec<_>>().join("\n")
    }
}
/// At most three plain sentences. Only the same kind of post on the same account is compared, and never a reason given.
fn learn(l: &[&Value], accounts: &[&Value], now: i64) -> Vec<String> {
    let (mut groups, mut one): (Vec<(f64, String)>, Vec<(f64, String)>) = (vec![], vec![]); let views = |l: &[&Value]| l.iter().filter_map(|p| p["m"]["views"].as_f64()).collect::<Vec<_>>();
    for a in accounts { for k in ["reel", "post", "story"] {
        let g: Vec<&Value> = l.iter().filter(|p| p["account"] == a["id"] && p["kind"] == k && settled(p, now) && p["m"]["views"].is_number()).copied().collect(); if g.len() < ENOUGH { continue; } let (name, many) = (text(a, "name"), several(k));
        let arabic = |p: &Value| { re!(AR, r"\p{Arabic}"); AR.is_match(text(p, "text")) }; type Split<'a> = (&'a dyn Fn(&Value) -> bool, &'a str, &'a str); let ways: [Split; 3] = [(&|p| !keyword(text(p, "text")).is_empty(), "that ask for a word by DM", "that don’t ask for a word by DM"), (&arabic, "in Arabic", "in other languages"), (&|p| chrono::Timelike::hour(&day(num(p, "at"))) >= 15, "from 15:00 on", "earlier in the day")];
        for (f, yes, no) in ways { if k == "story" && yes != "from 15:00 on" { continue; } let (x, y): (Vec<&Value>, Vec<&Value>) = g.iter().partition(|p| f(p)); if x.len() < ENOUGH || y.len() < ENOUGH { continue; } let (m, n) = (middle(&views(&x)), middle(&views(&y))); let r = (m + 1.0) / (n + 1.0); if (0.8..1.25).contains(&r) { continue; } let [(hi, a, i), (lo, b, j)] = if m > n { [(m, yes, x.len()), (n, no, y.len())] } else { [(n, no, y.len()), (m, yes, x.len())] }; groups.push((r.max(1.0 / r), format!("On {name}, {many} {a} got more views so far: {} for a typical one, against {} for {many} {b} ({i} and {j} {many})", said(hi), said(lo)))); }
        let mid = middle(&views(&g)); let best = g.iter().max_by(|a, b| a["m"]["views"].as_f64().unwrap_or(0.0).total_cmp(&b["m"]["views"].as_f64().unwrap_or(0.0))).unwrap(); let v = best["m"]["views"].as_f64().unwrap_or(0.0); let h = head(text(best, "text")); if v >= 20.0 && v >= 1.5 * mid && k != "story" && !h.is_empty() { one.push((v / mid.max(1.0), format!("On {name}, “{}” has the most views so far: {}. A typical one of your {} {many} has {}", flat(&h, 70), said(v), g.len(), said(mid)))); }
    } }
    for l in [&mut groups, &mut one] { l.sort_by(|a, b| b.0.total_cmp(&a.0)); } groups.into_iter().take(2).chain(one).take(3).map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_to_send() { for (t, k) in [("Want it? DM me \"BREAD\" today", "BREAD"), ("DM me the word Oven", "Oven"), ("dm me: FLOUR", "FLOUR"), ("DM me for the list", ""), ("DM me for it, or DM me YEAST", "YEAST"), ("ابعتلي كلمة «خبز» وهبعتلك", "خبز"), ("ابعتلي كلمة مخبز", "مخبز"), ("Nothing", "")] { assert_eq!(keyword(t), k, "{t}"); } }
    #[test]
    fn addresses() {
        for u in ["https://cdn.example.com/a.jpg?x=1"] { assert!(on_the_web(u)); } for u in ["http://cdn.example.com/a", "https://127.0.0.1/a", "https://[::1]/a", "https://localhost/a", "https://me@a.example/x", "https://a.example:8443/x", "file:///c:/x", ""] { assert!(!on_the_web(u), "{u}"); }
        for (ip, y) in [("8.8.8.8", true), ("2606:4700::1", true), ("127.0.0.1", false), ("10.1.2.3", false), ("192.168.1.1", false), ("172.20.0.1", false), ("169.254.1.1", false), ("100.100.1.1", false), ("0.0.0.0", false), ("::1", false), ("fe80::1", false), ("fd00::1", false), ("::ffff:192.168.1.1", false)] { assert_eq!(public(ip.parse().unwrap()), y, "{ip}"); }
    }
    #[test]
    fn answers() { assert!(posts_in("{\"edges\":[],\"pageInfo\":{}}\n{\"rateLimit\":{}}").is_ok()); for t in ["{\"edges\":[{\"node\":{\"id\":\"a", "Error: result (203,000 characters) exceeds maximum allowed tokens. Output has been saved to a file"] { assert!(posts_in(t).unwrap_err().contains("cut off")); } assert!(!posts_in("Not today").unwrap_err().contains("cut off")); assert_eq!(said(1234567.0), "1,234,567"); }
}
