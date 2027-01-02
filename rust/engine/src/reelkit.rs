//! What a design kit says about reels: the formats, the fonts, the pictures and the rules for whoever writes them.
//! Everything in it is optional. Without a kit the built-in formats are used. No path in it can lead out of the kit's own folder.
use crate::{store::text, sys::{es, Res}};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::{Component, Path, PathBuf}};

pub(crate) const KINDS: [&str; 4] = ["flow", "pictures", "footage", "page"];
pub(crate) const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
pub(crate) const SOUNDS: [&str; 6] = ["mp3", "wav", "m4a", "ogg", "aac", "flac"];
const FONTS: [&str; 4] = ["woff2", "woff", "ttf", "otf"];
const WEIGHTS: [&str; 4] = ["light", "regular", "bold", "black"];
pub(crate) fn built_in() -> Vec<Value> { vec![
    json!({ "id": "film", "name": "Short film with a voice", "kind": "flow", "speech": "voice", "lang": "", "subs": "", "text": "box" }),
    json!({ "id": "skit", "name": "Skit, the characters speak", "kind": "flow", "speech": "clip", "lang": "", "subs": "", "text": "subtitle", "seconds": [20, 45], "shots": [4, 8], "cast": [] }),
    json!({ "id": "footage", "name": "Three trial reels from your clips", "kind": "footage", "speech": "clip", "lang": "", "subs": "", "text": "box" }),
] }
/// A file of the kit. Nothing outside it, whatever the path looks like, also not through a link.
pub(crate) fn inside(kit: &Path, p: &str, kinds: &[&str]) -> Res<PathBuf> {
    let bad = || format!("“{p}” isn’t a file inside the kit"); let r = Path::new(p); if p.trim().is_empty() || p.contains(':') || !r.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) || p.starts_with(['/', '\\']) { return Err(bad()); }
    let (home, f) = (fs::canonicalize(kit).map_err(es)?, fs::canonicalize(kit.join(r)).map_err(|_| format!("“{p}” isn’t there"))?); if !f.starts_with(&home) || !f.is_file() { return Err(bad()); } let e = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); if !kinds.contains(&e.as_str()) { return Err(format!("“{p}” has to be {}", kinds.join(", "))); } Ok(f)
}
/// Everything a page of the kit may load.
pub(crate) fn page_files() -> Vec<&'static str> { let mut l = vec!["html", "htm", "js", "mjs", "css", "json", "svg", "gif", "avif", "mp4", "webm", "txt"]; l.extend(PICTURES); l.extend(FONTS); l.extend(SOUNDS); l }
/// A folder of the kit, under the same rules as a file.
pub(crate) fn folder(kit: &Path, p: &str) -> Res<PathBuf> { let bad = || format!("“{p}” isn’t a folder inside the kit"); let r = Path::new(p); if p.trim().is_empty() || p.contains(':') || p.starts_with(['/', '\\']) || !r.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) { return Err(bad()); } let (home, f) = (fs::canonicalize(kit).map_err(es)?, fs::canonicalize(kit.join(r)).map_err(|_| bad())?); if f.starts_with(&home) && f.is_dir() { Ok(f) } else { Err(bad()) } }
fn read(f: &Path) -> Res<Option<Value>> { if !f.is_file() { return Ok(None); } let s = fs::read_to_string(f).map_err(es)?; serde_json::from_str(s.trim_start_matches('\u{feff}')).map(Some).map_err(|e| format!("{} can’t be read: {e}", f.file_name().unwrap_or_default().to_string_lossy())) }
fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map_or(&[], |l| l) }

