//! Official numbers from your studio panel, through the connection Claude Code already has to it (an MCP server with a web address).
//! Which server is said in the brand's file ("panel": "name"). The key stays in Claude Code's own settings: it is read when needed, never copied or logged.
use crate::{clients::yes, store::{load, text}, sys::*};
use regex::Regex;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};
use unicode_normalization::UnicodeNormalization;

macro_rules! re { ($n:ident, $r:expr) => { static $n: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| Regex::new($r).unwrap()); } }
/// The address, the headers and the question. Back come the status and the answer, or nothing when it can't be reached.
pub type Post = Arc<dyn Fn(&str, &[(String, String)], &str) -> Option<(u16, String)> + Send + Sync>;
pub fn post(url: &str, heads: &[(String, String)], body: &str) -> Option<(u16, String)> {
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).max_redirects(0).http_status_as_error(false).build().into(); let mut r = a.post(url); for (k, v) in heads { r = r.header(k, v); }
    let mut o = r.send(body).ok()?; let s = o.status().as_u16(); if (300..400).contains(&s) { return None; } Some((s, o.body_mut().read_to_string().ok()?))
}
struct Tool { name: &'static str, pre: &'static str, field: &'static str, days: &'static str, usual: i64 }
fn tool(kind: &str) -> Option<Tool> { let t = |name, pre, field, days, usual| Some(Tool { name, pre, field, days, usual }); match kind { "proposal" => t("create_proposal", "PRO", "valid", "valid_days", 30), "quote" => t("create_quote", "QUO", "valid", "valid_days", 30), "invoice" => t("create_invoice", "INV", "due", "due_days", 14), _ => None } }
fn bare(s: &str) -> String { re!(ODD, r"[^\p{L}\p{N}]+"); let s: String = s.to_lowercase().nfkc().collect(); ODD.replace_all(&s, " ").trim().into() }
fn n(v: &Value) -> f64 { match v { Value::Number(n) => n.as_f64().unwrap_or(f64::NAN), Value::String(s) if s.trim().is_empty() => 0.0, Value::String(s) => s.trim().parse().unwrap_or(f64::NAN), Value::Null => 0.0, _ => f64::NAN } }
fn whole(x: f64) -> Value { if x.fract() == 0.0 && x.abs() < 9e15 { json!(x as i64) } else { json!(x) } }
fn one(t: &str) -> String { cut(t.split('\n').next().unwrap_or(""), 200) }
fn said<T>(t: &str) -> Res<T> { Err(format!("The panel said: {}", one(t))) }
pub struct Found { pub id: String, pub fresh: bool, pub email: String }

