//! What comes after what. Plain rules, no AI decides here: they accepted, so an agreement; it is live, so a handover and the final invoice.
//! Everything it prepares waits on Your yes. look() can run as often as you like: each step is made once and never again.
use crate::{clients::{bare, books, day_of, flat, list, num, pick, whole, yes, Clients, FOLDER}, numbers::{cents, money, plain}, papers::{amounts, arr, number, word, Papers}, store::{load, text}, sys::{b36, dice, millis, Res}};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex}, thread, time::Duration};

type Texts = [(&'static str, &'static str); 14];
const EN: Texts = [("hi", "Hi {who},"), ("bill", "Invoice {number}: {project}"), ("dep", "Deposit, {p}%"), ("fin", "Final payment"), ("of", "{project}, {offer}"), ("dep1", "Thank you for saying yes. The invoice for the first payment is attached. Once it’s paid, we start."), ("fin1", "Your project is live. The final invoice for {project} is attached."), ("fin2", "It was good working with you."), ("rec", "Receipt {number}"), ("rec1", "Your payment for invoice {invoice} arrived, thank you. The receipt is attached."), ("late", "Reminder: invoice {invoice}"), ("late1", "We haven’t received the payment for invoice {invoice} yet. It was due on {due}. Could you take a look?"), ("late2", "If you’ve already sent it, thank you, and please ignore this. If something is holding it up, just reply and we’ll sort it out."), ("", "")];
const AR: Texts = [("hi", "مرحبًا {who}،"), ("bill", "الفاتورة {number}: {project}"), ("dep", "الدفعة الأولى، {p}%"), ("fin", "الدفعة الأخيرة"), ("of", "{project}، {offer}"), ("dep1", "شكرًا على موافقتكم. تجدون فاتورة الدفعة الأولى في المرفق، ونبدأ العمل بعد السداد."), ("fin1", "مشروعكم منشور الآن. تجدون الفاتورة الأخيرة لمشروع {project} في المرفق."), ("fin2", "سعدنا بالعمل معكم."), ("rec", "الإيصال {number}"), ("rec1", "وصلتنا دفعة الفاتورة {invoice}، شكرًا لكم. تجدون الإيصال في المرفق."), ("late", "تذكير: الفاتورة {invoice}"), ("late1", "لم تصلنا بعد دفعة الفاتورة {invoice}، وكان موعدها {due}. هل يمكنكم مراجعتها؟"), ("late2", "إذا أرسلتم المبلغ فشكرًا لكم، ولا داعي للرد. وإذا كان هناك ما يؤخره فراسلونا لنجد حلًا معًا."), ("", "")];
const TR: Texts = [("hi", "Merhaba {who},"), ("bill", "{number} numaralı fatura: {project}"), ("dep", "Ön ödeme, %{p}"), ("fin", "Son ödeme"), ("of", "{project}, {offer}"), ("dep1", "Onayınız için teşekkür ederiz. İlk ödemenin faturası ekte. Ödeme gelince başlıyoruz."), ("fin1", "Projeniz yayında. {project} için son fatura ekte."), ("fin2", "Sizinle çalışmak güzeldi."), ("rec", "{number} numaralı makbuz"), ("rec1", "{invoice} numaralı faturanın ödemesi bize ulaştı, teşekkür ederiz. Makbuz ekte."), ("late", "Hatırlatma: {invoice} numaralı fatura"), ("late1", "{invoice} numaralı faturanın ödemesi henüz bize ulaşmadı. Son ödeme tarihi {due} idi. Kontrol edebilir misiniz?"), ("late2", "Ödemeyi yaptıysanız teşekkürler, bu mesajı dikkate almayın. Bir sorun varsa bize yazın, birlikte çözelim."), ("", "")];
fn w(lang: &str, k: &str) -> &'static str { match lang { "ar" => AR, "tr" => TR, _ => EN }.iter().find(|x| x.0 == k).map_or("", |x| x.1) }
fn put(s: &str, o: &Value) -> String { let mut s = s.to_string(); for (k, v) in o.as_object().into_iter().flatten() { s = s.replace(&format!("{{{k}}}"), &word(v)); } s }
fn paid_by(how: &str, lang: &str) -> String { match (&bare(how)[..], lang) { ("banktransfer", "ar") => "تحويل بنكي", ("banktransfer", "tr") => "Banka havalesi", ("cash", "ar") => "نقدًا", ("cash", "tr") => "Nakit", ("card", "ar") => "بطاقة", ("card", "tr") => "Kart", _ => how }.into() }
/// 2027-01-05 the way people write it: 5 January 2027.
pub fn day(d: &str, lang: &str) -> String {
    const M: [[&str; 12]; 3] = [["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"], ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"], ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"]];
    use chrono::Datelike; match chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d") { Ok(t) => format!("{} {} {}", t.day(), M[match lang { "ar" => 1, "tr" => 2, _ => 0 }][t.month0() as usize], t.year()), Err(_) => d.into() }
}
fn h(a: &[&str]) -> String { use sha1::{Digest, Sha1}; Sha1::digest(a.join("|").as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_string() }
/// Reminders for one invoice: the first when it is late, the next ones a week after you sent the last. After a No it stays quiet.
const MOST: usize = 4;
fn late(id: &str, n: usize) -> String { if n == 0 { h(&["late", id]) } else { h(&["late", id, &n.to_string()]) } }
/// How much is due before the start, from the agreed payment terms: "50% before we start". No such line, no deposit invoice.
pub fn deposit(terms: &[String]) -> f64 {
    static WHEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)before|start|deposit|up ?front|sign|once|önce|baş|peşin|ön ?ödeme|قبل|البدء|مقدم|بداية").unwrap()); static N: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([0-9]+(?:[.,][0-9]+)?)\s*[%٪]|[%٪]\s*([0-9]+(?:[.,][0-9]+)?)").unwrap());
    let n = terms.iter().find(|x| x.bytes().any(|b| b.is_ascii_digit()) && x.contains(['%', '٪']) && WHEN.is_match(x)).and_then(|l| N.captures(l)).and_then(|m| m.get(1).or(m.get(2)).map(|x| x.as_str().replace(',', "."))).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0); if n > 0.0 && n <= 100.0 { n } else { 0.0 }
}
fn refs(l: &[Value]) -> Vec<&Value> { l.iter().collect() }
fn mine(t: &Value, c: &Value, p: &str) -> bool { let l = &t["from"]["link"]; yes(l) && l["client"] == c["name"] && l["business"] == c["business"] && text(l, "project") == p }

