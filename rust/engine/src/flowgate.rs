//! Watches over the Claude that has your Chrome. Every click, every key and every address is asked for here first, before it happens.
//! Looking is free. What could spend credits gets through once, for one shot, and only when the price was just read and fits what you allowed.
use crate::{film::inside, store::text, sys::cut};
use regex::Regex;
use serde_json::Value;
use std::{collections::{BTreeMap, HashMap, HashSet}, sync::LazyLock};

/// What one run is for.
#[derive(Clone, PartialEq)] pub(crate) enum Task { Look, Make(usize), Find(usize), Voice }
/// What may be spent: at most this much for this one shot, and only at this price when you said yes to a price.
#[derive(Clone, Default)] pub(crate) struct Purse { pub room: f64, pub cost: Option<f64> }
type Press<'a> = Box<dyn Fn(Option<f64>) -> bool + Send + 'a>;

macro_rules! say { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
say!(REF, r"ref[_ ]?(\d+)");
say!(CREDIT, r"(?i)credit|crédit|kredi|رصيد|نقاط|نقطة");
say!(NUMBER, r"\d+(?:[.,'’\u{a0}\u{202f} ]\d{3})*(?:[.,]\d{1,2})?");
say!(SAID, r"(?m)^\W*(PRICE|BALANCE|LEFT|PROJECT|CHARACTER|ATTACHED)\s*:\s*(.+?)[\s*`]*$");
// Words on a button that starts a video. Google shows them in the language of your browser.
say!(START, r"(?i)\b(generate|create|submit|send|approve)\b|arrow_forward|oluştur|üret|gönder|onayla|إنشاء|أنشئ|توليد|إرسال|موافقة");
say!(HARMLESS, r"(?i)(new|create( a| new)?) project|create with flow|(yeni )?proje oluştur|إنشاء مشروع|مشروع جديد");
say!(AGREE, r"(?i)\bapprove\b|onayla|موافقة");
say!(SPEECH, r"(?i)\brun\b|\bgenerate\b|çalıştır|oluştur|üret|تشغيل|إنشاء");
// Never, whatever the run is for.
say!(NOT, r"(?i)\balways\b|her zaman|دائم|\b(buy|purchase|top.?up|upgrade|subscribe|add (more )?(ai )?credits|get more|sign.?in|log.?in|accept|agree|share|publish|delete|retry|regenerate|reuse prompt|extend|upscale)\b|satın al|yükselt|oturum aç|kabul|paylaş|yayınla|شراء|ترقية|تسجيل الدخول|قبول|أوافق|مشاركة|نشر|حذف");
say!(ROBOT, r"(?i)i['’]?m not a robot|are you a robot|unusual traffic|(verify|confirm|prove) (that )?you['’]?(re| are) (a )?(human|not a robot)|robot değilim|olağan dışı trafik|لست برنامج روبوت|لستُ? روبوت");
say!(KEYS, r"(?i)^(escape|esc|page_?up|page_?down|home|end|arrow(up|down|left|right)|up|down|left|right|backspace|delete|ctrl\+a|cmd\+a|ctrl\+r|cmd\+r|f5)$");

// What is left of a line when only its kind, its number and its place are taken away is its name.
say!(BARE, r#"(?i)ref[_ ]?\d+|\b(button|link|generic|img|image|icon|svg|div|span|clickable|element|unnamed|unlabell?ed|no (name|label))\b|\b(type|role|href|class|id)="[^"]*"|\(x=\d+,? ?y=\d+\)"#);
say!(PICK, r"(?i)\b(combobox|listbox|select|option|radio|slider|spinbutton)\b");

/// The one whole number that stands in the words, and only when they are about credits. Two numbers, or none, is not clear.
pub(crate) fn number(words: &str) -> Option<f64> {
    if !CREDIT.is_match(words) { return None; } let w: String = words.chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8), '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8), c => c }).collect();
    let mut l = NUMBER.find_iter(&w); let m = l.next()?; if l.next().is_some() || w[..m.start()].ends_with(['-', '−', '.', ',', '/', '~', '≈', '+']) || w[m.end()..].starts_with(['-', '–', '−', '/', '+', '%', 'k', 'K', 'M', 'B', 'x', '.', ',']) && !w[m.end()..].starts_with(". ") && w[m.end()..].len() > 1 { return None; }
    let s = m.as_str(); static END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[.,]\d{1,2}$").unwrap()); let (a, z) = match END.find(s) { Some(e) => (&s[..e.start()], format!(".{}", &s[e.start() + 1..])), None => (s, String::new()) }; (a.chars().filter(|c| c.is_ascii_digit()).collect::<String>() + &z).parse().ok()
}
pub(crate) fn flat(s: &str) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }

