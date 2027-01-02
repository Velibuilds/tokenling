//! The pictures of a post. The words come from post.json, the design from a kit: the person's own folder, or the one built in here.
//! A hidden Chrome or Edge lays them out with no way to the internet. Words that don't fit are an error, never a picture with half a sentence.
use crate::{store::text, sys::*, view::{self, Tab}};
use base64::{engine::general_purpose::STANDARD, Engine};
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::{fs, path::{Path, PathBuf}, sync::LazyLock, thread::sleep, time::{Duration, Instant}};
macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }

const CSS: &str = include_str!("../kit/kit.css"); const JS: &str = include_str!("../kit/kit.js"); const GUIDE: &str = include_str!("../kit/guide.md");
/// Only for a computer with none of the usual fonts. It has Latin and Turkish letters.
const FONT: &[u8] = include_bytes!("../../../fonts/monob.ttf");
/// What the page may load: only what is written inside it.
const SHUT: &str = r#"<meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:">"#;
const LONGEST: usize = 600;
/// The slides of the built-in kit, what each one needs, and the other names the same thing has in a person's own kit.
const SLIDES: [(&str, &[&str]); 10] = [("cover", &["title"]), ("step", &["title", "body"]), ("list", &["title"]), ("versus", &["before", "after"]), ("number", &["number", "text"]), ("quote", &["text"]), ("photo", &["photo"]), ("end", &["title"]), ("story", &["title"]), ("reel", &["title"])];
const SAME: [(&str, &str); 3] = [("note", "quote"), ("goals", "list"), ("project", "photo")];
/// ground, ink, front of the ribbon, back of the ribbon
const LOOKS: [(&str, [&str; 4]); 4] = [("field", ["#0c5a3c", "#ffffff", "#ffd21f", "#ff8fb6"]), ("brick", ["#ffc4d3", "#2b0710", "#d8281a", "#ff9838"]), ("day", ["#e4eaf0", "#12161c", "#1c46f2", "#86c5ff"]), ("night", ["#131a2e", "#f3f5fa", "#ff6a3c", "#ffc9ae"])];
const PARTS: [&str; 4] = ["ground", "ink", "front", "back"];

fn slides(post: &Value) -> &[Value] { post["slides"].as_array().map_or(&[], |a| a) }
/// Words, also when a number was written without quotes.
fn words(v: &Value) -> Option<String> { match v { Value::String(s) => Some(s.trim().into()), Value::Number(n) => Some(n.to_string()), _ => None } }
fn lang(post: &Value) -> &str { match text(post, "lang") { "" => "en", l => l } }
fn kind(s: &Value) -> &str { let t = text(s, "t"); SAME.iter().find(|x| x.0 == t).map_or(t, |x| x.1) }

