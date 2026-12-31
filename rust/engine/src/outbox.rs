//! Things that go to other people: a calendar invite, a WhatsApp message. Each one waits on Your yes with exactly who gets it and what it says.
use crate::{clients::{bare, flat, list, yes}, mail::ok_to, papers::{inside, word}, settings, store::{self, load, now, text}, sys::{b36, cut, dice, es, millis, write_json, Res}, whatsapp::{digits, link, phone}};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{fs, path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex}, thread};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
fn clock(t: &str) -> String { re!(T, r"^([01]?\d|2[0-3]):([0-5]\d)$"); T.captures(t.trim()).map(|m| format!("{:0>2}:{}", &m[1], &m[2])).unwrap_or_default() }
fn day(d: &str) -> String { re!(D, r"^\d{4}-\d\d-\d\d$"); if D.is_match(d) && NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok() { d.into() } else { String::new() } }
fn moment(date: &str, time: &str) -> Option<NaiveDateTime> { NaiveDateTime::parse_from_str(&format!("{date} {time}"), "%Y-%m-%d %H:%M").ok() }
fn here(t: &NaiveDateTime) -> Option<DateTime<Local>> { Local.from_local_datetime(t).earliest() }
fn long_day(d: &str) -> String { NaiveDate::parse_from_str(d, "%Y-%m-%d").map(|d| d.format("%A, %-d %B %Y").to_string()).unwrap_or_default() }

/// The invite as Google Calendar wants it.
pub fn event(o: &Value) -> Value {
    let (date, start, end) = (text(o, "date"), text(o, "start"), text(o, "end")); let mut e = json!({ "summary": o["title"], "startTime": format!("{date}T{start}:00"), "endTime": if end > start { format!("{date}T{end}:00") } else { moment(date, start).map(|t| (t + TimeDelta::minutes(60)).format("%Y-%m-%dT%H:%M:00").to_string()).unwrap_or_default() }, "timeZone": o["zone"], "notificationLevel": "ALL" });
    let g = list(o, "guests"); if !g.is_empty() { e["attendees"] = g.iter().map(|g| json!({ "email": g["email"] })).collect(); } for (k, n) in [("place", "location"), ("notes", "description")] { if yes(&o[k]) { e[n] = o[k].clone(); } } if yes(&o["online"]) { e["addGoogleMeetUrl"] = json!(true); } e
}
/// The same as a file any calendar opens.
pub fn ics(o: &Value, id: &str) -> String {
    let e = event(o); let utc = |t: DateTime<Utc>| t.format("%Y%m%dT%H%M%SZ").to_string(); let when = |k: &str| NaiveDateTime::parse_from_str(text(&e, k), "%Y-%m-%dT%H:%M:%S").ok().and_then(|t| here(&t)).map(|t| utc(t.with_timezone(&Utc))).unwrap_or_default();
    let x = |s: &str| s.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n");
    let mut l: Vec<String> = ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Tokenling//EN", "METHOD:PUBLISH", "BEGIN:VEVENT"].map(String::from).to_vec(); l.extend([format!("UID:{id}@tokenling"), format!("DTSTAMP:{}", utc(Utc::now())), format!("DTSTART:{}", when("startTime")), format!("DTEND:{}", when("endTime")), format!("SUMMARY:{}", x(text(o, "title")))]);
    for (k, n) in [("place", "LOCATION"), ("notes", "DESCRIPTION")] { if yes(&o[k]) { l.push(format!("{n}:{}", x(text(o, k)))); } } l.extend(list(o, "guests").iter().map(|g| format!("ATTENDEE;RSVP=TRUE:mailto:{}", text(g, "email")))); l.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
    let fold = |l: &String| { let (mut out, mut s) = (String::new(), String::new()); for c in l.chars() { if s.len() + c.len_utf8() > 73 { out += &s; out += "\r\n"; s = " ".into(); } s.push(c); } out + &s + "\r\n" }; l.iter().map(fold).collect()
}
/// Is this address in there as a whole, not as a part of a longer one?
fn said(all: &str, mail: &str) -> bool {
    let w = |c: char| c.is_ascii_alphanumeric() || c == '_'; all.match_indices(mail).any(|(i, _)| { let mut after = all[i + mail.len()..].chars(); let (a, b) = (after.next(), after.next()); !all[..i].chars().next_back().is_some_and(|c| w(c) || ".+-".contains(c)) && !a.is_some_and(|c| w(c) || c == '-' || (c == '.' && b.is_some_and(w))) })
}

