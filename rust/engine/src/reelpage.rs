//! Reels that are a page of the kit: it plays by itself and can draw any moment exactly. Here it is opened in a hidden browser without a network,
//! filmed picture by picture, and given its voice, its effects and its music.
//! The page sets window.ready, a promise of { d: seconds, cuts: [seconds], sfx: [[time, id, decibels]] }, and window.seek(t).
use crate::{reelboard::{letters_for, tune}, reelkit::{folder, inside, mark, page_files, Song, SOUNDS}, reels::{Shared, Table, LONGEST, SHORTEST}, store::text, sys::{cut, es, Res}, view::{self, Open, Tab}};
use base64::Engine;
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashMap}, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Arc, Mutex}, thread, time::{Duration, Instant}};

fn list<'a>(v: &'a Value, k: &str) -> &'a [Value] { v[k].as_array().map_or(&[], |l| l) }
struct Stage { tab: Tab, _open: Open, door: Arc<Shared> }
impl Drop for Stage { fn drop(&mut self) { self.door.shut(); } }
impl Stage {
    fn open(kit: &Path, page: &str, which: &str) -> Res<(Stage, Value)> {
        let kit = fs::canonicalize(kit).map_err(es)?; inside(&kit, page, &["html", "htm"])?; let door = Shared::open(vec![], Some(kit))?; let (tab, open) = match view::sealed() { Ok(x) => x, Err(e) => { door.shut(); return Err(e); } }; let mut s = Stage { tab, _open: open, door };
        s.tab.ask("Emulation.setDeviceMetricsOverride", json!({ "width": 1080, "height": 1920, "deviceScaleFactor": 1, "mobile": false }))?; let to = format!("{}/kit/{}?v={which}", s.door.home(), page.replace('\\', "/")); s.tab.go(&to)?;
        let r = s.tab.js("Promise.race([Promise.resolve(window.ready).then((r) => r && typeof seek === 'function' ? { d: r.d, cuts: r.cuts, sfx: r.sfx } : null), new Promise((ok) => setTimeout(() => ok(null), 40000))])"); let r = r.unwrap_or_default(); if !r["d"].is_number() { let e = s.tab.errors.first().map(|e| format!(" It says: {}", cut(e, 140))).unwrap_or_default(); return Err(format!("The page {page} didn’t get ready.{e}")); } Ok((s, r))
    }
    fn at(&mut self, t: f64) -> Res<Vec<u8>> {
        self.tab.js(&format!("seek({t}), 1")).map_err(|_| format!("The page can’t draw the moment {t:.2}"))?; let p = self.tab.ask("Page.captureScreenshot", json!({ "format": "jpeg", "quality": 93, "optimizeForSpeed": true }))?; base64::engine::general_purpose::STANDARD.decode(text(&p, "data")).map_err(es)
    }
    fn seen(&self) -> Vec<String> { self.door.seen.lock().unwrap().iter().cloned().collect() }
}
/// A few moments of every cut: two of a short one, three of a long one.
pub(crate) fn moments(cuts: &[f64]) -> Vec<f64> { let mut l: Vec<f64> = cuts.windows(2).flat_map(|w| { let (a, d) = (w[0], w[1] - w[0]); if d < 2.0 { vec![a + d * 0.4, w[1] - 0.06] } else { vec![a + d * 0.22, a + d * 0.55, w[1] - 0.06] } }).filter(|t| *t >= 0.0).collect(); while l.len() > 60 { l = l.into_iter().step_by(2).collect(); } l }