/// What is wrong with a post for the built-in kit, in plain words. Empty means it can be drawn, as long as the words fit.
pub fn check(post: &Value) -> Vec<String> { check_kit(None, post) }
/// The same for a kit of their own, with its templates and colours.
pub fn check_kit(kit: Option<&Path>, post: &Value) -> Vec<String> {
    let mut bad = vec![]; let l = slides(post); if l.is_empty() { return vec!["The post has no slides".into()]; } if l.len() > 20 { bad.push("A post can have 20 slides at most".into()); }
    if !["en", "tr", "ar"].contains(&lang(post)) { bad.push("The language has to be en, tr or ar".into()); }
    let own = kit.map(Limits::read); let (names, colors) = own.as_ref().map_or((vec![], vec![]), |k| (k.templates.clone(), k.colors.clone()));
    let color = |v: &Value, at: &str, bad: &mut Vec<String>| { let c = text(v, "color"); if !c.is_empty() && !colors.is_empty() && !colors.iter().any(|x| x == c) { bad.push(format!("{at}there is no color called {}, use {}", cut(c, 30), colors.join(", "))); } };
    if own.is_some() { color(post, "The post: ", &mut bad); } else if let Err(e) = look(post) { bad.push(e); }
    for (i, s) in l.iter().enumerate() {
        let at = format!("Slide {}: ", i + 1); let mut say = |m: String| bad.push(format!("{at}{m}")); let t = if own.is_some() { text(s, "t") } else { kind(s) }; if !s.is_object() { say("it isn’t a slide".into()); continue; }
        let known = if own.is_some() { names.is_empty() || names.iter().any(|n| n == t) } else { SLIDES.iter().any(|x| x.0 == t) };
        if !known { say(format!("there is no template called {}", if t.is_empty() { "nothing".into() } else { format!("“{}”", cut(t, 30)) })); continue; }
        let mut all = vec![]; gather(s, &mut all); if all.iter().any(|w| w.contains('—')) { say("it has a long dash, write it as two sentences".into()); } if all.iter().any(|w| w.chars().count() > LONGEST) { say("there is far too much text".into()); }
        if let Some(p) = s.get("photo").filter(|p| !p.is_null() && *p != "") { if let Err(e) = inside(p.as_str().unwrap_or("//")) { say(e); } }
        if own.is_some() { color(s, &at, &mut bad); continue; }
        for f in SLIDES.iter().find(|x| x.0 == t).unwrap().1 { if words(&s[*f]).unwrap_or_default().is_empty() { say(format!("the {f} is missing")); } }
        if t == "list" { let n = s["items"].as_array().map_or(0, |a| a.len()); if !(2..=5).contains(&n) || s["items"].as_array().unwrap().iter().any(|x| words(x).unwrap_or_default().is_empty()) { say("a list needs 2 to 5 lines of text".into()); } }
        if t == "number" && words(&s["number"]).is_some_and(|n| n.chars().count() > 8) { say("the number can have 8 characters at most".into()); }
        re!(BLANK, r"\[[^\]]{2,}\]"); if all.iter().any(|w| BLANK.is_match(w)) { say("there is still a [blank] to fill in".into()); }
    }
    bad
}
fn gather(v: &Value, out: &mut Vec<String>) { match v { Value::Object(o) => o.iter().filter(|(k, _)| *k != "photo").for_each(|(_, v)| gather(v, out)), Value::Array(a) => a.iter().for_each(|v| gather(v, out)), _ => out.extend(words(v)) } }
/// A photo is a file beside the post: no address, no drive, no way up.
fn inside(p: &str) -> Res<()> { let q = p.replace('\\', "/"); if q.contains("//") || q.contains(':') { return Err("a photo has to be a file in the post’s own folder, not an address".into()); } if q.starts_with('/') || q.starts_with('~') || q.split('/').any(|x| x == "..") || q.contains('\0') { return Err("the photo is outside the post’s own folder".into()); } Ok(()) }
/// The photo itself, written into the page. Where the path really ends counts, so a link to somewhere else doesn't help.
fn photo(dir: &Path, p: &str) -> Res<String> {
    inside(p)?; let top = fs::canonicalize(dir).map_err(es)?; let f = fs::canonicalize(top.join(p.replace('\\', "/"))).map_err(|_| format!("there is no photo called {}", cut(p, 80)))?; if !f.starts_with(&top) { return Err("the photo is outside the post’s own folder".into()); }
    if fs::metadata(&f).map_err(es)?.len() > 40_000_000 { return Err("the photo is larger than 40 MB".into()); } let b = fs::read(&f).map_err(|_| format!("{} can’t be read", cut(p, 80)))?;
    let t = match &b[..] { [0x89, b'P', b'N', b'G', ..] => "png", [0xff, 0xd8, 0xff, ..] => "jpeg", [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp", [b'G', b'I', b'F', b'8', ..] => "gif", _ => return Err(format!("{} isn’t a photo this can use. PNG, JPG and WebP work", cut(p, 80))) }; Ok(format!("data:image/{t};base64,{}", STANDARD.encode(b)))
}

fn rgb(c: &str) -> Option<[f64; 3]> { re!(HEX, r"^#[0-9a-fA-F]{6}$"); HEX.is_match(c).then(|| [1, 3, 5].map(|i| u8::from_str_radix(&c[i..i + 2], 16).unwrap() as f64)) }
/// How far apart two colours are for the eye, from 1 to 21.
fn apart(a: &str, b: &str) -> f64 { let l = |c: &str| { let [r, g, b] = rgb(c).unwrap_or_default().map(|x| { let x = x / 255.0; if x <= 0.03928 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }); 0.2126 * r + 0.7152 * g + 0.0722 * b }; let (a, b) = (l(a), l(b)); (a.max(b) + 0.05) / (a.min(b) + 0.05) }
fn clearest(on: &str, of: &[&str]) -> String { of.iter().max_by(|a, b| apart(a, on).total_cmp(&apart(b, on))).unwrap().to_string() }
/// The colours: a set by name in `color`, and on top of it the account's own in `colors`. What isn't given is made to match.
fn look(post: &Value) -> Res<[String; 5]> {
    let c = &post["colors"]; let own = |k: &str| match &c[k] { Value::String(s) if !s.is_empty() => if rgb(s).is_some() { Ok(Some(s.clone())) } else { Err(format!("The color for {k} has to look like #1a2b3c")) }, Value::Null | Value::String(_) => Ok(None), _ => Err(format!("The color for {k} has to look like #1a2b3c")) };
    let mut given = vec![]; for p in PARTS { given.push(own(p)?); } let any = given.iter().any(Option::is_some); let name = text(post, "color"); let set = match LOOKS.iter().find(|l| l.0 == name) { Some(l) => l.1, None if name.is_empty() || any => LOOKS[0].1, None => return Err(format!("There is no color called {}, use {}", cut(name, 30), LOOKS.map(|l| l.0).join(", "))) };
    let ground = given[0].clone().unwrap_or(set[0].into()); let ink = given[1].clone().unwrap_or_else(|| if given[0].is_some() { clearest(&ground, &["#111111", "#ffffff"]) } else { set[1].into() }); let front = given[2].clone().unwrap_or(set[2].into());
    let back = given[3].clone().unwrap_or_else(|| if given[2].is_some() { let f = rgb(&front).unwrap(); let to = if apart(&front, "#ffffff") > 2.2 { 255.0 } else { 0.0 }; format!("#{}", f.map(|x| format!("{:02x}", (x * 0.55 + to * 0.45) as u8)).concat()) } else { set[3].into() });
    if apart(&ground, &ink) < 4.0 { return Err("The color of the words is too close to the background to read".into()); } if apart(&ground, &front) < 1.25 { return Err("The front of the ribbon has the same color as the background".into()); }
    let on = clearest(&front, &[&ink, &ground]); let on = if apart(&on, &front) < 4.5 { clearest(&front, &["#111111", "#ffffff"]) } else { on }; Ok([ground, ink, front, back, on])
}

/// What a kit of their own allows. Its build script says it; the page is asked again once it is open.
struct Limits { templates: Vec<String>, colors: Vec<String>, color: String }
impl Limits {
    fn read(dir: &Path) -> Limits {
        let s = fs::read_to_string(dir.join("scripts/build.py")).unwrap_or_default(); let set = |n: &str| Regex::new(&format!(r"(?m)^{n}\s*=\s*[\{{\[\(]([^\}}\]\)]*)")).unwrap().captures(&s).map(|c| { re!(WORD, r#"["']([^"']+)["']"#); WORD.captures_iter(&c[1]).map(|w| w[1].to_string()).collect::<Vec<_>>() }).unwrap_or_default();
        re!(FIRST, r#"get\("color",\s*"([^"]+)"\)"#); let colors = set("COLORS"); Limits { templates: set("TEMPLATES"), color: FIRST.captures(&s).map(|c| c[1].to_string()).or_else(|| colors.first().cloned()).unwrap_or_default(), colors }
    }
}
/// The week of the year the post goes out in, 1 to 52.
fn week(post: &Value) -> u32 { let d = text(post, "due").get(..10).and_then(|d| d.parse::<NaiveDate>().ok()).or_else(|| post["at"].as_i64().and_then(|m| Local.timestamp_millis_opt(m).single()).map(|t| t.date_naive())).unwrap_or_else(|| Local::now().date_naive()); d.iso_week().week().min(52) }

/// Writes 1.png, 2.png and so on into `out`, the post's own folder, where its photos are too. All of them, or none.
pub fn draw(kit: Option<&Path>, post: &Value, out: &Path) -> Res<Vec<PathBuf>> {
    let bad = check_kit(kit, post); if !bad.is_empty() { return Err(bad.join(". ")); } fs::create_dir_all(out).map_err(es)?;
    let mut list = vec![]; for (i, s) in slides(post).iter().enumerate() { let mut s = s.clone(); if let Some(p) = s["photo"].as_str().map(String::from) { if p.is_empty() { s.as_object_mut().unwrap().shift_remove("photo"); } else { s["photo"] = json!(photo(out, &p).map_err(|e| format!("Slide {}: {e}", i + 1))?); } } list.push(s); }
    let html = match kit { Some(k) => theirs(k, post, list)?, None => ours(post, list)? };
    struct Own(PathBuf); impl Drop for Own { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } } let own = Own(std::env::temp_dir().join(format!("tokenling-draw-{}-{}", std::process::id(), dice(10)))); fs::create_dir_all(&own.0).map_err(es)?; let f = own.0.join("post.html"); fs::write(&f, html).map_err(es)?;
    let (mut t, open) = view::alone()?; let r = t.ask("Page.navigate", json!({ "url": file_url(&f) }))?; if !text(&r, "errorText").is_empty() { return Err("The pictures couldn’t be drawn: the page didn’t open".into()); }
    let pics = if kit.is_some() { shoot_theirs(&mut t, slides(post)) } else { shoot_ours(&mut t, slides(post)) }; let wrong = std::mem::take(&mut t.errors); drop(t); drop(open);
    let pics = pics.map_err(|e| match wrong.iter().find(|w| w.starts_with("Uncaught")) { Some(w) if kit.is_some() => format!("{e}. The design kit says: {w}"), _ => e })?;
    // Written beside the old ones first, so a picture that was there stays whole when the disk is full.
    let mut files = vec![]; for (i, b) in pics.iter().enumerate() { let f = out.join(format!("{}.png", i + 1)); fs::write(f.with_extension("png.new"), b).map_err(es)?; files.push(f); } for f in &files { rename_over(&f.with_extension("png.new"), f)?; } Ok(files)
}
/// Waits until the page says it is ready. Right after it opens there may be nothing to ask yet.
fn ready(t: &mut Tab, code: &str) -> Res<()> { let from = Instant::now(); loop { if t.js(code).is_ok_and(|v| v == true) { return Ok(()); } if t.closed || from.elapsed() > Duration::from_secs(30) { return Err("The pictures couldn’t be drawn: the page never got ready".into()); } sleep(Duration::from_millis(60)); } }
fn strings(v: &Value) -> Vec<String> { v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
/// The bytes of a picture, when it is really one of this size.
fn png(b64: &str, n: usize, tall: Option<u32>) -> Res<Vec<u8>> { let b = STANDARD.decode(b64).map_err(es)?; let at = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap())); if !b.starts_with(&[0x89, b'P', b'N', b'G']) || at(16) != Some(1080) || tall.is_some_and(|h| at(20) != Some(h)) { return Err(format!("Slide {n} came out in the wrong size")); } Ok(b) }
fn page(v: &Value) -> String { v.to_string().replace('<', "\\u003c") }

fn ours(post: &Value, list: Vec<Value>) -> Res<String> {
    let l: Vec<Value> = list.iter().map(|s| { let mut o = Map::new(); for (k, v) in s.as_object().unwrap() { let v = match v { Value::Array(a) => json!(a.iter().filter_map(words).collect::<Vec<_>>()), v => match words(v) { Some(w) if !w.is_empty() => json!(w), _ => continue } }; o.insert(k.clone(), v); } o.insert("t".into(), json!(kind(s))); Value::Object(o) }).collect();
    let c = look(post)?; let css: String = PARTS.iter().chain(&["onfront"]).zip(&c).map(|(k, v)| format!("--{k}:{v};")).collect();
    Ok(format!("<!DOCTYPE html><html><head>{SHUT}<style>@font-face{{font-family:Kit;src:url(data:font/ttf;base64,{})}}:root{{{css}}}{CSS}</style></head><body><script id=\"post\" type=\"application/json\">{}</script><script>{JS}</script></body></html>", STANDARD.encode(FONT), page(&json!({ "lang": lang(post), "name": cut(text(post, "name").trim(), 40), "slides": l }))))
}
fn shoot_ours(t: &mut Tab, l: &[Value]) -> Res<Vec<Vec<u8>>> {
    ready(t, "!!window.kit")?; let bad = strings(&t.js("kit.ready()")?); if !bad.is_empty() { return Err(bad.join(". ")); } let mut out = vec![];
    for (i, s) in l.iter().enumerate() { let h = if matches!(kind(s), "story" | "reel") { 1920 } else { 1350 }; t.ask("Emulation.setDeviceMetricsOverride", json!({ "width": 1080, "height": h, "deviceScaleFactor": 1, "mobile": false }))?; t.js(&format!("(async()=>{{kit.show({i});await Promise.all([...document.querySelectorAll('.pic')].map(e=>{{const m=new Image();m.src=getComputedStyle(e).backgroundImage.slice(5,-2);return m.decode()}}));await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)))}})()"))?; let p = t.ask("Page.captureScreenshot", json!({ "format": "png", "clip": { "x": 0, "y": 0, "width": 1080, "height": h, "scale": 1 } }))?; out.push(png(text(&p, "data"), i + 1, Some(h))?); } Ok(out)
}

/// The same page the kit's own build script makes, from the same files.
fn theirs(dir: &Path, post: &Value, mut list: Vec<Value>) -> Res<String> {
    let r = |n: &str| fs::read_to_string(dir.join("assets").join(n)).map_err(|_| format!("The design kit {} has no assets/{n}", base(&dir.to_string_lossy()))); let k = Limits::read(dir); let color = Some(text(post, "color")).filter(|c| !c.is_empty()).unwrap_or(&k.color);
    for s in &mut list { let o = s.as_object_mut().unwrap(); if o.get("color").is_some_and(|c| c == "" || c.is_null()) { o.shift_remove("color"); } }
    let lap = post["lap"].as_u64().filter(|n| (1..=52).contains(n)).unwrap_or(week(post) as u64); let p = json!([{ "id": slug(text(post, "id"), 40, "post"), "name": text(post, "title"), "lap": lap, "lang": lang(post), "color": color, "slides": list }]);
    Ok(format!("<!DOCTYPE html><html lang=\"en\"><head>{SHUT}<title>Post</title><style id=\"fonts\">{}</style><style id=\"board\">{}</style><style>{}</style></head><body><div class=\"bar\"><button id=\"save\"></button></div><main></main><script id=\"posts\" type=\"application/json\">{}</script><script>{}</script><script>{}</script></body></html>", r("fonts.css")?, r("board.css")?, r("page.css").unwrap_or_default(), page(&p), r("board.js")?, r("app.js")?))
}
fn shoot_theirs(t: &mut Tab, l: &[Value]) -> Res<Vec<Vec<u8>>> {
    ready(t, "!!window.kit&&document.body.dataset.ready==='1'")?;
    let odd = strings(&t.js("typeof T==='object'?kit.posts()[0].slides.map(s=>s.t).filter(t=>!Object.hasOwn(T,t)):[]")?); if let Some(o) = odd.first() { return Err(format!("The design kit has no template called “{}”", cut(o, 30))); }
    // Its notes start with the post's id; people know slides by their number.
    let bad: Vec<String> = strings(&t.js("kit.problems()")?).iter().map(|s| { re!(SLIDE, r"^.*?\bslide (\d+): (.*)$"); SLIDE.captures(s).map_or(s.clone(), |c| { let (n, w) = (&c[1], &c[2]); match w.strip_prefix("Too long: ") { Some(f) => format!("Slide {n}: the {} is too long to fit", f.replace(", ", " and the ")), None => format!("Slide {n}: {w}") } }) }).collect(); if !bad.is_empty() { return Err(bad.join(". ")); }
    let mut out = vec![]; for (i, s) in l.iter().enumerate() { let v = t.js(&format!("kit.png(kit.posts()[0],{i})")).map_err(|_| format!("Slide {} couldn’t be drawn with this design kit", i + 1))?; out.push(png(v.as_str().unwrap_or("").split(',').nth(1).unwrap_or(""), i + 1, matches!(text(s, "t"), "story" | "reel").then_some(1920))?); } Ok(out)
}

/// The templates and rules for whoever writes the posts. From a kit of their own it is its SKILL.md, without the parts about running scripts.
pub fn guide(kit: Option<&Path>) -> String {
    let Some(s) = kit.and_then(|k| fs::read_to_string(k.join("SKILL.md")).ok()) else { return GUIDE.into() }; let s = s.replace("\r\n", "\n"); let s = s.strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")).map_or(&s[..], |x| x.1);
    let mut parts = vec![String::new()]; for l in s.lines() { if l.starts_with("## ") { parts.push(String::new()); } let p = parts.last_mut().unwrap(); p.push_str(l); p.push('\n'); }
    format!("{}\n\nThe app draws the pictures and posts them. Only write the post: lang, title, color, caption and slides. A photo is the name of a file in the post’s own folder.\n", parts.iter().filter(|p| !p.contains("scripts/")).map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_photo_stays_in_its_folder() { for p in ["../a.png", "a\\..\\..\\b.png", "/a.png", "\\\\pc\\a.png", "C:a.png", "http://x.example/a.png", "~/a.png"] { assert!(inside(p).is_err(), "{p}"); } for p in ["a.png", "pics/a b.jpg", "صورة.png", "a..b.png"] { assert!(inside(p).is_ok(), "{p}"); } }
    #[test] fn the_week_it_goes_out() { assert_eq!(week(&json!({ "due": "2027-01-05T18:00" })), 1); assert_eq!(week(&json!({ "due": "2026-12-31T18:00" })), 52); assert_eq!(week(&json!({ "due": "2027-03-10" })), 10); assert!((1..=52).contains(&week(&json!({ "due": "soon" })))); }
    #[test] fn colors_can_be_read() { for (n, _) in LOOKS { let [g, i, f, b, on] = look(&json!({ "color": n })).unwrap(); assert!(apart(&g, &i) > 7.0 && apart(&f, &on) > 4.5 && b != f, "{n}"); } let c = look(&json!({ "colors": { "ground": "#ffffff", "front": "#ffe100" } })).unwrap(); assert_eq!((&c[1][..], &c[4][..]), ("#111111", "#111111")); assert!(look(&json!({ "colors": { "ink": "red" } })).is_err()); assert!(look(&json!({ "colors": { "ink": 5 } })).is_err()); }
    #[test] fn problems_in_plain_words() { assert!(check(&json!({ "slides": [{ "t": "cover", "title": "Hi" }, { "t": "goals", "title": "A", "items": ["b", 3] }] })).is_empty()); assert_eq!(check(&json!({ "lang": "de", "slides": [{ "t": "step", "title": "Hi" }, 5, {}] })).len(), 4); assert!(check(&json!({})).len() == 1); }
    #[test] fn the_guide_names_every_slide() { for (t, f) in SLIDES { assert!(GUIDE.contains(&format!("| `{t}` | {}", f[0])), "{t}"); } assert!(GUIDE.lines().all(|l| !l.contains('—'))); }
}