type Give<T> = Box<dyn Fn() -> T + Send + Sync>;
/// What the steps need to know. tasks: every job. ask: a question on Your yes. codes: projects that agents can work in.
pub struct Around { pub tasks: Give<Vec<Value>>, pub ask: Box<dyn Fn(&Value) + Send + Sync>, pub codes: Give<Vec<Value>>, /** Only rings a bell. */ pub changed: Give<()>, pub now: Give<i64> }
pub struct In { root: PathBuf, papers: Papers, clients: Clients, a: Around, error: Mutex<String>, seen: Mutex<Option<(u64, Value)>> }
#[derive(Clone)]
pub struct Flow(pub Arc<In>);

impl Flow {
    pub fn new(root: &Path, papers: Papers, a: Around) -> Self { Flow(Arc::new(In { root: root.into(), clients: papers.clients().clone(), papers, a, error: Default::default(), seen: Default::default() })) }
    fn c(&self) -> &Clients { &self.0.clients }
    fn today(&self) -> String { day_of((self.0.a.now)()) }
    pub fn start(&self) { let s = Arc::downgrade(&self.0); thread::spawn(move || while let Some(i) = s.upgrade() { Flow(i).safely(); thread::sleep(Duration::from_secs(30 * 60)); }); }
    pub fn safely(&self) { { let _one = books(); self.quietly(); } self.rang(); }
    fn quietly(&self) { let e = self.look().err().unwrap_or_default(); if !e.is_empty() { eprintln!("clients: {e}"); } *self.0.error.lock().unwrap() = e; }
    fn rang(&self) { *self.0.seen.lock().unwrap() = None; (self.0.a.changed)(); }
    /// One change to a client's record at a time, and what follows from it. An answer with words in it is a no, with the reason.
    fn told(&self, f: impl FnOnce() -> Res<String>) -> Res<String> { let r = { let _one = books(); let r = f(); if matches!(&r, Ok(s) if s.is_empty()) { self.quietly(); } r }; self.rang(); r }

