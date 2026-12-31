//! Document numbers, counted here on this computer: INV-2027-001, one row per business, kind and year. And sums, in whole cents (or fils).
use crate::{store::text, sys::{write_json, Res}};
use serde_json::{json, Map, Value};
use std::{fs, path::{Path, PathBuf}};

pub fn prefix(kind: &str) -> Option<&'static str> { Some(match kind { "proposal" => "PRO", "quote" => "QUO", "agreement" => "AGR", "change" => "CHG", "invoice" => "INV", "receipt" => "REC", _ => return None }) }
pub fn places(c: &str) -> usize { match c { "KWD" | "BHD" | "OMR" => 3, "JPY" => 0, _ => 2 } }
pub fn unit(c: &str) -> i64 { 10i64.pow(places(c) as u32) }
fn half_up(x: f64) -> i64 { (x + 0.5).floor() as i64 }
/// A price as it stands in a document: a number, or a number in quotes. Nothing there counts as 0.
fn num(v: &Value) -> Res<f64> { match v { Value::Null | Value::Bool(false) => Ok(0.0), Value::Number(n) => Ok(n.as_f64().unwrap_or(0.0)), Value::String(s) if s.trim().is_empty() => Ok(0.0), Value::String(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("Not a number: {s}")), v => Err(format!("Not a number: {v}")) } }
fn whole(v: f64, c: &str) -> i64 { half_up(v * unit(c) as f64 + if v < 0.0 { -1e-7 } else { 1e-7 }) }
pub fn cents(v: &Value, c: &str) -> Res<i64> { Ok(whole(num(v)?, c)) }
pub fn plain(n: i64, c: &str) -> f64 { n as f64 / unit(c) as f64 }
pub fn money(n: i64, c: &str) -> String {
    let (u, p) = (unit(c), places(c)); let (a, r) = (n.abs() / u, n.abs() % u); let d = a.to_string(); let mut s = String::new();
    for (i, x) in d.chars().enumerate() { if i > 0 && (d.len() - i) % 3 == 0 { s.push(','); } s.push(x); }
    if r != 0 { s.push_str(&format!(".{r:0p$}")); } format!("{}{s} {c}", if n < 0 { "-" } else { "" })
}
/// net is before tax, total is what they pay.
pub fn sums(d: &Value) -> Res<Value> {
    let c = text(d, "currency"); let mut net = 0;
    for i in d["items"].as_array().into_iter().flatten() { let q = if i["qty"].is_null() { 1.0 } else { num(&i["qty"])? }; net += whole(q * num(&i["rate"])?, c); }
    net -= cents(&d["discount"], c)?; let tax = half_up(net as f64 * num(&d["tax"])? / 100.0); Ok(json!({ "net": net, "tax": tax, "total": net + tax - cents(&d["paid"], c)? }))
}

/// `dir` is the folder of one business.
fn file(dir: &Path) -> PathBuf { dir.join("numbers.json") }
/// A list that can't be read stops here. Starting again at 1 would give a number out twice.
pub fn read(dir: &Path) -> Res<Map<String, Value>> {
    let f = file(dir); match fs::read_to_string(&f) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()), Err(e) => Err(e.to_string()), Ok(s) => serde_json::from_str(&s).map_err(|_| format!("The list of numbers can’t be read: {}", f.display())) }
}
/// The next one, for this document. Asked again for the same document, it gives the same number.
static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(()); // two documents at the same moment never get the same number
pub fn take(dir: &Path, used: &[String], kind: &str, date: &str, id: &str) -> Res<String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let pre = format!("{}-{}-", prefix(kind).ok_or("That kind has no number")?, date.chars().take(4).collect::<String>()); let mut l = read(dir)?;
    if let Some((n, _)) = l.iter().find(|(n, v)| n.starts_with(&pre) && v.as_str() == Some(id)) { return Ok(n.clone()); }
    let most = l.keys().chain(used).filter_map(|n| n.strip_prefix(&pre)).filter(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())).filter_map(|r| r.parse::<u64>().ok()).max().unwrap_or(0);
    let no = format!("{pre}{:03}", most + 1); l.insert(no.clone(), json!(id)); write_json(&file(dir), &Value::Object(l))?; Ok(no)
}
/// One that you gave yourself.
pub fn claim(dir: &Path, no: &str, id: &str) -> Res<()> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = read(dir)?; match l.get(no) { Some(v) if v.as_str() == Some(id) => Ok(()), Some(_) => Err(format!("{no} is already used for another document")), None => { l.insert(no.into(), json!(id)); write_json(&file(dir), &Value::Object(l)) } }
}