type Ask = Box<dyn Fn(String) -> Res<String> + Send + Sync>;
/// think: a Claude without tools. open: shows {link} or {file} on this computer. send(app, event): puts it in the calendar and gives back its link. changed only rings a bell.
pub struct Around { pub think: Ask, pub open: Box<dyn Fn(&Value) -> Res<()> + Send + Sync>, pub send: Box<dyn Fn(&str, &Value) -> Res<String> + Send + Sync>, pub changed: Box<dyn Fn() + Send + Sync> }
/// The real calendar, through the app connected to your Claude. It can add, never change or delete.
pub fn calendar(root: &Path) -> Box<dyn Fn(&str, &Value) -> Res<String> + Send + Sync> { re!(LINK, r#"https://(?:www|calendar)\.google\.com/calendar/[^\s"\\]+"#); let root = root.to_path_buf(); Box::new(move |app, want| crate::mail::once(app, "create_event", want, &root, &LINK, &["update_event", "delete_event", "respond_to_event"], "calendar")) }
pub struct In { root: PathBuf, a: Around, busy: Mutex<Vec<Value>>, one: Mutex<()> }
#[derive(Clone)]
pub struct Outbox(pub Arc<In>);

impl Outbox {
    pub fn new(root: &Path, a: Around) -> Self { Outbox(Arc::new(In { root: root.into(), a, busy: Default::default(), one: Mutex::new(()) })) }
    fn dir(&self) -> PathBuf { self.0.root.join("outbox") }
    fn file(&self, id: &str) -> Res<PathBuf> { re!(ID, r"^out-[a-z0-9-]{1,60}$"); if ID.is_match(id) { Ok(self.dir().join(format!("{id}.json"))) } else { Err("No such thing".into()) } }
    pub fn read(&self, id: &str) -> Res<Option<Value>> { Ok(load(&self.file(id)?).filter(|p| p.is_object())) }
    fn save(&self, p: &mut Value, state: &str) -> Res<()> { p["state"] = json!(state); p["updated"] = json!(now()); write_json(&self.file(text(p, "id"))?, p)?; let mut b = self.0.busy.lock().unwrap(); if let Some(x) = b.iter_mut().find(|x| x["id"] == p["id"]) { *x = p.clone(); } Ok(()) }
    pub fn all(&self) -> Vec<Value> { let mut l: Vec<String> = fs::read_dir(self.dir()).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".json").map(String::from)).collect(); l.sort(); l.iter().filter_map(|n| self.read(n).ok()?).collect() }
    pub fn waiting(&self) -> Vec<Value> { self.all().into_iter().filter(|p| p["state"] == "waiting").collect() }
    /// People you approved something for before, so their name is enough next time.
    pub fn people(&self) -> Map<String, Value> { match load(&self.0.root.join("people.json")) { Some(Value::Object(o)) => o, _ => Map::new() } }
    fn know(&self, name: &str, k: &str, v: &str) -> Res<()> { let b = bare(name); if b.is_empty() { return Ok(()); } let mut l = self.people(); let mut p = l.get(&b).filter(|p| p.is_object()).cloned().unwrap_or_else(|| json!({})); p["name"] = json!(flat(name, 60)); p[k] = json!(v); l.insert(b, p); write_json(&self.0.root.join("people.json"), &Value::Object(l)) }

    /// words: what the person said. Addresses and numbers count only if they are in there, or were approved before.
    pub fn create(&self, kind: &str, o: &Value, words: &str, from: &str, key: &str) -> Res<Option<Value>> {
        if !["invite", "message"].contains(&kind) { return Err("I can’t send that".into()); } let _one = self.0.one.lock().unwrap(); let id = format!("out-{kind}-{}", if key.is_empty() { b36(millis()) + &dice(3) } else { key.into() }); if !key.is_empty() && self.read(&id)?.is_some() { return Ok(None); }
        let mut p = json!({ "id": id, "kind": kind, "from": flat(from, 80), "words": cut(words, 20000), "notes": [], "state": "waiting" }); self.check(&mut p, o); self.ask(&mut p, "", "")?; Ok(Some(p))
    }
    fn check(&self, p: &mut Value, o: &Value) {
        re!(AT, r"\s+(?:at|et)\s+"); re!(DOT, r"\s+(?:dot|nokta)\s+"); let mut l = vec![text(p, "words").to_string()]; l.extend(list(p, "notes").iter().map(word)); let words = digits(&l.join("\n")).to_lowercase(); let aloud = AT.replace_all(&words, "@"); let all = format!("{words}\n{}", DOT.replace_all(&aloud, ".")); // an address said out loud
        let known = self.people(); let of = |name: &str, k: &str| known.get(&bare(name)).map(|p| text(p, k).to_string()).unwrap_or_default(); let s = |k: &str| if yes(&o[k]) { word(&o[k]) } else { String::new() }; let mut needs: Vec<String> = vec![];
        if p["kind"] == "message" {
            let figures: String = words.chars().filter(|c| c.is_ascii_digit()).collect(); let (name, n) = (flat(&s("to"), 60), phone(&s("phone"))); let num = if !n.is_empty() && figures.contains(&n) { n } else { of(&name, "phone") }; let t = cut(s("text").trim(), 3000);
            if t.is_empty() { needs.push("what to say".into()); } if num.is_empty() { needs.push(format!("{} number, with the country code", if name.is_empty() { "the".into() } else { format!("{name}’s") })); } p["o"] = json!({ "to": name, "phone": num, "text": t }); p["needs"] = json!(needs); return;
        }
        let guests: Vec<Value> = list(o, "guests").iter().take(25).map(|g| if g.is_string() { json!({ "name": "", "email": g }) } else { g.clone() }).map(|g| { let e = flat(&word(&g["email"]), 120).to_lowercase(); let name = word(&g["name"]); json!({ "name": flat(&name, 60), "email": if ok_to(&e) && said(&all, &e) { e } else { of(&name, "email") } }) }).filter(|g| yes(&g["name"]) || yes(&g["email"])).collect();
        let (title, date, start) = (flat(&s("title"), 120), day(&s("date")), clock(&s("start"))); if title.is_empty() { needs.push("what it’s about".into()); } if date.is_empty() { needs.push("the day".into()); } if start.is_empty() { needs.push("the time".into()); }
        for g in &guests { if !yes(&g["email"]) { needs.push(format!("{}’s email", text(g, "name"))); } } if moment(&date, &start).and_then(|t| here(&t)).is_some_and(|t| t < Local::now()) { needs.push("a time that isn’t over".into()); }
        p["o"] = json!({ "title": title, "date": date, "start": start, "end": clock(&s("end")), "zone": iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()), "guests": guests, "place": flat(&s("place"), 200), "notes": cut(s("notes").trim(), 2000), "online": o["online"] == json!(true), "calendar": flat(&s("calendar"), 60) }); p["needs"] = json!(needs);
    }
    /// {"the name you call it": "the name of the app connected to your Claude"}. The first one is used unless you say another.
    pub fn calendars(&self) -> Vec<(String, String)> { settings::read(&self.0.root).get("calendars").and_then(|c| c.as_object()).into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str().filter(|v| !v.is_empty())?.to_string()))).collect() }
    fn calendar(&self, o: &Value) -> Option<(String, String)> { let l = self.calendars(); l.iter().find(|x| bare(&x.0) == bare(text(o, "calendar"))).or(l.first()).cloned() }
    pub fn label(&self, p: &Value) -> String { let o = &p["o"]; let or = |k: &str, n: &str| if yes(&o[k]) { text(o, k).to_string() } else { n.into() }; if p["kind"] == "message" { format!("WhatsApp to {}", or("to", &if yes(&o["phone"]) { format!("+{}", text(o, "phone")) } else { "someone".into() })) } else { format!("Invite: {}", or("title", "a meeting")) } }
    fn when(&self, o: &Value) -> String { let (d, s, e) = (text(o, "date"), text(o, "start"), text(o, "end")); [long_day(d), if s.is_empty() { String::new() } else if e > s { format!("{s} to {e}") } else { format!("{s}, one hour") }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ") }
    fn ask(&self, p: &mut Value, title: &str, why: &str) -> Res<()> {
        let o = p["o"].clone(); let t = |k: &str| text(&o, k).to_string(); let some = |l: Vec<String>, by: &str| l.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(by); let iff = |b: bool, s: String| if b { s } else { String::new() };
        let l: Vec<String> = list(p, "needs").iter().map(word).collect(); let needs = iff(!l.is_empty(), format!("Still needs: {}. Press Change it and say them.", l.join(", "))); let m = p["kind"] == "message"; let cal = if m { None } else { self.calendar(&o) };
        let who = if m { match (t("to"), t("phone")) { (n, p) if n.is_empty() => if p.is_empty() { "someone".into() } else { format!("+{p}") }, (n, p) => n + &iff(!p.is_empty(), format!(" (+{p})")) } } else { list(&o, "guests").iter().map(|g| match (text(g, "name"), text(g, "email")) { (n, "") => n.to_string(), ("", e) => e.to_string(), (n, e) => format!("{n} <{e}>") }).collect::<Vec<_>>().join(", ") };
        let does = if m { "Open WhatsApp types this in the chat on your computer. You press Send there.".into() } else if let Some((n, _)) = &cal { if list(&o, "guests").is_empty() { format!("Approve puts it in your calendar ({n}).") } else { format!("Approve puts it in your calendar ({n}) and sends the invite to these guests.") } } else { "Approve opens it in your own calendar app, where you save or send it.".into() };
        let when = self.when(&o); let what = if m { format!("To: {who}\n\n{}", t("text")) } else { some(vec![iff(!when.is_empty(), format!("When: {when} ({})", t("zone"))), iff(!who.is_empty(), format!("Guests: {who}")), iff(yes(&o["place"]), format!("Where: {}", t("place"))), iff(yes(&o["online"]) && cal.is_some(), "With a Google Meet link".into()), iff(yes(&o["notes"]), format!("\n{}", t("notes")))], "\n") };
        let detail = [why.to_string(), needs.clone(), if m { flat(&t("text"), 260) } else { some(vec![when, iff(!who.is_empty(), format!("with {who}"))], ", ") }].into_iter().find(|x| !x.is_empty()).unwrap_or_default(); let more = some(vec![needs, what, iff(yes(&p["from"]), format!("From: {}", text(p, "from"))), does], "\n\n"); let title = if title.is_empty() { self.label(p) } else { title.into() };
        self.save(p, "waiting")?; let (d, n) = (self.0.root.join("approvals"), format!("{}.json", text(p, "id"))); let _ = fs::remove_file(d.join("answered").join(&n));
        write_json(&d.join("waiting").join(&n), &json!({ "id": p["id"], "kind": if m { "WhatsApp" } else { "Calendar" }, "project": "", "out": true, "needs": p["needs"], "updated": p["updated"], "title": title, "detail": detail, "yes": if m { "Open WhatsApp" } else { "Approve" }, "more": more }))?; (self.0.a.changed)(); Ok(())
    }
    pub fn answered(&self, id: &str) -> Res<()> {
        if !id.starts_with("out-") { return Ok(()); } let _one = self.0.one.lock().unwrap(); let Some(a) = load(&self.0.root.join("approvals").join("answered").join(format!("{id}.json"))).filter(|a| yes(&a["out"])) else { return Ok(()) }; let Some(mut p) = self.read(id)?.filter(|p| p["state"] == "waiting") else { return Ok(()) };
        if a["answer"] == "no" { return self.save(&mut p, "dropped"); } if a["answer"] == "change" { let mut l = list(&p, "notes").to_vec(); l.push(a["note"].clone()); p["notes"] = json!(l); self.save(&mut p, "changing")?; self.go(p); return Ok(()); }
        let mut o = p["o"].clone(); if yes(&o["phone"]) { o["phone"] = json!(format!("+{}", text(&o, "phone"))); } self.check(&mut p, &o); if !list(&p, "needs").is_empty() { return self.ask(&mut p, "", ""); } self.save(&mut p, "sending")?; self.go(p); Ok(())
    }
    fn go(&self, mut p: Value) {
        self.0.busy.lock().unwrap().push(p.clone()); (self.0.a.changed)(); let s = self.clone();
        thread::spawn(move || { let r = if p["state"] == "changing" { s.rewrite(&mut p) } else { s.finish(&mut p) }; if let Err(e) = r { if let Err(e) = s.ask(&mut p, "That didn’t work", &format!("{}. Try again, or press Change it.", flat(&e, 200))) { eprintln!("outbox: {e}"); } } s.0.busy.lock().unwrap().retain(|x| x["id"] != p["id"]); (s.0.a.changed)(); });
    }
    pub fn busy(&self) -> usize { self.0.busy.lock().unwrap().len() }
    fn rewrite(&self, p: &mut Value) -> Res<()> {
        re!(ABROAD, r"^\s*(\+|00)"); let m = p["kind"] == "message"; let r = (self.0.a.think)(format!("Below is a {} as JSON, and what the person wants changed. Answer with the whole JSON again and nothing else. Keep every field they didn’t mention. Never make up an address, a number, a day or a time. Dates are YYYY-MM-DD, times HH:MM. Now it is {}.\n\n{}\n\nChanges, the last one counts most:\n{}", if m { "WhatsApp message" } else { "calendar invite" }, Local::now().format("%A %Y-%m-%d, %H:%M"), p["o"], list(p, "notes").iter().map(|n| format!("- {}", word(n))).collect::<Vec<_>>().join("\n")))?;
        let mut o = inside(&r)?; if m && yes(&o["phone"]) { let n = word(&o["phone"]); o["phone"] = json!(if ABROAD.is_match(&digits(&n)) { n } else { format!("+{n}") }); } self.check(p, &o); self.ask(p, "", "")
    }
    fn finish(&self, p: &mut Value) -> Res<()> {
        re!(ODD, r"[^\p{L}\p{M}\p{N} -]"); let o = p["o"].clone(); let t = |k: &str| text(&o, k); if p["kind"] == "message" { (self.0.a.open)(&json!({ "link": link(t("phone"), t("text")) }))?; if yes(&o["to"]) { self.know(t("to"), "phone", t("phone"))?; } return self.save(p, "done"); }
        if let Some((_, app)) = self.calendar(&o) { match (self.0.a.send)(&app, &event(&o)) { Ok(l) => p["link"] = json!(l), Err(e) => return self.ask(p, &format!("Check your calendar: {}", t("title")), &format!("{}. It may be there already, so look before you press Approve again.", flat(&e, 160))) } }
        else { let (id, n) = (text(p, "id"), flat(&ODD.replace_all(t("title"), " "), 60)); let f = self.dir().join(format!("{} {} {}.ics", t("date"), if n.is_empty() { "invite" } else { &n }, &id[id.len() - 4..])); fs::write(&f, ics(&o, id)).map_err(es)?; (self.0.a.open)(&json!({ "file": f }))?; }
        for g in list(&o, "guests") { if yes(&g["name"]) { self.know(text(g, "name"), "email", text(g, "email"))?; } } self.save(p, "done")
    }
    /// Cut off when the app closed: nothing is sent twice by itself.
    pub fn recover(&self) { for mut p in self.all() { if p["state"] == "changing" { self.go(p); } else if p["state"] == "sending" { let n = ["title", "to"].iter().map(|k| text(&p["o"], k)).find(|x| !x.is_empty()).unwrap_or("something you approved").to_string(); let _ = self.ask(&mut p, &format!("Cut off: {n}"), "Tokenling closed while it was doing this. Look whether it is there already before you approve it again."); } } }
    pub fn hearing(&self) -> Vec<Value> { self.0.busy.lock().unwrap().iter().map(|p| { let (o, m) = (&p["o"], p["kind"] == "message"); json!({ "id": p["id"], "title": if yes(&o["title"]) { text(o, "title").to_string() } else if yes(&o["to"]) { format!("WhatsApp to {}", text(o, "to")) } else { "WhatsApp".into() }, "lane": "working", "step": if p["state"] == "changing" { "Changing it" } else if m { "Opening WhatsApp" } else { "Putting it in the calendar" } }) }).collect() }
    pub fn change(&self, id: &str, words: &str) -> Res<bool> { if !self.read(id)?.is_some_and(|p| p["state"] == "waiting") { return Ok(false); } store::answer(&self.0.root, id, "change", words)?; self.answered(id)?; Ok(true) }
}
