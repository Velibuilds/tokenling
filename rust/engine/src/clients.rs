//! Who you work for. clients\<business>\<client>\client.json holds what is known, and every approved document is filed next to it:
//! clients\<business>\<client>\<project or General>\Invoices and so on. Plain folders, nothing is ever overwritten.
use crate::{numbers::{self, cents, money, plain, sums}, store::{load, now, text}, sys::{cut, es, write_json, Res}};
use chrono::{Local, TimeZone};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{fs, path::{Component, Path, PathBuf}, sync::LazyLock, time::UNIX_EPOCH};

pub const FOLDER: [(&str, &str); 11] = [("minutes", "Minutes"), ("proposal", "Proposals"), ("quote", "Quotes"), ("agreement", "Agreements"), ("change", "Changes"), ("invoice", "Invoices"), ("receipt", "Receipts"), ("reminder", "Reminders"), ("report", "Reports"), ("handover", "Handover"), ("letter", "Letters")];

/// Only the letters and numbers, to compare names.
pub fn bare(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").unwrap());
    let s: String = s.to_lowercase().nfkc().collect();
    NOT.replace_all(&s, " ").trim().to_string()
}
pub fn flat(s: &str, n: usize) -> String { cut(&s.split_whitespace().collect::<Vec<_>>().join(" "), n) }
pub fn day_of(ms: i64) -> String { Local.timestamp_millis_opt(ms).single().unwrap_or_else(Local::now).format("%Y-%m-%d").to_string() }
pub fn today() -> String { Local::now().format("%Y-%m-%d").to_string() }
/// A name that can be a folder on every computer.
pub fn safe(s: &str, n: usize) -> String {
    static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{M}\p{N} &-]").unwrap());
    static TAKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|com\d|lpt\d)$").unwrap());
    let x = flat(&NOT.replace_all(s, " "), n).trim().to_string();
    if TAKEN.is_match(&x) { x + " client" } else { x }
}
/// Close enough to be the same one, not close enough to decide it alone.
pub fn near(a: &str, b: &str) -> bool {
    let (a, b) = (bare(a), bare(b));
    if a.is_empty() || b.is_empty() { return false; }
    let (x, y): (Vec<_>, Vec<_>) = (a.split(' ').collect(), b.split(' ').collect());
    if x.iter().all(|w| y.contains(w)) || y.iter().all(|w| x.contains(w)) { return true; }
    let (p, q): (Vec<char>, Vec<char>) = (a.replace(' ', "").chars().collect(), b.replace(' ', "").chars().collect());
    let (least, most) = (p.len().min(q.len()), p.len().max(q.len()));
    if least < 5 || most - least > 1 { return false; }
    let i = p.iter().zip(&q).take_while(|(a, b)| a == b).count();
    let j = p.iter().rev().zip(q.iter().rev()).take(least - i).take_while(|(a, b)| a == b).count();
    most - i - j <= 1
}
/// The one with that name, or the ones it could be.
pub fn pick<'a>(l: &[&'a Value], name: &str) -> (Option<&'a Value>, Vec<&'a Value>) {
    let one: Vec<_> = l.iter().copied().filter(|x| bare(text(x, "name")) == bare(name)).collect();
    match one.len() { 1 => (Some(one[0]), vec![]), 0 => (None, l.iter().copied().filter(|x| near(text(x, "name"), name)).collect()), _ => (None, one) }
}
pub fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map(|a| &a[..]).unwrap_or(&[]) }
pub fn yes(v: &Value) -> bool { match v { Value::Null => false, Value::Bool(b) => *b, Value::Number(n) => n.as_f64() != Some(0.0), Value::String(s) => !s.is_empty(), _ => true } }
/// A number the way it is written in the files: 5, not 5.0.
pub fn num(n: f64) -> Value { if n.fract() == 0.0 && n.abs() < 9e15 { json!(n as i64) } else { json!(n) } }
pub fn whole(v: &Value, k: &str) -> i64 { v[k].as_i64().or_else(|| v[k].as_f64().map(|n| n as i64)).unwrap_or(0) }
pub fn rel(from: &Path, to: &Path) -> String { to.strip_prefix(from).unwrap_or(to).to_string_lossy().into_owned() }
fn join(l: Vec<String>, by: &str) -> String { l.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(by) }
fn names(dir: &Path) -> Vec<String> { let mut l: Vec<String> = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); l.sort_by_key(|n| n.to_lowercase()); l }