/// The pictures of a kit that really are there, with what they show.
pub(crate) fn art(kit: Option<&Path>) -> Vec<Value> {
    let Some(k) = kit else { return vec![] }; let l = [k.join("art.json"), k.join("art").join("art.json")].iter().find_map(|f| read(f).ok().flatten()).unwrap_or_default(); let mut seen = vec![];
    l.as_array().into_iter().flatten().filter_map(|a| { let p = text(a, "file"); let p = if inside(k, p, &PICTURES).is_ok() { p.to_string() } else { format!("art/{p}") }; let f = inside(k, &p, &PICTURES).ok()?; if seen.contains(&f) { return None; } seen.push(f); let at = |x: &str| a[x].as_f64().filter(|n| (0.0..=1.0).contains(n)).unwrap_or(0.5); let n = text(a, "name"); Some(json!({ "file": p, "id": text(a, "id"), "name": if n.is_empty() { &p } else { n }, "mood": text(a, "mood"), "x": at("x"), "y": at("y"), "words": at("words") })) }).collect()
}
/// A picture's own mark. A picture that was swapped after the Yes isn't the one that was approved.
pub(crate) fn mark(f: &Path) -> Res<String> { Ok(Sha256::digest(fs::read(f).map_err(es)?).iter().take(12).map(|b| format!("{b:02x}")).collect()) }
/// The formats with everything they say. A reels.json that has any takes the place of the built-in ones.
pub(crate) fn all(kit: Option<&Path>) -> Res<(Value, Vec<Value>)> {
    let Some(k) = kit else { return Ok((json!({}), built_in())) }; let v = read(&k.join("reels.json"))?.unwrap_or_else(|| json!({})); let l: Vec<Value> = list(&v, "formats").to_vec(); if l.is_empty() { let mut l = built_in(); if art(kit).len() >= 6 { l.insert(1, json!({ "id": "pictures", "name": "Words over still pictures", "kind": "pictures", "speech": "none", "lang": "", "seconds": [25, 32], "shots": [6, 9] })); } return Ok((v, l)); } Ok((v, l))
}
/// A song of the kit, with its beats and the moment it is strongest, in seconds.
pub(crate) struct Song { pub file: PathBuf, pub beats: Vec<f64>, pub drop: Option<f64>, pub gain: f64 }
impl Song {
    /// Where in the song the video starts, so that the strongest moment falls on `turn`. Without one it starts on the first beat.
    pub fn offset(&self, turn: Option<f64>, whole: f64) -> f64 { let first = self.beats.first().copied().unwrap_or(0.0); match (self.drop, turn) { (Some(d), Some(t)) if d >= t && self.beats.last().is_none_or(|e| d - t + whole <= e + 1.0) => d - t, _ => first } }
    /// The nearest beat to a moment of the video, when one is near enough.
    pub fn snap(&self, t: f64, off: f64, reach: f64) -> f64 { self.beats.iter().map(|b| b - off).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs())).filter(|b| (b - t).abs() <= reach).unwrap_or(t) }
}
fn beats(kit: &Path, m: &Value) -> Res<Vec<f64>> { let p = text(m, "beats"); if p.is_empty() { return Ok(vec![]); } let v = read(&inside(kit, p, &["json"])?)?.unwrap_or_default(); let mut l: Vec<f64> = list(&v, "beats").iter().filter_map(|n| n.as_f64()).filter(|n| *n >= 0.0).collect(); if l.is_empty() { return Err(format!("“{p}” has no beats in it")); } l.sort_by(f64::total_cmp); Ok(l) }
fn song_mark(kit: &Path, m: &Value) -> Res<String> { let mut o = mark(&inside(kit, text(m, "file"), &SOUNDS)?)?; if !text(m, "beats").is_empty() { o += &mark(&inside(kit, text(m, "beats"), &["json"])?)?; } Ok(o) }
/// Which song of a format goes with this title: always the same one for the same title. Nothing when the format has no music.
pub(crate) fn pick(kit: &Path, f: &Value, title: &str) -> Res<Value> { let l = list(f, "music"); if l.is_empty() { return Ok(Value::Null); } let m = &l[Sha256::digest(title)[0] as usize % l.len()]; Ok(json!({ "file": m["file"], "beats": m["beats"], "drop": m["drop"], "gain": m["gain"], "mark": song_mark(kit, m)? })) }
pub(crate) fn song(kit: &Path, m: &Value) -> Res<Option<Song>> { if !m.is_object() { return Ok(None); } if song_mark(kit, m)? != text(m, "mark") { return Err(format!("The song “{}” changed after you approved it. Make the storyboard again", text(m, "file"))); } Ok(Some(Song { file: inside(kit, text(m, "file"), &SOUNDS)?, beats: beats(kit, m)?, drop: m["drop"].as_f64(), gain: m["gain"].as_f64().unwrap_or(0.0).clamp(-40.0, 6.0) })) }