/// What the page is made of: its length and cuts, what stands on it, and every file it uses with its mark.
pub(crate) fn read(kit: &Path, f: &Value, lang: &str, step: &dyn Fn(&str)) -> Res<Value> {
    step("Opening the page"); let (page, film) = (text(f, "page"), text(f, "film")); let film = if film.is_empty() { lang } else { film }; let (mut s, r) = Stage::open(kit, page, film)?; let d = r["d"].as_f64().unwrap_or(0.0); if !(SHORTEST..=LONGEST).contains(&d) { return Err(format!("The page is {d:.0} seconds long. It can be {SHORTEST} to {LONGEST}")); }
    let mut cuts: Vec<f64> = list(&r, "cuts").iter().filter_map(|n| n.as_f64()).filter(|t| *t > 0.05 && *t < d - 0.05).collect(); cuts.push(0.0); cuts.push(d); cuts.sort_by(f64::total_cmp); cuts.dedup_by(|a, b| (*a - *b).abs() < 0.05); let mut says = vec![];
    for t in moments(&cuts) { s.at(t)?; } for w in cuts.windows(2) { s.tab.js(&format!("seek({}), 1", w[1] - 0.06))?; let t = s.tab.js("document.body.innerText")?; says.push(cut(&t.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" "), 240)); }
    let (mut files, mut notes) = (s.seen(), vec![]); let (mut sfx, mut lost) = (vec![], vec![]); if let Some(dir) = f["sfx"].as_str().filter(|x| !x.is_empty()) { let known = sounds(kit, dir)?; for x in list(&r, "sfx") { let (Some(t), Some(id)) = (x[0].as_f64(), x[1].as_str()) else { continue }; match known.get(id) { Some((p, sync)) => sfx.push(json!({ "file": p, "at": (t - sync), "gain": x[2].as_f64().unwrap_or(0.0).clamp(-40.0, 12.0) })), None => if !lost.contains(&id.to_string()) { lost.push(id.to_string()); } } } } else if !list(&r, "sfx").is_empty() { notes.push("The page names sound effects, but the format has no sfx folder".into()); } if !lost.is_empty() { notes.push(format!("These sound effects aren’t in the kit and stay out: {}", lost.join(", "))); }
    // the voice is one file, or one for each line with the moments they start at
    let times = match text(f, "times") { "" => Value::Null, p => { let v: Value = serde_json::from_str(fs::read_to_string(inside(kit, p, &["json"])?).map_err(es)?.trim_start_matches('\u{feff}')).map_err(|e| format!("{p} can’t be read: {e}"))?; files.push(p.into()); v[film].clone() } }; let mut voice = vec![]; let form = f["voice"][lang].as_str().or(f["voice"].as_str()).unwrap_or("").replace("{lang}", film);
    if form.contains("{n}") { let l = if times["T"].is_array() { list(&times, "T") } else { list(&times, "starts") }; for (i, t) in l.iter().enumerate() { let p = form.replace("{n}", &i.to_string()); if let (Ok(_), Some(t)) = (inside(kit, &p, &SOUNDS), t.as_f64()) { voice.push(json!({ "file": p, "at": t })); } } if voice.is_empty() { return Err(format!("None of the voice files {form} is in the kit")); } if voice.len() < l.len() { notes.push(format!("{} of {} spoken lines have no voice file in the kit and stay silent", l.len() - voice.len(), l.len())); } } else if !form.is_empty() { inside(kit, &form, &SOUNDS)?; voice.push(json!({ "file": form, "at": 0.0 })); }
    files.extend(voice.iter().chain(&sfx).map(|x| text(x, "file").to_string())); files.sort(); files.dedup(); let files = files.into_iter().map(|p| Ok(json!({ "file": p, "mark": mark(&inside(kit, &p, &page_files())?)? }))).collect::<Res<Vec<_>>>()?;
    Ok(json!({ "page": page, "film": film, "seconds": d, "cuts": cuts, "says": says, "sfx": sfx, "voices": voice, "off": times["off"], "files": files, "notes": notes }))
}
/// Every sound of a folder by its name. A sounds.json in it may give other names, and the moment inside a sound that should meet the picture.
fn sounds(kit: &Path, dir: &str) -> Res<BTreeMap<String, (String, f64)>> {
    let home = folder(kit, dir)?; let mut o = BTreeMap::new(); let join = |p: &str| format!("{}/{p}", dir.trim_end_matches('/')); if let Some(v) = fs::read_to_string(home.join("sounds.json")).ok().and_then(|s| serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')).ok()) { for s in list(&v, "sounds") { let p = join(text(s, "file")); if !text(s, "id").is_empty() && inside(kit, &p, &SOUNDS).is_ok() { o.insert(text(s, "id").into(), (p, s["sync"]["at"].as_f64().unwrap_or(0.0))); } } if !o.is_empty() { return Ok(o); } }
    let mut go = vec![(home, String::new(), 0)]; while let Some((d, at, deep)) = go.pop() { for e in fs::read_dir(d).map_err(es)?.flatten() { let (p, n) = (e.path(), e.file_name().to_string_lossy().into_owned()); let rel = if at.is_empty() { n.clone() } else { format!("{at}/{n}") }; if p.is_dir() && deep < 3 { go.push((p, rel, deep + 1)); } else if inside(kit, &join(&rel), &SOUNDS).is_ok() { o.entry(p.file_stem().unwrap_or_default().to_string_lossy().into_owned()).or_insert((join(&rel), 0.0)); } } } Ok(o)
}
/// Nothing may have changed since the Yes.
fn same(kit: &Path, b: &Value) -> Res<()> { for f in list(b, "files") { let p = text(f, "file"); if inside(kit, p, &page_files()).and_then(|p| mark(&p)).ok().as_deref() != Some(text(f, "mark")) { return Err(format!("“{p}” changed after you approved it. Make the storyboard again")); } } Ok(()) }

/// A sheet of small pictures of the page, a few for every cut.
pub(crate) fn sheet(b: &Value, kit: &Path, to: &Path, step: &dyn Fn(&str)) -> Res<Vec<f64>> {
    same(kit, b)?; let cuts: Vec<f64> = list(b, "cuts").iter().filter_map(|n| n.as_f64()).collect(); let l = moments(&cuts); let (mut s, _) = Stage::open(kit, text(b, "page"), text(b, "film"))?; let mut t = Table::new(vec![])?; for (i, x) in l.iter().enumerate() { step(&format!("Picture {} of {}", i + 1, l.len())); t.all.give(i, s.at(*x)?); } t.call("gather", json!({ "times": l }), &|_| {})?; fs::write(to, t.take("sheet")?).map_err(es)?; Ok(l)
}
/// Films it. Several hidden browsers each take the next picture, and the encoder gets them in order. `part` films only a stretch, to try things out.
#[allow(clippy::too_many_arguments)]
pub(crate) fn film(b: &Value, kit: &Path, voice: Option<&PathBuf>, song: Option<Song>, part: Option<(f64, f64)>, file: &Path, cover: &Path, step: &dyn Fn(&str)) -> Res<Value> {
    same(kit, b)?; let whole = b["seconds"].as_f64().unwrap_or(0.0); let (from, to) = part.unwrap_or((0.0, whole)); let first = (from * 30.0).round() as usize; let n = (to * 30.0).round() as usize - first; let secs = n as f64 / 30.0; let begin = first as f64 / 30.0;
    let (mut files, mut at): (Vec<PathBuf>, HashMap<String, usize>) = (vec![], HashMap::new()); let mut take = |p: &str| -> Res<usize> { if let Some(i) = at.get(p) { return Ok(*i); } files.push(inside(kit, p, &SOUNDS)?); at.insert(p.into(), files.len() - 1); Ok(files.len() - 1) }; let near = |t: f64| t < secs && t > -20.0;
    let mut said = vec![]; if voice.is_none() { for v in list(b, "voices") { let t = v["at"].as_f64().unwrap_or(0.0) - begin; if near(t) { said.push(json!({ "i": take(text(v, "file"))?, "at": t.max(0.0), "from": (-t).max(0.0) })); } } } let mut sfx = vec![]; for v in list(b, "sfx") { let t = v["at"].as_f64().unwrap_or(0.0) - begin; if near(t) { sfx.push(json!({ "i": take(text(v, "file"))?, "at": t, "gain": v["gain"].as_f64().unwrap_or(0.0) - 5.9 })); } } // effects sit a little under the voice
    if let Some(v) = voice { files.push(v.clone()); said.push(json!({ "i": files.len() - 1, "at": 0.0, "from": begin })); } let music = match song { Some(s) => { let own = b["off"].as_f64(); tune(&s, &mut files, own.unwrap_or_else(|| s.offset(None, whole)) + begin, if own.is_some() { 0.03 } else { 0.5 }) } None => Value::Null }; let fonts = letters_for(Some(kit), &mut files);
    let cuts: Vec<f64> = list(b, "cuts").iter().filter_map(|n| n.as_f64()).collect(); let face = b["cover_at"].as_f64().unwrap_or_else(|| cuts.get(1).map_or(1.0, |c| c * 0.6)); let plan = json!({ "frames": n, "cover": { "frame": ((face - begin) * 30.0).clamp(0.0, n as f64 - 1.0) as usize, "text": text(b, "title") }, "fonts": fonts, "sound": { "secs": secs, "said": said, "sfx": sfx, "music": music } });
    let mut table = Table::new(files)?; let all = table.all.clone(); let (next, stop, wrong) = (AtomicUsize::new(0), AtomicBool::new(false), Mutex::new(None::<String>)); let hands = thread::available_parallelism().map_or(2, |c| (c.get() / 3).clamp(1, 4)); let known: Vec<&str> = list(b, "files").iter().map(|f| text(f, "file")).collect(); step("Opening the page");
    let r = thread::scope(|s| {
        for _ in 0..hands { s.spawn(|| { let work = || -> Res<()> { let (mut g, r) = Stage::open(kit, text(b, "page"), text(b, "film"))?; if (r["d"].as_f64().unwrap_or(0.0) - whole).abs() > 0.02 { return Err("The page has another length now. Make the storyboard again".into()); } loop { let i = next.fetch_add(1, SeqCst); if i >= n || stop.load(SeqCst) { break; } while all.behind(i) > 40 { if stop.load(SeqCst) { return Ok(()); } thread::sleep(Duration::from_millis(5)); } all.give(i, g.at((first + i) as f64 / 30.0 + 1.0 / 60.0)?); } if let Some(x) = g.seen().iter().find(|x| !known.contains(&x.as_str())) { return Err(format!("The page used “{x}”, which wasn’t part of the storyboard. Make the storyboard again")); } Ok(()) }; if let Err(e) = work() { wrong.lock().unwrap().get_or_insert(e); stop.store(true, SeqCst); all.stop(); } }); }
        let r = table.shoot("filmed", &plan, file, cover, &|p| step(&format!("Filming the page, {p}"))); stop.store(true, SeqCst); r
    }); if let Some(e) = wrong.into_inner().unwrap() { for f in [file, cover] { let _ = fs::remove_file(f); } return Err(e); } r
}
/// Waits for one picture. Nothing when the filming stopped.
pub(crate) fn frame(all: &Shared, i: usize) -> Option<Vec<u8>> { let from = Instant::now(); loop { if let Some(b) = all.frames.lock().unwrap().remove(&i) { all.used.fetch_max(i, SeqCst); return Some(b); } if all.ended() || from.elapsed() > Duration::from_secs(100) { return None; } thread::sleep(Duration::from_millis(3)); } }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn a_sheet_shows_every_cut() { let l = moments(&[0.0, 1.0, 4.0]); assert_eq!(l.len(), 5); assert!(l[1] < 1.0 && l[2] > 1.0 && l[4] < 4.0); assert!(moments(&(0..200).map(f64::from).collect::<Vec<_>>()).len() <= 60); }
}