/// The businesses you send documents from: documents\brands\<id>.json.
pub fn brands(root: &Path) -> Vec<Value> {
    let d = root.join("documents").join("brands");
    names(&d).iter().filter_map(|n| n.strip_suffix(".json")).filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')).map(|id| {
        let b = load(&d.join(format!("{id}.json"))).unwrap_or(Value::Null); let n = text(&b, "name");
        json!({ "id": id, "name": if n.is_empty() { id } else { n }, "legal": text(&b, "legal") })
    }).collect()
}

#[derive(Clone)]
pub struct Clients { pub root: PathBuf }
impl Clients {
    pub fn new(root: &Path) -> Self { Clients { root: root.into() } }
    pub fn dir(&self) -> PathBuf { self.root.join("clients") }
    pub fn brands(&self) -> Vec<Value> { brands(&self.root) }
    /// The folder that is there, however its name is written.
    fn sub(&self, at: &Path, name: &str) -> PathBuf { at.join(names(at).into_iter().find(|x| bare(x) == bare(name)).unwrap_or_else(|| name.into())) }
    pub fn home(&self, b: &str) -> PathBuf {
        let l = self.brands(); let x = l.iter().find(|y| text(y, "id") == b).unwrap_or(&Value::Null);
        let n = [text(x, "legal"), text(x, "name"), b].into_iter().find(|s| !s.is_empty()).unwrap_or(""); let n = safe(n, 40);
        self.sub(&self.dir(), if n.is_empty() { "Documents" } else { &n })
    }
    pub fn all(&self) -> Res<Vec<Value>> {
        let mut out = vec![];
        for b in self.brands() {
            let h = self.home(text(&b, "id"));
            for n in names(&h) {
                let f = h.join(&n).join("client.json"); if !f.exists() { continue; }
                let c = load(&f).filter(|c| yes(&c["name"])).ok_or_else(|| format!("This can’t be read: {}", f.display()))?;
                let mut o = json!({ "projects": [], "docs": [], "payments": [] });
                for (k, v) in c.as_object().into_iter().flatten() { o[k] = v.clone(); }
                o["business"] = b["id"].clone(); o["at"] = json!(h.join(&n).to_string_lossy()); out.push(o);
            }
        }
        Ok(out)
    }
    pub fn save(&self, c: &Value) -> Res<()> {
        let mut o = c.clone(); let m = o.as_object_mut().ok_or("Not a client")?; m.shift_remove("at"); m.insert("updated".into(), json!(now()));
        write_json(&Path::new(text(c, "at")).join("client.json"), &o)
    }
    pub fn matching(&self, name: &str, business: &str) -> Res<(Option<Value>, Vec<Value>)> {
        let all = self.all()?; let l: Vec<_> = all.iter().filter(|c| business.is_empty() || text(c, "business") == business).collect();
        let (one, like) = pick(&l, name); Ok((one.cloned(), like.into_iter().cloned().collect()))
    }
    /// By its name, or by the person there.
    pub fn find(&self, name: &str) -> Res<Value> {
        let all = self.all()?; let l: Vec<_> = all.iter().collect(); let (one, mut s) = pick(&l, name); if let Some(c) = one { return Ok(c.clone()); }
        for c in &all { if !bare(text(c, "contact")).is_empty() && near(text(c, "contact"), name) && !s.iter().any(|x| std::ptr::eq(*x, c)) { s.push(c); } }
        match s.len() {
            1 => Ok(s[0].clone()),
            0 => { let n = flat(name, 60); Err(format!("There is no client called {} yet", if n.is_empty() { "that" } else { &n })) }
            _ => Err(format!("Which one: {}?", s.iter().map(|c| text(c, "name")).collect::<Vec<_>>().join(" or "))),
        }
    }
    pub fn ensure(&self, business: &str, name: &str) -> Res<Value> {
        if let Some(c) = self.all()?.into_iter().find(|c| text(c, "business") == business && bare(text(c, "name")) == bare(name)) { return Ok(c); }
        let mut f = safe(name, 60); if f.is_empty() { f = "Client".into(); } if bare(&f) == "general" { f += " client"; }
        let h = self.home(business); let (mut at, mut i) = (h.join(&f), 2);
        while at.join("client.json").exists() { at = h.join(format!("{f} {i}")); i += 1; }
        let c = json!({ "name": flat(name, 80), "business": business, "contact": "", "email": "", "address": "", "lang": "", "currency": "", "projects": [], "docs": [], "payments": [], "at": at.to_string_lossy() });
        self.save(&c)?; Ok(c)
    }
    /// The place of a project in the client's list. It is added when it isn't there.
    pub fn project(&self, c: &mut Value, name: &str) -> Option<usize> {
        if let Some(i) = list(c, "projects").iter().position(|x| bare(text(x, "name")) == bare(name)) { return Some(i); }
        if bare(name).is_empty() { return None; }
        let l = c["projects"].as_array_mut()?; l.push(json!({ "name": flat(name, 80), "since": today() })); Some(l.len() - 1)
    }
    /// The folder for one kind of document. No client: General of that business.
    pub fn place(&self, w: &Value, kind: &str) -> Res<PathBuf> {
        let (b, client, project) = (text(w, "business"), text(w, "client"), text(w, "project")); let f = FOLDER.iter().find(|x| x.0 == kind).map_or("Other", |x| x.1);
        if client.is_empty() { return Ok(self.sub(&self.home(b), "General").join(f)); }
        let or = |s: String, none: &str| if s.is_empty() { none.to_string() } else { s };
        let at = match self.all()?.iter().find(|x| text(x, "business") == b && bare(text(x, "name")) == bare(client)) { Some(c) => PathBuf::from(text(c, "at")), None => self.sub(&self.home(b), &or(safe(client, 60), "Client")) };
        Ok(self.sub(&at, &or(safe(project, 60), "General")).join(f))
    }
    /// An approved document goes on the client's record, and what it says about them is kept for the next one.
    pub fn record(&self, p: &Value, d: &Value) -> Res<Option<Value>> {
        let w = &p["where"]; if text(w, "client").is_empty() { return Ok(None); }
        let mut c = self.ensure(text(w, "business"), text(w, "client"))?; let project = text(w, "project"); if !project.is_empty() { self.project(&mut c, project); }
        for k in ["contact", "email", "address"] { let v = flat(text(&d["client"], k), 200); if !v.is_empty() { c[k] = json!(v); } }
        for k in ["lang", "currency", "law"] { if yes(&d[k]) { c[k] = d[k].clone(); } }
        if d["tax"].is_number() { c["tax"] = d["tax"].clone(); }
        let (id, kind, cur) = (text(p, "id"), text(p, "kind"), text(d, "currency"));
        let mut r = list(&c, "docs").iter().find(|y| text(y, "id") == id).cloned().unwrap_or_else(|| json!({}));
        let title = if yes(&d["title"]) { text(d, "title") } else { text(d, "project") };
        let mut set = |k: &str, v: Value| { r[k] = v; };
        set("id", json!(id)); set("kind", json!(kind)); set("number", json!(text(d, "number"))); set("title", json!(flat(title, 90))); set("project", json!(project)); set("date", d["date"].clone()); set("file", json!(rel(Path::new(text(&c, "at")), Path::new(text(p, "file")))));
        if !cur.is_empty() { set("currency", json!(cur)); if d["items"].is_array() { let s = sums(d)?; set("net", s["net"].clone()); set("total", s["total"].clone()); } }
        if kind == "invoice" { set("due", json!(if yes(&d["due"]) { text(d, "due") } else { text(p, "due") })); }
        if kind == "change" { set("net", json!(cents(&d["adds"], cur)?)); }
        if yes(&d["invoice"]) { set("invoice", d["invoice"].clone()); }
        let l = c["docs"].as_array_mut().ok_or("The documents can’t be read")?; l.retain(|y| text(y, "id") != id); l.push(r); self.save(&c)?; Ok(Some(c))
    }
    pub fn forget(&self, id: &str) -> Res<()> { for mut c in self.all()? { if list(&c, "docs").iter().any(|d| text(d, "id") == id) { if let Some(l) = c["docs"].as_array_mut() { l.retain(|d| text(d, "id") != id); } self.save(&c)?; } } Ok(()) }
    /// The numbers already in use at that business, also from before Tokenling counted.
    fn used(&self, b: &str) -> Res<Vec<String>> { Ok(self.all()?.iter().filter(|c| text(c, "business") == b).flat_map(|c| list(c, "docs").iter().map(|d| text(d, "number").to_string())).filter(|n| !n.is_empty()).collect()) }
    pub fn take(&self, b: &str, kind: &str, date: &str, id: &str) -> Res<String> { numbers::take(&self.home(b), &self.used(b)?, kind, date, id) }
    pub fn claim(&self, b: &str, no: &str, id: &str) -> Res<()> { numbers::claim(&self.home(b), no, id) }
    /// Every invoice with what came in for it. The state is worked out from the payments and the day, never typed in.
    pub fn invoices(&self, c: &Value, day: &str) -> Vec<Value> {
        list(c, "docs").iter().filter(|d| text(d, "kind") == "invoice").map(|d| {
            let got: i64 = list(c, "payments").iter().filter(|p| p["invoice"] == d["number"]).map(|p| whole(p, "amount")).sum(); let left = whole(d, "total") - got; let due = text(d, "due");
            let mut o = d.clone(); o["got"] = json!(got); o["left"] = json!(left); o["state"] = json!(if left <= 0 { "paid" } else if !due.is_empty() && due < day { "overdue" } else if got != 0 { "part paid" } else { "open" }); o
        }).collect()
    }
    /// Every file in the client folders, newest first, with what is on record about it. Files you put there yourself are in it too.
    pub fn files(&self) -> Res<Vec<Value>> {
        static SKIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(client|numbers)\.json(\.new)?$| email\.(html|txt)$|^(?i:~\$|\.|desktop\.ini$|thumbs\.db$)").unwrap());
        static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}-\d\d-\d\d) ").unwrap());
        fn walk(d: &Path, parts: &[String], out: &mut Vec<(PathBuf, Vec<String>)>) {
            let mut l: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().collect(); l.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
            for e in l { let Ok(t) = e.file_type() else { continue }; if t.is_dir() { if parts.len() < 6 { let mut p = parts.to_vec(); p.push(e.file_name().to_string_lossy().into_owned()); walk(&e.path(), &p, out); } } else if t.is_file() { out.push((e.path(), parts.to_vec())); } }
        }
        let (all, day, top, mut out) = (self.all()?, today(), self.dir(), vec![]);
        for b in self.brands() {
            let (bid, h) = (text(&b, "id"), self.home(text(&b, "id"))); let mut l = vec![]; walk(&h, &[], &mut l);
            for (f, parts) in l {
                let name = f.file_name().unwrap_or_default().to_string_lossy().into_owned(); if SKIP.is_match(&name) { continue; }
                let Some(at) = fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|t| t.as_millis() as i64) else { continue };
                let c = all.iter().find(|x| text(x, "business") == bid && f.starts_with(text(x, "at"))); let none = Value::Null;
                let r = c.and_then(|c| list(c, "docs").iter().find(|x| !text(x, "file").is_empty() && Path::new(text(c, "at")).join(text(x, "file")) == f)).unwrap_or(&none);
                let inv = c.filter(|_| text(r, "kind") == "invoice").and_then(|c| self.invoices(c, &day).into_iter().find(|x| x["id"] == r["id"]));
                let rest: Vec<String> = match c { Some(c) => f.parent().and_then(|d| d.strip_prefix(text(c, "at")).ok()).map(|d| d.components().map(|x| x.as_os_str().to_string_lossy().into_owned()).collect()).unwrap_or_default(), None => parts.iter().skip(1).cloned().collect() };
                let or = |k: &str, v: String| if yes(&r[k]) { text(r, k).to_string() } else { v }; let when = DAY.captures(&name).map(|m| m[1].to_string());
                let stem = match name.rfind('.') { Some(i) if i + 1 < name.len() => &name[..i], _ => &name[..] }; let last = parts.last().map(|s| s.to_lowercase()).unwrap_or_default();
                let mail = name.to_lowercase().ends_with(".pdf") && ["html", "txt"].iter().any(|x| f.with_file_name(format!("{} email.{x}", &name[..name.len() - 4])).exists());
                out.push(json!({ "file": rel(&top, &f), "name": name, "business": bid, "from": b["name"], "client": c.map_or("", |c| text(c, "name")), "project": or("project", if rest.len() > 1 && !rest[0].eq_ignore_ascii_case("general") { rest[0].clone() } else { String::new() }),
                    "kind": or("kind", FOLDER.iter().find(|x| x.1.to_lowercase() == last).map_or("other", |x| x.0).into()), "number": or("number", String::new()), "title": or("title", DAY.replace(stem, "").into_owned()), "date": or("date", when.unwrap_or_else(|| day_of(at))), "at": at,
                    "amount": if yes(&r["total"]) && yes(&r["currency"]) { money(whole(r, "total"), text(r, "currency")) } else { String::new() }, "state": match &inv { Some(i) => text(i, "state"), None if yes(&r["accepted"]) => "accepted", _ => "" }, "email": mail }));
            }
        }
        out.sort_by(|x, y| text(y, "date").cmp(text(x, "date")).then(whole(y, "at").cmp(&whole(x, "at")))); out.truncate(3000); Ok(out)
    }
    /// A file from that list, and nothing outside the client folders.
    pub fn path(&self, r: &str) -> Res<PathBuf> {
        let base = fs::canonicalize(self.dir()).map_err(es)?; let real = fs::canonicalize(self.dir().join(r)).map_err(|_| "That file isn’t there any more")?;
        if real == base || !real.starts_with(&base) || !real.is_file() { return Err("That isn’t one of the client files".into()); }
        // Windows writes a found path as \\?\C:\..., which other programs don't take.
        let mut p = real.components(); if let Some(Component::Prefix(x)) = p.next() { if let std::path::Prefix::VerbatimDisk(l) = x.kind() { return Ok(PathBuf::from(format!("{}:", l as char)).join(p.as_path())); } } Ok(real)
    }
    /// One amount per currency. They are never added together.
    pub fn open(&self, c: &Value, project: Option<&str>) -> Vec<String> {
        let mut m = Map::new(); for i in self.invoices(c, &today()) { let left = whole(&i, "left"); if left > 0 && project.is_none_or(|p| text(&i, "project") == p) { add(&mut m, text(&i, "currency"), left); } }
        m.iter().map(|(k, v)| money(v.as_i64().unwrap_or(0), k)).collect()
    }
    pub fn agreed(&self, c: &Value, project: &str) -> Vec<(String, i64)> {
        let mut m = Map::new(); for d in list(c, "docs") { if yes(&d["accepted"]) && text(d, "project") == project && whole(d, "net") != 0 { add(&mut m, text(d, "currency"), whole(d, "net")); } }
        m.into_iter().map(|(k, v)| (k, v.as_i64().unwrap_or(0))).collect()
    }
    /// What a writer may use as fact, in words.
    pub fn known(&self, c: &Value) -> String {
        let inv = self.invoices(c, &today()); let has = |k: &str, w: &str| { let v = text(c, k); if v.is_empty() { String::new() } else { format!("{w} {v}") } };
        let row = |d: &Value| { let cur = text(d, "currency"); format!("{} {}, {}{}{}", text(d, "kind"), if yes(&d["number"]) { text(d, "number") } else { text(d, "title") }, text(d, "date"), if d["net"].is_number() && !cur.is_empty() { format!(", {} {cur} before tax", plain(whole(d, "net"), cur)) } else { String::new() }, if yes(&d["accepted"]) { format!(", accepted on {}", text(d, "accepted")) } else { String::new() }) };
        let or = |s: String| if s.is_empty() { "nothing yet".to_string() } else { s };
        let first = or(join(vec![has("contact", "contact"), has("email", "email"), has("address", "address"), has("currency", "currency"), if c["tax"].is_number() { format!("tax rate {}", c["tax"].as_f64().unwrap_or(0.0)) } else { String::new() }, has("law", "law of")], "; "));
        let mut s = format!("On record about the client {}: {first}.", text(c, "name"));
        for p in list(c, "projects") {
            let n = text(p, "name"); let mut l: Vec<String> = list(c, "docs").iter().filter(|d| text(d, "project") == n && ["proposal", "quote", "agreement", "change"].contains(&text(d, "kind"))).map(row).collect();
            l.extend(self.agreed(c, n).iter().map(|(k, v)| format!("agreed price so far {} {k} before tax", plain(*v, k))));
            l.extend(inv.iter().filter(|i| text(i, "project") == n).map(|i| { let k = text(i, "currency"); format!("invoice {}, {} {k} with tax, due {}, {}", text(i, "number"), plain(whole(i, "total"), k), text(i, "due"), text(i, "state")) }));
            s += &format!("\nProject {n}: {}", or(l.join("; ")));
        }
        s
    }
}
fn add(m: &mut Map<String, Value>, k: &str, n: i64) { let v = m.get(k).and_then(|v| v.as_i64()).unwrap_or(0) + n; m.insert(k.into(), json!(v)); }
static BOOKS: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Held while a client's record is read, changed and written, so two changes at once can't lose one.
pub fn books() -> std::sync::MutexGuard<'static, ()> { BOOKS.lock().unwrap_or_else(|e| e.into_inner()) }