/// For the screens: id, name, kind, and whether making one uses Flow credits.
pub fn formats(kit: Option<&Path>) -> Vec<Value> { all(kit).map(|x| x.1).unwrap_or_else(|_| built_in()).iter().filter(|f| fits(f).is_empty()).map(|f| json!({ "id": f["id"], "name": text(f, "name"), "kind": f["kind"], "speech": text(f, "speech"), "lang": text(f, "lang"), "subs": text(f, "subs"), "langs": list(f, "langs"), "credits": f["kind"] == "flow" })).collect() }
pub(crate) fn pair(v: &Value, k: &str, low: f64, high: f64) -> Option<(f64, f64)> { let l = list(v, k); let (a, b) = (l.first()?.as_f64()?, l.get(1)?.as_f64()?); (l.len() == 2 && a >= low && b <= high && a <= b).then_some((a, b)) }
pub(crate) fn fits(f: &Value) -> Vec<String> {
    let mut o = vec![]; let id = text(f, "id"); if !crate::store::ok_id(id) { o.push("needs an id of letters, numbers and dashes".into()); } if text(f, "name").trim().is_empty() { o.push("needs a name".into()); } let kind = text(f, "kind"); if !KINDS.contains(&kind) { o.push("needs a kind: flow, pictures, footage or page".into()); }
    let mut one = |k: &str, l: &[&str]| { let s = &f[k]; if !s.is_null() && s != "" && !s.as_str().is_some_and(|s| l.contains(&s)) { o.push(format!("has a {k} that isn’t known. Use {}", l.join(", "))); } }; one("speech", &["clip", "voice", "none"]); one("text", &["subtitle", "kinetic", "box"]);
    for (k, a, b) in [("seconds", 3.0, 90.0), ("shots", 1.0, if kind == "footage" { 40.0 } else { 12.0 })] { if !f[k].is_null() && pair(f, k, a, b).is_none() { o.push(format!("needs {k} as two numbers from {a} to {b}, the smaller one first")); } }
    for k in ["lang", "subs", "ending", "ending_subs", "place", "style", "rules", "page", "film", "times", "sfx"] { if !f[k].is_null() && !f[k].is_string() { o.push(format!("has a {k} that isn’t text")); } }
    if kind == "page" && text(f, "page").trim().is_empty() { o.push("needs a page".into()); } if !f["langs"].is_null() && !f["langs"].as_array().is_some_and(|l| l.iter().all(|x| x.as_str().is_some_and(|x| !x.is_empty() && x.len() <= 12 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')))) { o.push("has langs that isn’t a list of language codes".into()); } if !text(f, "film").chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { o.push("has a film that isn’t a short name of letters and numbers".into()); } if !f["voice"].is_null() && !f["voice"].is_string() && !f["voice"].is_object() { o.push("has a voice that isn’t a path, or one path for each language".into()); }
    if !f["music"].is_null() && !f["music"].as_array().is_some_and(|l| l.iter().all(|m| !text(m, "file").is_empty())) { o.push("has music that isn’t a list of songs, each with a file".into()); } if !f["extras"].is_null() && !f["extras"].is_boolean() { o.push("has extras that isn’t true or false".into()); } if !f["hashtags"].is_null() && f["hashtags"].as_u64().is_none_or(|n| n > 30) { o.push("has hashtags that isn’t a number up to 30".into()); }
    for c in list(f, "cast") { if text(c, "who").trim().is_empty() || text(c, "looks").trim().is_empty() { o.push("has somebody in the cast without who or looks".into()); } } if !f["cast"].is_null() && !f["cast"].is_array() { o.push("has a cast that isn’t a list".into()); } if !f["sign"].is_null() && !f["sign"].as_array().is_some_and(|l| l.len() <= 2 && l.iter().all(|s| s.as_str().is_some_and(|s| s.chars().count() <= 60))) { o.push("has a sign that isn’t a list of at most two short lines".into()); } o
}
/// What is wrong in a kit's reels.json and its pictures, in plain words. Nothing when all is well, or when the kit has none.
pub fn check(kit: Option<&Path>) -> Vec<String> {
    let Some(k) = kit else { return vec![] }; let v = match read(&k.join("reels.json")) { Ok(Some(v)) => v, Ok(None) => return vec![], Err(e) => return vec![e] }; let mut o = vec![]; if !v.is_object() { return vec!["reels.json has to be one object with formats in it".into()]; } if !v["formats"].is_null() && !v["formats"].is_array() { o.push("formats has to be a list".into()); } let l = list(&v, "formats"); let mut ids: Vec<&str> = vec![];
    for (i, f) in l.iter().enumerate() {
        let me = if text(f, "name").is_empty() { format!("Format {}", i + 1) } else { format!("“{}”", text(f, "name")) }; o.extend(fits(f).into_iter().map(|e| format!("{me} {e}"))); if ids.contains(&text(f, "id")) { o.push(format!("{me} has the same id as another format")); } ids.push(text(f, "id")); let n = art(kit).len(); if f["kind"] == "pictures" && n < 6 { o.push(format!("{me} needs at least 6 pictures in art.json. {n} can be used")); }
        for m in list(f, "music") { if let Err(e) = song_mark(k, m).and_then(|_| beats(k, m)) { o.push(format!("{me}, music: {e}")); } } if f["kind"] == "page" { if let Err(e) = inside(k, text(f, "page"), &["html", "htm"]) { o.push(format!("{me}, page: {e}")); } if !text(f, "times").is_empty() { if let Err(e) = inside(k, text(f, "times"), &["json"]) { o.push(format!("{me}, times: {e}")); } } if !text(f, "sfx").is_empty() { if let Err(e) = folder(k, text(f, "sfx")) { o.push(format!("{me}, sfx: {e}")); } } }
        for c in list(f, "cast") { let r = text(c, "ref"); if !r.is_empty() { if let Err(e) = inside(k, r, &PICTURES) { o.push(format!("{me}, the picture of {}: {e}", text(c, "who"))); } } } if !text(f, "subs").is_empty() && !text(f, "ending").is_empty() && text(f, "ending_subs").is_empty() { o.push(format!("{me} has a fixed ending but no ending_subs for the subtitles")); }
    }
    for k2 in ["font", "font_ar"] { match &v[k2] { Value::Null => {} Value::String(s) => if let Err(e) = inside(k, s, &FONTS) { o.push(format!("{k2}: {e}")); }, Value::Object(m) => for (w, p) in m { if !WEIGHTS.contains(&w.as_str()) { o.push(format!("{k2} has a weight “{w}”. Use {}", WEIGHTS.join(", "))); } else if let Err(e) = inside(k, p.as_str().unwrap_or(""), &FONTS) { o.push(format!("{k2}, {w}: {e}")); } }, _ => o.push(format!("{k2} has to be a path, or one path for each weight")) } }
    for f in [k.join("art.json"), k.join("art").join("art.json")] { match read(&f) { Err(e) => o.push(e), Ok(Some(l)) => for a in l.as_array().into_iter().flatten() { let p = text(a, "file"); if inside(k, p, &PICTURES).is_err() { if let Err(e) = inside(k, &format!("art/{p}"), &PICTURES) { o.push(format!("art.json: {e}")); } } }, _ => {} } } o
}
/// The fonts as the cutting table wants them: [{ file, family, weight }]. A font without an Arabic one of its own is used for both.
pub(crate) fn fonts(kit: Option<&Path>) -> Vec<(PathBuf, &'static str, &'static str)> {
    let (Some(k), Ok((v, _))) = (kit, all(kit)) else { return vec![] }; let mut o = vec![]; for (name, family) in [("font", "Kit"), ("font_ar", "KitArabic")] { match &v[name] { Value::String(s) => if let Ok(f) = inside(k, s, &FONTS) { o.push((f, family, "regular")); }, Value::Object(m) => for w in WEIGHTS { if let Some(f) = m.get(w).and_then(|p| p.as_str()).and_then(|p| inside(k, p, &FONTS).ok()) { o.push((f, family, w)); } }, _ => {} } } o
}
/// The kit's own rules, in full.
pub(crate) fn rules(kit: Option<&Path>) -> String { kit.and_then(|k| fs::read_to_string(k.join("REELS.md")).ok()).map(|s| s.trim_start_matches('\u{feff}').trim().to_string()).unwrap_or_default() }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn a_kit_says_what_is_wrong() {
        let d = std::env::temp_dir().join(format!("tokenling-reelkit-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let k = d.join("kit"); fs::create_dir_all(k.join("art")).unwrap(); fs::write(d.join("secret.jpg"), "x").unwrap(); fs::write(k.join("art/a.jpg"), "x").unwrap(); fs::write(k.join("f.woff2"), "x").unwrap();
        assert!(check(None).is_empty() && check(Some(&k)).is_empty()); assert_eq!(formats(None).iter().map(|f| (text(f, "id").to_string(), f["credits"] == true)).collect::<Vec<_>>(), [("film".to_string(), true), ("skit".into(), true), ("footage".into(), false)]);
        for p in ["../secret.jpg", "art/../../secret.jpg", "/secret.jpg", "C:/x.jpg", "\\\\server\\x.jpg", "", "art", "f.woff2"] { assert!(inside(&k, p, &PICTURES).is_err(), "{p}"); } assert!(inside(&k, "art/a.jpg", &PICTURES).is_ok());
        fs::write(k.join("art.json"), r#"[{"file":"a.jpg","x":7},{"file":"art/a.jpg"},{"file":"../secret.jpg"}]"#).unwrap(); let a = art(Some(&k)); assert_eq!((a.len(), &a[0]["file"], &a[0]["x"]), (1, &json!("art/a.jpg"), &json!(0.5)));
        fs::write(k.join("reels.json"), r#"{"font":{"bold":"f.woff2","fat":"f.woff2"},"font_ar":"../secret.jpg","formats":[{"id":"a b","name":"One","kind":"song"},{"id":"two","name":"Two","kind":"flow","seconds":[40,20],"cast":[{"who":"Ann","looks":"tall","ref":"../secret.jpg"}],"ending":"Bye","subs":"tr"}]}"#).unwrap(); let e = check(Some(&k)).join("\n"); for w in ["“One” needs an id", "“One” needs a kind", "weight “fat”", "font_ar: “../secret.jpg” isn’t a file inside the kit", "“Two” needs seconds", "the picture of Ann: “../secret.jpg” isn’t", "no ending_subs", "art.json: "] { assert!(e.contains(w), "{w} in\n{e}"); } assert!(formats(Some(&k)).is_empty());
        fs::write(k.join("reels.json"), "{").unwrap(); assert!(check(Some(&k))[0].contains("can’t be read")); fs::remove_dir_all(&d).unwrap();
    }
}