pub struct Panel { server: String, config: PathBuf, post: Post }
impl Panel {
    pub fn new(server: &str) -> Self { Panel::with(server, home().join(".claude.json"), Arc::new(post)) }
    pub fn with(server: &str, config: PathBuf, post: Post) -> Self { Panel { server: server.into(), config, post } }
    fn call(&self, name: &str, args: Value) -> Res<String> {
        let c = load(&self.config).map(|c| c["mcpServers"][&self.server].clone()).filter(|c| text(c, "url").starts_with("https://")).ok_or("Claude Code isn’t connected to the panel")?;
        let mut h: Vec<(String, String)> = c["headers"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).filter(|(k, _)| !["content-type", "accept"].contains(&k.to_lowercase().as_str())).collect(); h.push(("content-type".into(), "application/json".into())); h.push(("accept".into(), "application/json, text/event-stream".into()));
        let (s, b) = (self.post)(text(&c, "url"), &h, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string()).ok_or("The panel can’t be reached")?;
        if s == 401 { return Err("The panel didn’t accept the key".into()); } if !(200..300).contains(&s) { return Err(format!("The panel isn’t working right now (error {s})")); }
        let o: Value = serde_json::from_str(&b).map_err(|_| "The panel’s answer couldn’t be read")?; let t = o["result"]["content"].as_array().into_iter().flatten().map(|x| text(x, "text")).collect::<Vec<_>>().join("\n");
        if t.is_empty() || yes(&o["result"]["isError"]) { return said([t.as_str(), text(&o["error"], "message"), "nothing"].into_iter().find(|x| !x.is_empty()).unwrap()); } Ok(t)
    }
    fn items(&self, d: &Value) -> Vec<(String, f64, f64)> { d["items"].as_array().into_iter().flatten().filter(|i| n(&i["rate"]) > 0.0).map(|i| { let l: Vec<_> = [text(i, "name"), text(i, "note")].into_iter().filter(|x| !x.is_empty()).collect(); (cut(&l.join(": "), 300), if i["qty"].is_null() { 1.0 } else { n(&i["qty"]) }, n(&i["rate"])) }).collect() }
    fn args(&self, d: &Value, id: &str) -> Value {
        let t = tool(text(d, "kind")).expect("checked before"); let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok(); let days = match (day(text(d, t.field)), day(text(d, "date"))) { (Some(a), Some(b)) => (a - b).num_days(), _ => 0 };
        let mut o = json!({ "client_id": id, "items": self.items(d).iter().map(|(a, q, r)| json!({ "description": a, "qty": whole(*q), "rate": whole(*r) })).collect::<Vec<_>>() }); if d.get("tax").is_some() { o["tax_rate"] = d["tax"].clone(); } o[t.days] = json!(if days > 0 { days } else { t.usual }); o
    }
    /// Asks the panel what it would do. Changes nothing there.
    fn preview(&self, d: &Value, id: &str) -> Res<()> {
        re!(TOTAL, r"(?m)^Total:? ([A-Z]{3}) (-?[0-9.]+)$"); let t = self.call(tool(text(d, "kind")).expect("checked before").name, self.args(d, id))?; if !t.contains("Nothing has been changed") { return said(&t); }
        let m = TOTAL.captures(&t); let total = self.items(d).iter().map(|(_, q, r)| q * r).sum::<f64>() * (1.0 + n(&d["tax"]) / 100.0); let same = m.as_ref().and_then(|m| m[2].parse::<f64>().ok()).is_some_and(|x| (x - total).abs() <= 0.011);
        if !same { return Err(format!("The panel gets a different total{}", m.map(|m| format!(": {} {}", &m[1], &m[2])).unwrap_or_default())); } let c = m.unwrap()[1].to_string();
        if c != text(d, "currency") { return Err(format!("This client pays in {c} in the panel, and this says {}", text(d, "currency"))); } if t.contains("internal venture") { return Err("The panel has this client as one of your own ventures, which are never invoiced".into()); } Ok(())
    }
    /// Is everything there to take a number? Gives the client's id, or says it is new.
    pub fn check(&self, d: &Value) -> Res<Found> {
        if tool(text(d, "kind")).is_none() { return Err("The panel has no numbers for this".into()); } if yes(&d["discount"]) || yes(&d["paid"]) { return Err("The panel can’t hold a discount or an earlier payment. Make this one there and say its number".into()); } if self.items(d).is_empty() { return Err("There is no amount in it".into()); }
        re!(ROW, r"^(.+?)(?: \((.+)\))? · \S+ · (?:external|internal) · .*id=([0-9a-f-]{36})$"); re!(MAIL, r"(?im)^(?:email|contact)\b.*?([a-z0-9_.+-]+@[a-z0-9_-]+(?:\.[a-z0-9_-]+)+)"); let name = text(&d["client"], "name").trim(); let t = self.call("list_clients", json!({ "q": name }))?;
        let rows: Vec<_> = t.split('\n').filter_map(|l| ROW.captures(l.trim())).collect(); let same: Vec<_> = rows.iter().filter(|r| [r.get(1), r.get(2)].into_iter().flatten().any(|x| bare(x.as_str()) == bare(name))).collect();
        if same.len() > 1 || (same.is_empty() && !rows.is_empty()) { return Err(format!("Not sure which client this is in the panel: {}. Say the exact name", rows.iter().take(4).map(|r| r[1].to_string()).collect::<Vec<_>>().join(", "))); }
        let Some(r) = same.first() else { return Ok(Found { id: String::new(), fresh: true, email: String::new() }) }; let id = r[3].to_string(); self.preview(d, &id)?; let c = self.call("get_client", json!({ "client_id": id }))?; Ok(Found { id, fresh: false, email: MAIL.captures(&c).map(|m| m[1].into()).unwrap_or_default() })
    }
    /// Takes the next number. It is used up for good, so this only runs after your yes. sure() is called just before the one step that can't be undone.
    pub fn take(&self, d: &Value, sure: &mut dyn FnMut() -> Res<()>) -> Res<String> {
        let f = self.check(d)?; let mut id = f.id; if f.fresh { re!(ID, r"id=([0-9a-f-]{36})"); let mut o = json!({ "name": text(&d["client"], "name").trim(), "currency": d["currency"] }); if yes(&d["client"]["email"]) { o["email"] = d["client"]["email"].clone(); } let t = self.call("create_client", o)?; let Some(m) = ID.captures(&t) else { return said(&t) }; id = m[1].into(); self.preview(d, &id)?; }
        sure()?; let k = tool(text(d, "kind")).expect("checked before"); let mut a = self.args(d, &id); a["confirm"] = json!(true); let t = self.call(k.name, a)?; let num = Regex::new(&format!(r"\b{}-[0-9]+\b", k.pre)).unwrap(); match num.find(&t) { Some(m) => Ok(m.as_str().into()), None => said(&t) }
    }
}