    // ---- what you tell Claude
    /// Every offer of that client, and the ones you could mean.
    pub fn offer_of(&self, o: &Value) -> Res<(Value, Vec<Value>, Vec<Value>)> {
        let c = self.c().find(&word(&o["client"]))?; let l: Vec<Value> = list(&c, "docs").iter().filter(|d| ["proposal", "quote", "change"].contains(&text(d, "kind"))).cloned().collect(); let open: Vec<Value> = l.iter().filter(|d| !yes(&d["accepted"])).cloned().collect(); let (no, pr) = (word(&o["number"]), word(&o["project"]));
        let hit: Vec<Value> = if !no.is_empty() { l.iter().filter(|d| bare(text(d, "number")) == bare(&no)).cloned().collect() } else if !pr.is_empty() { open.iter().filter(|d| bare(text(d, "project")) == bare(&pr) || bare(text(d, "title")) == bare(&pr)).cloned().collect() } else { open.clone() }; let hit = if !hit.is_empty() { hit } else if !no.is_empty() { vec![] } else { open }; Ok((c, l, hit))
    }
    pub fn accepted(&self, o: &Value) -> Res<String> { self.told(|| {
        let (mut c, l, hit) = self.offer_of(o)?; let n = text(&c, "name").to_string();
        if hit.is_empty() { return Ok(if l.iter().any(|d| yes(&d["accepted"])) { format!("Everything for {n} is already accepted.") } else { format!("There is no approved proposal, quote or change for {n} yet.") }); }
        if hit.len() > 1 { return Ok(format!("{n} has more than one open: {}. Say which one.", hit.iter().map(|d| format!("{} ({})", text(d, "number"), if yes(&d["title"]) { text(d, "title") } else { text(d, "kind") })).collect::<Vec<_>>().join(", "))); }
        let mut d = hit[0].clone(); if yes(&d["accepted"]) { return Ok(format!("{} was already accepted on {}.", text(&d, "number"), text(&d, "accepted"))); }
        d["accepted"] = json!(self.today()); if let Some(m) = d.as_object_mut() { m.shift_remove("declined"); } if !yes(&d["project"]) { d["project"] = if yes(&d["title"]) { d["title"].clone() } else { d["number"].clone() }; }
        let i = self.c().project(&mut c, text(&d, "project")).ok_or("That offer has no project")?; d["project"] = c["projects"][i]["name"].clone(); if let Some(p) = c["projects"][i].as_object_mut() { p.shift_remove("finished"); }
        for x in c["docs"].as_array_mut().into_iter().flatten() { if x["id"] == d["id"] { *x = d.clone(); } } self.c().save(&c)?; Ok(String::new())
    }) }
    /// They said no to an offer. It stays on record, and they can still say yes later.
    pub fn declined(&self, o: &Value) -> Res<String> { self.told(|| {
        let (mut c, _, hit) = self.offer_of(o)?; let n = text(&c, "name").to_string(); let hit: Vec<Value> = hit.into_iter().filter(|d| !yes(&d["declined"])).collect(); if hit.iter().any(|d| yes(&d["accepted"])) { return Ok(format!("{} is accepted. Take that back first.", text(&hit[0], "number"))); }
        if hit.is_empty() { return Ok(format!("There is no open proposal or quote for {n}.")); } if hit.len() > 1 { return Ok(format!("{n} has more than one open: {}. Say which one.", hit.iter().map(|d| text(d, "number")).collect::<Vec<_>>().join(", "))); }
        for x in c["docs"].as_array_mut().into_iter().flatten() { if x["id"] == hit[0]["id"] { x["declined"] = json!(self.today()); } } self.c().save(&c)?; Ok(String::new())
    }) }
    /// Accepted by mistake. What was prepared because of it and still waits for your yes goes away again. What you already approved stays.
    pub fn unaccept(&self, o: &Value) -> Res<String> { self.told(|| {
        let mut c = self.c().find(&word(&o["client"]))?; let (no, pr) = (word(&o["number"]), word(&o["project"])); let l: Vec<Value> = list(&c, "docs").iter().filter(|d| yes(&d["accepted"]) && (no.is_empty() || bare(text(d, "number")) == bare(&no)) && (pr.is_empty() || bare(text(d, "project")) == bare(&pr))).cloned().collect();
        if l.is_empty() { return Ok(format!("Nothing for {} is accepted there.", text(&c, "name"))); } if l.len() > 1 { return Ok(format!("More than one is accepted: {}. Say which one.", l.iter().map(|d| text(d, "number")).collect::<Vec<_>>().join(", "))); } let id = text(&l[0], "id"); let p = &self.0.papers;
        let made = [format!("paper-agreement-{}", h(&["agree", id])), format!("paper-invoice-{}", h(&["dep", id]))]; for x in &made { if let Some(d) = p.read(x)? { match text(&d, "state") { "writing" | "finishing" => return Ok("Something for it is being written right now. Try again in a moment.".into()), "ready" => return Ok(format!("You already approved the {} for it, so it stays accepted.", text(&d, "kind"))), _ => {} } } }
        let start = format!("ask-job-{}-", h(&[id])); if (self.0.a.tasks)().iter().any(|t| mine(t, &c, text(&l[0], "project")) && text(t, "stage") != "stopped") { return Ok("Agents already work on it. Stop those jobs first.".into()); }
        for x in &made { p.withdraw(x); p.once_more(x); } let w = self.0.root.join("approvals").join("waiting"); for e in std::fs::read_dir(&w).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with(&start) { let _ = std::fs::remove_file(e.path()); } }
        for x in c["docs"].as_array_mut().into_iter().flatten() { if x["id"] == l[0]["id"] { if let Some(m) = x.as_object_mut() { m.shift_remove("accepted"); m.shift_remove("asked"); } } } self.c().save(&c)?; Ok(String::new())
    }) }
    /// The documents you said no to for this project, made once more.
    pub fn again(&self, o: &Value) -> Res<String> { self.told(|| {
        let c = self.c().find(&word(&o["client"]))?; let kind = word(&o["kind"]); let l: Vec<Value> = self.0.papers.refused(&c["business"], &c["name"], &word(&o["project"])).into_iter().filter(|p| kind.is_empty() || p["kind"] == kind).collect(); if l.is_empty() { return Ok("There is nothing you said no to there.".into()); } for p in &l { self.0.papers.once_more(text(p, "id")); } Ok(String::new())
    }) }
    pub fn finished(&self, o: &Value) -> Res<String> { self.told(|| {
        let mut c = self.c().find(&word(&o["client"]))?; let l: Vec<Value> = list(&c, "projects").iter().filter(|p| list(&c, "docs").iter().any(|d| yes(&d["accepted"]) && d["project"] == p["name"]) && !yes(&p["finished"])).cloned().collect(); let v = refs(&l);
        let (one, like) = if yes(&o["project"]) { pick(&v, &word(&o["project"])) } else { ((l.len() == 1).then(|| &l[0]), v.clone()) }; let Some(p) = one else { return Ok(if like.is_empty() { format!("{} has no accepted project that is still open.", text(&c, "name")) } else { format!("Which one: {}?", like.iter().map(|p| text(p, "name")).collect::<Vec<_>>().join(" or ")) }) };
        let n = p["name"].clone(); for x in c["projects"].as_array_mut().into_iter().flatten() { if x["name"] == n { x["finished"] = json!(self.today()); } } self.c().save(&c)?; Ok(String::new())
    }) }
    /// They paid. Without an amount it is all that is left. said: your own words, an amount counts only if it is in there.
    pub fn paid(&self, o: &Value, said: &str) -> Res<String> { self.told(|| {
        static DAY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d\d-\d\d$").unwrap());
        let mut c = self.c().find(&word(&o["client"]))?; let (n, inv, now) = (text(&c, "name").to_string(), word(&o["invoice"]), self.today()); let l: Vec<Value> = self.c().invoices(&c, &now).into_iter().filter(|i| whole(i, "left") > 0 && (inv.is_empty() || bare(text(i, "number")) == bare(&inv))).collect(); let left = |i: &Value| money(whole(i, "left"), text(i, "currency"));
        if l.is_empty() { return Ok(format!("{n} has no open invoice{}.", if inv.is_empty() { inv } else { format!(" {}", flat(&inv, 30)) })); } if l.len() > 1 { return Ok(format!("Which invoice: {}?", l.iter().map(|i| format!("{} ({})", text(i, "number"), left(i))).collect::<Vec<_>>().join(" or "))); }
        let i = &l[0]; let (cur, all) = (text(i, "currency"), whole(i, "left")); let n = if yes(&o["amount"]) { let n = cents(&o["amount"], cur).unwrap_or(0); if n <= 0 || !number(&o["amount"]).is_some_and(|x| amounts(said).contains(&x)) { return Ok("Say the amount once more.".into()); } n } else { all }; if n > all { return Ok(format!("That is more than what is left on {}, which is {}.", text(i, "number"), left(i))); }
        let d = text(o, "date"); let pay = json!({ "id": format!("pay-{}{}", b36((self.0.a.now)() as u64), dice(4)), "invoice": i["number"], "amount": n, "currency": cur, "date": if DAY.is_match(d) && d <= &now[..] { d } else { &now }, "method": flat(&word(&o["method"]), 60) });
        c["payments"].as_array_mut().ok_or("The payments can’t be read")?.push(pay); self.c().save(&c)?; if n == all { for k in 0..MOST { self.0.papers.withdraw(&format!("paper-reminder-{}", late(text(i, "id"), k))); } } Ok(String::new())
    }) }
    /// How to reach them. Only what you said yourself goes on record.
    pub fn about(&self, o: &Value, said: &str) -> Res<String> { self.told(|| {
        let (mut c, s, mut n) = (self.c().find(&word(&o["client"]))?, said.to_lowercase(), 0); for k in ["contact", "email", "address", "currency", "law"] { let v = flat(&word(&o[k]), 200); if !v.is_empty() && (k == "currency" || s.contains(&v.to_lowercase())) { c[k] = json!(if k == "currency" { v.to_uppercase().chars().take(3).collect() } else { v }); n += 1; } }
        if n == 0 { return Ok("Say it once more, with the exact words.".into()); } self.c().save(&c)?; Ok(String::new())
    }) }
    /// The folder you mean: a client, one of its projects, or one kind of document in it. The closest one that exists.
    pub fn place(&self, o: &Value) -> Res<PathBuf> {
        if flat(&word(&o["client"]), 80).is_empty() { return Ok(self.c().dir()); } let c = self.c().find(&word(&o["client"]))?; let (ps, what, at) = (list(&c, "projects"), bare(&word(&o["what"])), PathBuf::from(text(&c, "at"))); let p = if yes(&o["project"]) { pick(&refs(ps), &word(&o["project"])).0 } else if ps.len() == 1 { Some(&ps[0]) } else { None };
        let kind = FOLDER.iter().find(|(k, f)| bare(k) == what || bare(f) == what); let spot = json!({ "business": c["business"], "client": c["name"], "project": p.map_or("", |p| text(p, "name")) });
        let l = match (kind, p) { (Some(k), _) => self.c().place(&spot, k.0)?, (None, Some(_)) => self.c().place(&spot, "letter")?.parent().map(Path::to_path_buf).unwrap_or_default(), _ => at.clone() }; Ok(l.ancestors().take_while(|d| d.starts_with(&at)).find(|d| d.exists()).map(Path::to_path_buf).unwrap_or(at))
    }

    // ---- what follows by itself
    fn can(&self, kind: &str) -> bool { self.0.papers.kinds().iter().any(|k| k == kind) } // your documents folder decides which ones there are
    /// Every invoice, receipt and reminder is worked out here, so no amount passes through a writer.
    #[allow(clippy::too_many_arguments)]
    fn make(&self, kind: &str, key: &str, c: &Value, project: &str, lang: &str, doc: Value, mail: &[&str], link: Value) -> Res<()> {
        if !self.can(kind) { return Ok(()); } let us = text(&self.0.papers.brand(&json!({ "brand": c["business"] })), "name").to_string(); let who = if yes(&c["contact"]) { &c["contact"] } else { &c["name"] };
        let mut o = json!({ "who": who, "project": project }); for (k, v) in link.as_object().into_iter().flatten() { o[k] = v.clone(); } let mut body = vec![put(w(lang, "hi"), &o)]; body.extend(mail[1..].iter().map(|k| put(w(lang, k), &o))); body.push(us);
        let mut g = json!({ "lang": lang, "brand": c["business"], "client": { "name": c["name"], "contact": c["contact"], "email": c["email"], "address": c["address"] }, "project": project, "date": self.today() }); for (k, v) in doc.as_object().into_iter().flatten() { g[k] = v.clone(); } g["email"] = json!({ "subject": put(w(lang, mail[0]), &o), "body": body.join("\n\n") });
        self.0.papers.create(json!({ "kind": kind, "key": key, "title": c["name"], "where": { "business": c["business"], "client": c["name"], "project": project }, "link": link, "about": self.c().known(c), "given": g }))?; Ok(())
    }
    fn look(&self) -> Res<()> {
        let (jobs, p) = ((self.0.a.tasks)(), &self.0.papers);
        for mut c in self.c().all()? {
            let mut dirty = false; let of = |d: &Value, c: &Value| [text(d, "lang"), text(c, "lang")].into_iter().find(|l| ["en", "ar", "tr"].contains(l)).unwrap_or("en").to_string(); let (name, business) = (text(&c, "name").to_string(), text(&c, "business").to_string());
            for i in 0..list(&c, "docs").len() {
                let d = c["docs"][i].clone(); if !yes(&d["accepted"]) { continue; } let Some(full) = p.doc(text(&d, "id")) else { continue }; let (lang, kind, no, cur, project) = (of(&full, &c), text(&d, "kind"), text(&d, "number"), text(&d, "currency"), text(&d, "project"));
                if kind != "change" {
                    if self.can("agreement") { p.create(json!({ "kind": "agreement", "key": h(&["agree", text(&d, "id")]), "title": name, "where": { "business": business, "client": name, "project": project }, "about": format!("The client accepted {kind} {no} on {}. Write the agreement for it, in the same language ({lang}), from {business}.\n\n{}\n\nThe accepted {kind}:\n{full}", text(&d, "accepted"), self.c().known(&c)) }))?; }
                    let own = arr(&full["payment"]); let terms: Vec<String> = if own.is_empty() { p.terms(&lang) } else { own.iter().map(word).collect() }; let pc = deposit(&terms); let n = (whole(&d, "net") as f64 * pc / 100.0 + 0.5).floor() as i64;
                    if n > 0 { let mut v = json!({ "currency": cur }); if full.get("tax").is_some() { v["tax"] = full["tax"].clone(); } v["items"] = json!([{ "name": put(w(&lang, "dep"), &json!({ "p": num(pc) })), "note": put(w(&lang, "of"), &json!({ "project": project, "offer": no })), "rate": num(plain(n, cur)) }]); self.make("invoice", &h(&["dep", text(&d, "id")]), &c, project, &lang, v, &["bill", "dep1"], Value::Null)?; }
                }
                if !yes(&d["asked"]) { self.jobs(&c, &d, &full); c["docs"][i]["asked"] = json!(true); dirty = true; }
            }
            for i in 0..list(&c, "projects").len() {
                let pn = text(&c["projects"][i], "name").to_string(); let l: Vec<&Value> = jobs.iter().filter(|t| !yes(&t["again"]) && mine(t, &c, &pn)).collect(); if let Some(code) = l.first().map(|t| t["project"].clone()).filter(yes) { if c["projects"][i]["code"] != code { c["projects"][i]["code"] = code; dirty = true; } }
                let (cards, code) = (self.cards(&c, &pn), c["projects"][i]["code"].clone()); if yes(&code) { for a in cards.iter().filter(|a| !yes(&a["project"])) { let mut q = a["ask"].clone(); q["id"] = a["id"].clone(); q["title"] = json!("Start this?"); q["project"] = code.clone(); (self.0.a.ask)(&q); } }
                if !yes(&c["projects"][i]["finished"]) && !l.is_empty() && cards.is_empty() && l.iter().all(|t| t["stage"] == "done" && !yes(&t["check"]) && t["live"] != json!(false)) && list(&c, "docs").iter().any(|d| yes(&d["accepted"]) && text(d, "project") == pn) { c["projects"][i]["finished"] = json!(self.today()); dirty = true; }
                if yes(&c["projects"][i]["finished"]) { self.close(&c, &c["projects"][i], &of(&Value::Null, &c), &l)?; }
            }
            if dirty { self.c().save(&c)?; } let inv = self.c().invoices(&c, &self.today()); let who = if yes(&c["contact"]) { &c["contact"] } else { &c["name"] };
            for i in inv.iter().filter(|i| i["state"] == "overdue") {
                let id = text(i, "id"); let mut key = None; for n in 0..MOST { let k = late(id, n); let Some(was) = p.read(&format!("paper-reminder-{k}"))? else { key = Some(k); break }; if was["state"] == "dropped" && was["again"] == json!(true) { key = Some(k); break; } if was["state"] != "ready" || !crate::board::parsed(text(&was, "updated")).is_some_and(|t| (self.0.a.now)() - t > 7 * 86_400_000) { break; } } let Some(key) = key else { continue };
                let full = p.doc(id).unwrap_or(Value::Null); let lang = of(&full, &c); let o = json!({ "invoice": i["number"], "due": day(text(i, "due"), &lang) }); let us = text(&p.brand(&json!({ "brand": business })), "name").to_string();
                self.make("reminder", &key, &c, text(i, "project"), &lang, json!({ "invoice": i["number"], "due": i["due"], "currency": i["currency"], "owed": num(plain(whole(i, "left"), text(i, "currency"))), "body": [put(w(&lang, "hi"), &json!({ "who": who })), put(w(&lang, "late1"), &o), w(&lang, "late2").to_string(), us] }), &["late", "late1", "late2"], o)?;
            }
            for (at, y) in list(&c, "payments").iter().enumerate() {
                let Some(i) = inv.iter().find(|x| x["number"] == y["invoice"]) else { continue }; let (lang, cur) = (of(&p.doc(text(i, "id")).unwrap_or(Value::Null), &c), text(y, "currency")); let upto: i64 = list(&c, "payments")[..=at].iter().filter(|x| x["invoice"] == y["invoice"]).map(|x| whole(x, "amount")).sum();
                let mut v = json!({ "invoice": y["invoice"], "date": y["date"] }); if yes(&y["method"]) { v["method"] = json!(paid_by(text(y, "method"), &lang)); } v["currency"] = json!(cur); v["received"] = num(plain(whole(y, "amount"), cur)); v["left"] = num(plain((whole(i, "total") - upto).max(0), cur)); self.make("receipt", &h(&["paid", text(y, "id")]), &c, text(i, "project"), &lang, v, &["rec", "rec1"], json!({ "invoice": y["invoice"], "payment": y["id"] }))?;
            }
        }
        Ok(())
    }
    /// The agreed work, one question per part. You say which ones agents build, and where.
    fn jobs(&self, c: &Value, d: &Value, full: &Value) {
        let scope = arr(&full["scope"]); let l: Vec<(Value, Vec<Value>)> = if d["kind"] == "change" { vec![(full["title"].clone(), arr(&full["change"]))] } else if !scope.is_empty() { scope.iter().map(|g| (g["name"].clone(), arr(&g["list"]))).collect() } else { arr(&full["items"]).iter().map(|i| (i["name"].clone(), arr(&i["note"]))).collect() };
        let code = list(c, "projects").iter().find(|x| x["name"] == d["project"]).map(|p| text(p, "code").to_string()).filter(|s| !s.is_empty()).or_else(|| (self.0.a.codes)().iter().find(|x| bare(text(x, "name")) == bare(text(d, "project"))).map(|x| text(x, "name").to_string())).unwrap_or_default();
        for (i, (name, parts)) in l.iter().take(8).enumerate() { let parts = if parts.is_empty() { String::new() } else { format!(":\n{}", parts.iter().map(|x| format!("- {}", flat(&word(x), 300))).collect::<Vec<_>>().join("\n")) }; (self.0.a.ask)(&json!({ "id": format!("ask-job-{}-{i}", h(&[text(d, "id")])), "title": if code.is_empty() { "Which project should this go to?" } else { "Start this?" }, "project": code, "task": format!("{}{parts}\n\nAgreed with {} in {} {}.", flat(&word(name), 200), text(c, "name"), text(d, "kind"), text(d, "number")), "quote": "", "kind": "Agreed work", "link": { "business": c["business"], "client": c["name"], "project": d["project"] } })); }
    }
    fn cards(&self, c: &Value, p: &str) -> Vec<Value> { let mut l: Vec<PathBuf> = std::fs::read_dir(self.0.root.join("approvals").join("waiting")).into_iter().flatten().flatten().filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with("ask-job-") && n.ends_with(".json") }).map(|e| e.path()).collect(); l.sort(); l.iter().filter_map(|f| load(f)).filter(|a| { let l = &a["ask"]["link"]; yes(l) && l["client"] == c["name"] && l["business"] == c["business"] && text(l, "project") == p }).collect() }
    /// The project is live: the handover, and an invoice for what is agreed but not billed yet.
    fn close(&self, c: &Value, p: &Value, lang: &str, jobs: &[&Value]) -> Res<()> {
        let (papers, name, client, business) = (&self.0.papers, text(p, "name"), text(c, "name"), text(c, "business")); let offers: Vec<&Value> = list(c, "docs").iter().filter(|d| yes(&d["accepted"]) && text(d, "project") == name).collect(); if offers.is_empty() { return Ok(()); }
        let mut ids: Vec<_> = offers.iter().map(|d| text(d, "id")).collect(); ids.sort(); let key = ids.join(","); let spot = json!({ "business": business, "client": client, "project": name });
        if self.can("handover") {
            let built = jobs.iter().map(|t| format!("- {}\n  Result: {}{}", flat(text(t, "ask"), 300), flat(text(t, "summary"), 600), if yes(&t["site"]) { format!("\n  Live at {}", text(t, "site")) } else { String::new() })).collect::<Vec<_>>().join("\n");
            papers.create(json!({ "kind": "handover", "key": h(&["hand", business, client, name, &key]), "title": client, "where": spot, "about": format!("The project {name} for {client} is live since {}. Write the handover, in {lang}, from {business}.\n\n{}\n\nWhat was agreed:\n{}\n\nWhat was built:\n{}", text(p, "finished"), self.c().known(c), offers.iter().map(|d| papers.doc(text(d, "id")).unwrap_or(Value::Null).to_string()).collect::<Vec<_>>().join("\n"), if built.is_empty() { "no details" } else { &built }) }))?;
        }
        if !papers.pending(&spot, "invoice").is_empty() { return Ok(()); } // the deposit is still waiting for you, so what is left isn't known yet
        for (cur, net) in self.c().agreed(c, name) {
            let left = net - list(c, "docs").iter().filter(|d| d["kind"] == "invoice" && text(d, "project") == name && text(d, "currency") == cur).map(|d| whole(d, "net")).sum::<i64>(); if left <= 0 { continue; } let first = offers.iter().find(|d| text(d, "currency") == cur && d["kind"] != "change").unwrap_or(&offers[0]); let full = papers.doc(text(first, "id")).unwrap_or(Value::Null);
            let mut v = json!({ "currency": cur }); if full["tax"].is_number() { v["tax"] = full["tax"].clone(); } v["items"] = json!([{ "name": w(lang, "fin"), "note": put(w(lang, "of"), &json!({ "project": name, "offer": offers.iter().filter(|d| text(d, "currency") == cur).map(|d| text(d, "number")).collect::<Vec<_>>().join(", ") })), "rate": num(plain(left, &cur)) }]); self.make("invoice", &h(&["fin", business, client, name, &key, &cur]), c, name, lang, v, &["bill", "fin1", "fin2"], Value::Null)?;
        }
        Ok(())
    }
    // ---- answers on Your yes
    pub fn ready(&self, p: &Value, d: &Value) { { let _one = books(); match self.c().record(p, d) { Ok(_) => self.quietly(), Err(e) => { eprintln!("clients: {e}"); *self.0.error.lock().unwrap() = e; } } } self.rang(); }
    pub fn dropped(&self, p: &Value) { { let _one = books(); if yes(&p["link"]["payment"]) { for mut c in self.c().all().unwrap_or_default() { let Some(l) = c["payments"].as_array_mut() else { continue }; let n = l.len(); l.retain(|x| x["id"] != p["link"]["payment"]); if l.len() != n { let _ = self.c().save(&c); } } } self.quietly(); } self.rang(); }

    // ---- the Clients card
    pub fn view(&self) -> Value {
        let all = match self.c().all() { Ok(a) => a, Err(e) => return json!({ "error": e, "list": [] }) }; let (jobs, wait, now) = ((self.0.a.tasks)(), self.0.papers.waiting(), self.today()); let names: Map<String, Value> = self.c().brands().iter().map(|b| (text(b, "id").to_string(), b["name"].clone())).collect(); let mut out = vec![]; let none = [json!({ "name": "" })];
        for c in &all { let ps = list(c, "projects"); for p in if ps.is_empty() { &none[..] } else { ps } {
            let n = text(p, "name"); let mut o = json!({ "client": c["name"], "business": c["business"], "from": names.get(text(c, "business")).cloned().unwrap_or_else(|| c["business"].clone()), "project": n, "code": text(p, "code") }); for (k, v) in self.stage(c, p, &jobs, &wait).as_object().into_iter().flatten() { o[k] = v.clone(); } o["open"] = json!(self.c().open(c, Some(n)));
            o["bills"] = json!(self.c().invoices(c, &now).iter().filter(|i| whole(i, "left") > 0 && text(i, "project") == n).map(|i| json!({ "number": i["number"], "left": money(whole(i, "left"), text(i, "currency")), "due": text(i, "due") })).collect::<Vec<_>>()); o["at"] = json!(text(c, "updated")); let no: Vec<Value> = self.0.papers.refused(&c["business"], &c["name"], n).iter().map(|p| p["kind"].clone()).collect(); if !no.is_empty() { o["refused"] = json!(no); } if list(c, "docs").iter().any(|d| yes(&d["accepted"]) && text(d, "project") == n) { o["taken"] = json!(true); } out.push(o);
        } }
        out.sort_by(|a, b| whole(b, "need").cmp(&whole(a, "need")).then_with(|| text(b, "at").cmp(text(a, "at")))); json!({ "error": *self.0.error.lock().unwrap(), "list": out })
    }
    /// The card asks every moment, the files are read every few seconds.
    pub fn card(&self) -> Value { if let Some((t, v)) = &*self.0.seen.lock().unwrap() { if millis() - t <= 4000 { return v.clone(); } } let v = self.view(); *self.0.seen.lock().unwrap() = Some((millis(), v.clone())); v }
    /// For Claude: one line per client and project.
    pub fn lines(&self, mine: impl Fn(&Value) -> bool) -> Vec<String> { list(&self.view(), "list").iter().filter(|x| mine(x)).take(40).map(|x| { let b = list(x, "bills").iter().map(|b| format!("invoice {}, {}, due {}", text(b, "number"), text(b, "left"), text(b, "due"))).collect::<Vec<_>>().join("; "); format!("{} | {} | {} | {} | next: {} | open: {}", text(x, "client"), text(x, "from"), if yes(&x["project"]) { text(x, "project") } else { "no project yet" }, text(x, "stage"), text(x, "next"), if b.is_empty() { "nothing" } else { &b }) }).collect() }
    fn stage(&self, c: &Value, p: &Value, jobs: &[Value], wait: &[Value]) -> Value {
        let (n, name) = (text(p, "name"), text(c, "name")); let offers: Vec<_> = list(c, "docs").iter().filter(|d| text(d, "project") == n && ["proposal", "quote"].contains(&text(d, "kind"))).collect(); let ok = offers.iter().any(|d| yes(&d["accepted"])); let lost = !offers.is_empty() && offers.iter().all(|d| yes(&d["declined"])); let inv: Vec<Value> = self.c().invoices(c, &self.today()).into_iter().filter(|i| text(i, "project") == n).collect(); let (late, due) = (inv.iter().find(|i| i["state"] == "overdue"), inv.iter().find(|i| whole(i, "left") > 0));
        let jobs: Vec<_> = jobs.iter().filter(|t| { let l = &t["from"]["link"]; yes(l) && text(l, "client") == name && text(l, "project") == n && !["done", "stopped"].contains(&text(t, "stage")) }).collect(); let w: Vec<_> = wait.iter().filter(|x| { let s = &x["where"]; yes(s) && text(s, "client") == name && s["business"] == c["business"] && text(s, "project") == n }).collect(); let q = self.cards(c, n).len(); let done = yes(&p["finished"]);
        let need = w.len() + q + jobs.iter().filter(|t| t["stage"] == "waiting").count(); let stage = if late.is_some() { "Payment overdue" } else if done { if due.is_some() || w.iter().any(|x| x["kind"] == "invoice") { "Live, not paid yet" } else { "Done" } } else if ok { if jobs.is_empty() { "Accepted" } else { "Building" } } else if lost { "They said no" } else if !offers.is_empty() { "Waiting for their answer" } else { "New" };
        let next = if need > 0 { if let Some(x) = w.first() { format!("Your yes on the {}{}", text(x, "kind"), if need > 1 { format!(" and {} more", need - 1) } else { String::new() }) } else if q > 0 { "Say where the agreed work goes".into() } else { "Your yes on finished work".into() } } else if let Some(l) = late { format!("{} was due {}", text(l, "number"), day(text(l, "due"), "en")) } else if !jobs.is_empty() { format!("{} {} in the pipeline", jobs.len(), if jobs.len() == 1 { "job" } else { "jobs" }) } else if done { due.map_or("Nothing left to do".into(), |d| format!("{} is due {}", text(d, "number"), day(text(d, "due"), "en"))) } else if ok { "Tell Claude when it’s finished".into() } else if lost { "Nothing, unless they change their mind".into() } else if !offers.is_empty() { "Tell Claude when they accept".into() } else { "Ask Claude for a proposal".into() };
        json!({ "stage": stage, "need": need, "next": next })
    }
}