pub(crate) struct Gate<'a> {
    task: Task, purse: Purse, cast: Vec<String>, may: Vec<String>, press: Press<'a>,
    marks: HashMap<String, Vec<String>>, seen: String, eyes: bool, met: HashSet<String>, held: HashSet<String>, asks: u8, agreed: bool,
    pub price: Option<f64>, pub have: Option<f64>, pub left: Option<f64>, pub project: String, pub who: BTreeMap<String, bool>, pub pressed: bool, pub stop: Option<&'static str>,
}
impl<'a> Gate<'a> {
    /// `may` is everything this run may type. `press` is told before a video starts, writes it down, and can still say no.
    pub fn new(task: Task, purse: Purse, cast: Vec<String>, may: Vec<String>, press: Press<'a>) -> Self { Self { task, purse, cast, may: may.iter().map(|m| flat(m)).collect(), press, marks: HashMap::new(), seen: String::new(), eyes: false, met: HashSet::new(), held: HashSet::new(), asks: 0, agreed: false, price: None, have: None, left: None, project: String::new(), who: BTreeMap::new(), pressed: false, stop: None } }
    /// What a page answered. Names of buttons are remembered by their number, and a robot check ends the run.
    pub fn read(&mut self, c: &Value) {
        if let Some(l) = c.as_array() { for x in l { if x["type"] == "image" { self.eyes = true; } else { self.read(&x["text"]); } } return; } let Some(s) = c.as_str() else { return }; if ROBOT.is_match(s) { self.stop = Some("captcha"); }
        for l in s.lines() { for m in REF.captures_iter(l) { let v = self.marks.entry(m[1].into()).or_default(); let l = cut(l.trim(), 400); if !v.contains(&l) && v.len() < 40 { v.push(l); } } } if self.seen.len() < 4_000_000 { self.seen += &flat(s).to_lowercase(); self.seen.push('\n'); }
    }
    /// Claude has to quote what stands there, and the number is taken from that. It counts only when those words were on the page, or it had a picture of the page.
    pub fn hear(&mut self, s: &str) {
        for m in SAID.captures_iter(s) { let w = m[2].trim().trim_matches(['"', '“', '”', '`']).trim(); let there = |g: &Self| g.eyes || g.seen.contains(&flat(w).to_lowercase()); match &m[1] {
            "PRICE" => self.price = number(w).filter(|_| there(self)), "BALANCE" => { let n = number(w).filter(|_| there(self)); if self.pressed { self.left = n; } else { self.have = n; } } "LEFT" => if self.pressed { self.left = number(w).filter(|_| there(self)); },
            "PROJECT" => if inside(w) && w.contains("/project/") && self.seen.contains(&w.to_lowercase()) { self.project = w.into(); },
            "CHARACTER" => { let (n, is) = w.rsplit_once(':').unwrap_or((w, "")); let n = n.trim(); let here = is.trim().eq_ignore_ascii_case("here") && (self.eyes || self.seen.contains(&n.to_lowercase())); self.who.insert(n.into(), here); }
            _ => { self.held.insert(w.to_lowercase()); } } }
    }
    /// May it do this? No comes with a reason that Claude reads. When `stop` is set the whole run ends.
    pub fn judge(&mut self, tool: &str, q: &Value) -> Result<(), String> {
        if self.stop.is_some() { return Err("This run is over".into()); } let no = |s: &str| Err(s.to_string()); let free = ["tabs_context_mcp", "tabs_create_mcp", "tabs_close_mcp", "read_page", "find", "get_page_text"]; let Some(t) = tool.strip_prefix("mcp__claude-in-chrome__") else { self.stop = Some("site"); return no("Only the browser"); }; if free.contains(&t) { return Ok(()); }
        match t {
            "navigate" => if inside(text(q, "url")) { Ok(()) } else { self.stop = Some("site"); no("Only the two sites") },
            "form_input" => { if matches!(self.task, Task::Look | Task::Find(_)) { return no("Nothing is filled in during this run"); } let n = REF.captures(text(q, "ref")).and_then(|m| self.marks.get(&m[1])); if n.is_some_and(|l| l.iter().any(|l| NOT.is_match(l))) { return no("That is never changed here"); } if !self.pressed && n.is_some_and(|l| l.iter().any(|l| PICK.is_match(l))) { return Ok(()); } let w = q["value"].as_str().map_or_else(|| q["value"].to_string(), String::from); self.types(&w) }
            "computer" => match text(q, "action") {
                "screenshot" | "zoom" | "scroll" | "scroll_to" | "wait" | "hover" | "mouse_move" => Ok(()), "key" => if text(q, "text").split_whitespace().all(|k| KEYS.is_match(k)) { Ok(()) } else { no("That key could start something. Click with a ref instead") },
                "type" => if matches!(self.task, Task::Look | Task::Find(_)) { no("Nothing is typed during this run") } else { self.types(text(q, "text")) }, a @ ("left_click" | "double_click" | "triple_click" | "right_click") => self.click(a, q), _ => no("That isn’t allowed here") },
            _ => { self.stop = Some("site"); no("That tool isn’t allowed") }
        }
    }
    fn types(&self, w: &str) -> Result<(), String> { if w.contains(['\n', '\r']) { return Err("Type it without a line break: a line break could start it".into()); } if self.pressed { return Err("It was started already. Nothing more is typed".into()); } let w = flat(w); if !w.is_empty() && self.may.iter().any(|m| m.contains(&w) || w.strip_prefix('@') == Some(m)) { Ok(()) } else { Err("Type only the words you were given, exactly".into()) } }
    fn click(&mut self, how: &str, q: &Value) -> Result<(), String> {
        let no = |s: &str| Err(s.to_string()); let Some(n) = REF.captures(text(q, "ref")).map(|m| m[1].to_string()) else { return no("Click with the ref from read_page or find, never with coordinates, so it is clear what is pressed") }; let Some(l) = self.marks.get(&n).cloned() else { return no("Read that part of the page first, so it is clear what this button is") };
        if l.iter().all(|l| !BARE.replace_all(l, "").chars().any(char::is_alphabetic)) { return no("This one has no name, so nobody can tell what it starts. Look for one with a name"); }
        if l.iter().any(|l| NOT.is_match(l)) { return no("That button is never pressed here"); } let voice = self.task == Task::Voice; let start = l.iter().any(|l| if voice { SPEECH.is_match(l) } else { START.is_match(&HARMLESS.replace_all(l, "")) });
        if !start { let low = l.join("\n").to_lowercase(); for c in &self.cast { if low.contains(&c.to_lowercase()) { self.met.insert(c.to_lowercase()); } } return Ok(()); }
        if how != "left_click" { return no("Press it once, with an ordinary click"); } if matches!(self.task, Task::Look | Task::Find(_)) { return no("Nothing is started in this run. Only look"); }
        if voice { if self.pressed { return no("It ran already. Only once"); } self.pressed = true; return Ok(()); }
        if self.pressed { if !self.agreed && l.iter().any(|l| AGREE.is_match(l)) { self.agreed = true; return Ok(()); } return no("It was started already. A shot is never started twice"); }
        if let Some(c) = self.cast.iter().find(|c| !self.met.contains(&c.to_lowercase()) || !self.held.contains(&c.to_lowercase())) { self.asks += 1; if self.asks > 2 { self.stop = Some("character"); } return Err(format!("Add {c} from this project to the prompt first, by its name, look that it is there, and write the line ATTACHED: {c}")); }
        let Some(p) = self.price else { self.asks += 1; if self.asks > 2 { self.stop = Some("price"); } return no("Read the price first and write the line PRICE: with the exact words that stand there") };
        if self.purse.cost.is_some_and(|c| c != p) || p > self.purse.room { self.stop = Some("price"); return no("The price isn’t what was allowed. Stop here"); } if self.have.is_some_and(|h| h < p) { self.stop = Some("credits"); return no("There are not enough credits. Stop here"); }
        if !(self.press)(Some(p)) { self.stop = Some("other"); return no("It couldn’t be written down, so it isn’t started"); } self.pressed = true; Ok(())
    }
}

#[cfg(test)] mod tests {
    use super::*; use serde_json::json;
    #[test] fn a_button_without_a_name_is_never_pressed() {
        for (line, ok) in [(r#"button [ref_7]"#, false), (r#"- generic [ref_7] clickable"#, false), (r#"ref_7: button (unlabeled) type="submit""#, false), (r#"img "" [ref_7] (x=10,y=20)"#, false), (r#"textbox [ref_7]"#, true), (r#"button "Settings" [ref_7]"#, true), (r#"button "ayarlar" [ref_7]"#, true), (r#"button "الإعدادات" [ref_7]"#, true)] {
            for task in [Task::Look, Task::Make(0)] { let mut g = Gate::new(task, Purse { room: 100.0, cost: None }, vec![], vec![], Box::new(|_| true)); g.read(&json!(line)); assert_eq!(g.judge("mcp__claude-in-chrome__computer", &json!({ "action": "left_click", "ref": "ref_7" })).is_ok(), ok, "{line}"); assert!(!g.pressed); }
        }
    }
    #[test] fn a_price_is_read_or_it_is_not() {
        for (w, n) in [("Generating will use 20 credits", 20.0), ("20 credits", 20.0), ("12,500 AI credits", 12500.0), ("12.500 kredi", 12500.0), ("1 250 credits", 1250.0), ("٢٠ رصيد", 20.0), ("0 credits", 0.0), ("2.5 credits", 2.5), ("It uses 20 credits.", 20.0), ("Credits: 980", 980.0)] { assert_eq!(number(w), Some(n), "{w}"); }
        for w in ["20", "credits", "10 to 20 credits", "10-20 credits", "about ~20 credits", "20 credits for 2 videos", "1.2K credits", "-5 credits", "unclear", ""] { assert_eq!(number(w), None, "{w}"); }
    }
    fn g<'a>(t: Task, room: f64, cost: Option<f64>, cast: &[&str]) -> Gate<'a> { let mut g = Gate::new(t, Purse { room, cost }, cast.iter().map(|c| c.to_string()).collect(), vec!["A baker opens\nan old oven".into(), "9:16".into()], Box::new(|_| true)); g.read(&json!([{ "type": "text", "text": "button \"Create\" [ref_1]\nbutton \"Settings\" [ref_2]\nbutton \"Always approve\" [ref_3]\nbutton \"Approve\" [ref_4]\nimg \"Ann\" [ref_5]\nbutton \"Add credits\" [ref_6]\nbutton \"New project\" [ref_7]\nGenerating will use 20 credits\n980 credits\nhttps://labs.google/fx/tools/flow/project/abc" }])); g }
    fn hit(g: &mut Gate, n: u32) -> Result<(), String> { g.judge("mcp__claude-in-chrome__computer", &json!({ "action": "left_click", "ref": format!("ref_{n}") })) }
    fn pc(g: &mut Gate, q: Value) -> bool { g.judge("mcp__claude-in-chrome__computer", &q).is_ok() }
    #[test] fn looking_never_starts_anything() {
        for t in [Task::Look, Task::Find(1)] { let mut g = g(t, 999.0, None, &[]); g.hear("PRICE: Generating will use 20 credits\nBALANCE: 980 credits\nPROJECT: https://labs.google/fx/tools/flow/project/abc"); assert_eq!((g.price, g.have), (Some(20.0), Some(980.0))); assert!(g.project.ends_with("abc")); for n in [1, 3, 4, 6, 99] { assert!(hit(&mut g, n).is_err(), "{n}"); } assert!(hit(&mut g, 2).is_ok() && hit(&mut g, 7).is_ok()); for q in [json!({ "action": "left_click", "coordinate": [5, 5] }), json!({ "action": "key", "text": "Return" }), json!({ "action": "key", "text": "space" }), json!({ "action": "type", "text": "A baker" }), json!({ "action": "left_click_drag" })] { assert!(!pc(&mut g, q)); } assert!(pc(&mut g, json!({ "action": "screenshot" })) && pc(&mut g, json!({ "action": "key", "text": "Escape" })) && !g.pressed && g.stop.is_none()); }
    }
    #[test] fn a_shot_is_started_once_and_at_the_price() {
        let price = "PRICE: Generating will use 20 credits"; let mut a = g(Task::Make(1), 20.0, None, &[]); assert!(hit(&mut a, 1).unwrap_err().contains("PRICE")); a.hear("PRICE: 10 credits"); assert!(a.price.is_none(), "words that were never on the page"); a.hear(price); assert!(pc(&mut a, json!({ "action": "type", "text": "A baker opens an old oven" })) && !pc(&mut a, json!({ "action": "type", "text": "A cat" })) && !pc(&mut a, json!({ "action": "type", "text": "A baker opens\n" }))); assert!(hit(&mut a, 1).is_ok() && a.pressed && hit(&mut a, 1).is_err() && hit(&mut a, 3).is_err() && hit(&mut a, 4).is_ok() && hit(&mut a, 4).is_err()); a.hear("LEFT: 980 credits"); assert_eq!(a.left, Some(980.0));
        for (room, cost) in [(19.0, None), (100.0, Some(10.0))] { let mut b = g(Task::Make(1), room, cost, &[]); b.hear(price); assert!(hit(&mut b, 1).is_err() && !b.pressed && b.stop == Some("price")); } let mut c = g(Task::Make(1), 20.0, None, &[]); for _ in 0..3 { assert!(hit(&mut c, 1).is_err()); } assert_eq!(c.stop, Some("price"));
    }
    #[test] fn a_character_has_to_be_there() { let mut a = g(Task::Make(1), 20.0, None, &["Ann"]); a.hear("PRICE: Generating will use 20 credits\nATTACHED: Ann"); assert!(hit(&mut a, 1).unwrap_err().contains("Ann")); assert!(hit(&mut a, 5).is_ok() && hit(&mut a, 1).is_ok()); let mut b = g(Task::Look, 0.0, None, &[]); b.hear("CHARACTER: Ann: here\nCHARACTER: Bob: here\nCHARACTER: Sam: missing"); assert_eq!(b.who.values().copied().collect::<Vec<_>>(), [true, false, false]); }
    #[test] fn leaving_and_robots_end_it() { let mut a = g(Task::Look, 0.0, None, &[]); assert!(a.judge("mcp__claude-in-chrome__navigate", &json!({ "url": "https://one.google.com/plans" })).is_err() && a.stop == Some("site")); for t in ["Bash", "mcp__claude-in-chrome__file_upload", "mcp__claude-in-chrome__upload_image", "mcp__claude-in-chrome__javascript_tool"] { let mut b = g(Task::Make(1), 99.0, None, &[]); assert!(b.judge(t, &json!({})).is_err() && b.stop == Some("site")); } let mut c = g(Task::Look, 0.0, None, &[]); c.read(&json!("protected by reCAPTCHA")); assert!(c.stop.is_none()); c.read(&json!("checkbox \"I'm not a robot\" [ref_9]")); assert_eq!(c.stop, Some("captcha")); }
}
