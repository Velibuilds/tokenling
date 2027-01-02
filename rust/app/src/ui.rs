//! The windows: one window with everything in it, or cards on the desktop. Everything here runs on the one thread that `on` feeds,
//! and no lock is held while a window is asked for something.
use crate::{app, desk, menu, some, st, soon, tr_err};
use engine::{board, channels::MAINID, settings, store::text, sys::millis};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, path::Path, sync::atomic::{AtomicBool, Ordering::SeqCst}, thread, time::Duration};
use tauri::{Emitter, EventTarget, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Claude is the only card that is always there. The pipeline and Your yes come by themselves, the rest when you ask. With each the height it starts with.
pub const CARDS: [(&str, &str, f64); 9] = [("claude", "Everything", 340.0), ("pipe", "The pipeline", 360.0), ("yes", "Your yes", 388.0), ("chan", "Channels", 520.0), ("clients", "Clients", 430.0), ("stats", "Usage", 320.0), ("music", "Music", 260.0), ("notes", "Decisions", 314.0), ("phone", "Phone and tablet", 300.0)];
const OWN: [&str; 2] = ["pipe", "yes"];
const W: f64 = 650.0;
const GAP: f64 = 26.0;
const TALLEST: f64 = 1054.0;
pub const LOOKS: [(&str, &str, &str); 4] = [("pixel", "Pixel", "Clay, chunky and a bit silly"), ("glass", "Frosted glass", "Dark glass, your desktop blurred behind it"), ("liquid", "Liquid glass", "Bright, round and see-through"), ("paper", "Paper", "Black ink on cream, with a sticker or two")];
pub fn name(c: &str) -> Option<&'static str> { CARDS.iter().find(|x| x.0 == c).map(|x| x.1) }
pub fn chosen(root: &Path) -> String { let l = settings::read(root).get("look").and_then(|l| l.as_str()).unwrap_or("").to_string(); if LOOKS.iter().any(|x| x.0 == l) { l } else { "pixel".into() } }

#[derive(Default, Clone)]
struct Spot { at: f64, col: Option<usize>, xy: Option<(f64, f64)> }
pub struct Ui {
    window: bool, pub look: String, within: Vec<String>, asked: Vec<String>, spots: HashMap<String, Spot>, high: HashMap<String, f64>, pub mem: board::Memory, pipe: Vec<Value>, last: Option<Value>, told: String, begun: bool, gone: bool, lifted: bool, topped: bool, till: u64, placing: u64, menu_at: u64,
    pub chan: String, known: Option<HashSet<String>>, busy: HashMap<String, bool>, now: String, all: String, me: String, signed: String, moon: Option<String>, bounds: HashMap<String, Value>,
}
impl Ui { pub fn new(window: bool, look: String, asked: Vec<String>) -> Self { Ui { window, look, asked, high: CARDS.iter().map(|c| (c.0.to_string(), c.2)).collect(), moon: desk::moon(), within: vec![], spots: Default::default(), mem: Default::default(), pipe: vec![], last: None, told: String::new(), begun: false, gone: false, lifted: false, topped: false, till: 0, placing: 0, menu_at: 0, chan: String::new(), known: None, busy: Default::default(), now: String::new(), all: String::new(), me: String::new(), signed: String::new(), bounds: Default::default() } } }
static MENU: AtomicBool = AtomicBool::new(false);

/// Does something with the windows, after whatever is already in line.
pub fn on(f: impl FnOnce() + Send + 'static) { if let Some(s) = crate::S.get() { let _ = s.jobs.send(Box::new(f)); } }
fn u<T>(f: impl FnOnce(&mut Ui) -> T) -> T { f(&mut st().ui.lock().unwrap()) }
fn win(l: &str) -> Option<WebviewWindow> { app().get_webview_window(l) }
fn cards() -> Vec<(&'static str, WebviewWindow)> { CARDS.iter().filter_map(|c| Some((c.0, win(c.0)?))).collect() }
pub fn one_win() -> bool { u(|u| u.window) }
pub fn up(c: &str) -> bool { if one_win() { u(|u| u.within.iter().any(|x| x == c)) } else { win(c).is_some() } }
pub fn sorry(e: &str) { use tauri_plugin_dialog::DialogExt; app().dialog().message(format!("{}.", e.trim_end_matches('.'))).title("Tokening").show(|_| {}); }

/// News for the pages with these names: a card, "wall" for the board, "window" for the one window itself.
pub fn send(to: &[&str], ch: &str, d: &Value) {
    let v = json!({ "to": to, "ch": ch, "d": d }); if win("studio").is_some() { let _ = app().emit_to(EventTarget::webview_window("studio"), "live", &v); }
    for c in to { if *c != "window" && win(c).is_some() { let _ = app().emit_to(EventTarget::webview_window(*c), "live", &v); } }
}
fn phone(ch: &str, d: &Value) { if let Some(p) = st().phone.get() { p.send(ch, d); } }

// ---- what goes on in your folder
pub fn with_pipe(mut s: Value) -> Value { s["pipe"] = json!(u(|u| u.pipe.clone())); s }
/// A notification, only when you aren't looking at Tokening anyway.
fn ring(title: &str, body: &str, to: Value) {
    let s = st(); if s.core.demo() || settings::read(&s.real).get("notify") == Some(&json!(false)) || focused() { return; }
    let b = engine::clients::flat(&body.replace("**", "").replace('`', ""), 180); desk::notify(title, &b, move || { let to = to.clone(); on(move || if one_win() { open_studio(); soon(300, move || send(&["window"], "go", &to)); } else { lift(); }) });
}
fn focused() -> bool { app().webview_windows().values().any(|w| w.is_focused().unwrap_or(false)) }
pub fn push(d: Value) {
    if !st().core.demo() { let l: Vec<(String, String)> = d["approvals"].as_array().into_iter().flatten().map(|a| (text(a, "id").to_string(), text(a, "title").to_string())).collect(); let new: Vec<String> = u(|u| { let n = u.known.as_ref().map(|k| l.iter().filter(|a| !k.contains(&a.0)).map(|a| a.1.clone()).collect()).unwrap_or_default(); u.known = Some(l.iter().map(|a| a.0.clone()).collect()); n });
        if !new.is_empty() { ring("Needs your yes", &if new.len() == 1 { new[0].clone() } else { format!("{} things are waiting for you", new.len()) }, json!({ "t": "chat", "id": MAINID })); } }
    if let Some(t) = d["tasks"].as_array().into_iter().flatten().rfind(|t| t["cut"] == json!(true) && engine::login::needed(text(t, "step"))) { check_login(text(t, "step"), text(t, "id")); }
    phone("data", &d); u(|u| u.last = Some(d)); refresh(); tell_ask();
}
pub fn begin() { u(|u| u.begun = true); refresh(); }
/// Opens and closes windows so the screen matches what is going on, and passes the news to the ones that are open.
pub fn refresh() {
    if st().quitting.load(SeqCst) { return; } let Some((want, inside)) = u(|u| { let last = u.last.as_ref().filter(|_| u.begun)?; u.pipe = board::pipeline(last, &mut u.mem, millis() as i64); let auto = board::wanted(last, &mut u.mem, &u.pipe); let want: Vec<&str> = CARDS.iter().map(|c| c.0).filter(|c| *c == "claude" || auto.contains(c) || u.asked.iter().any(|a| a == c)).collect(); if !u.window { return Some((want, None)); }
        let l: Vec<String> = want.iter().filter(|c| !["claude", "chan"].contains(c)).map(|c| c.to_string()).collect(); let new = l != u.within; u.within = l; Some((vec![], Some(new))) }) else { return };
    if inside == Some(true) { send(&["window"], "widgets", &widgets()); }
    for (c, ..) in CARDS { match win(c) { None if want.contains(&c) => make(c), Some(w) if !want.contains(&c) && !(OWN.contains(&c) && w.is_focused().unwrap_or(false)) => { let _ = w.destroy(); u(|u| u.spots.remove(c)); place(); away(); } _ => {} } }
    let new = u(|u| { let mut d = u.last.clone().unwrap_or_default(); d["pipe"] = json!(u.pipe); let at = d["at"].take(); let k = d.to_string(); if k == u.told { return None; } u.told = k; d["at"] = at; Some(d) }); if let Some(d) = new { send(&["window", "wall", "pipe", "yes", "notes", "chan", "clients"], "data", &d); }
}
pub fn widgets() -> Value { json!({ "list": u(|u| u.within.clone()), "all": CARDS.iter().filter(|c| !["claude", "chan"].contains(&c.0)).map(|c| (c.0.to_string(), json!(c.1))).collect::<serde_json::Map<_, _>>() }) }

// ---- Claude: ask, call
pub fn mine() -> Value {
    let s = st(); let h = chrono::Timelike::hour(&chrono::Local::now()); let n = Some(text(&s.cfg.lock().unwrap(), "name").to_string()).filter(|n| !n.is_empty()).unwrap_or_else(desk::your_name); let mut o = s.me.lock().unwrap().clone();
    o["greeting"] = json!(match h { 5..=11 => "Good morning", 12..=17 => "Good afternoon", _ => "Good evening" }); o["name"] = json!(n.chars().take(1).flat_map(|c| c.to_uppercase()).chain(n.chars().skip(1)).collect::<String>()); o["calls"] = json!(true); o
}
pub fn tell_me(o: Value) { let call = text(&o, "call").to_string(); { let mut m = st().me.lock().unwrap(); for (k, v) in o.as_object().into_iter().flatten() { m[k] = v.clone(); } } on(move || { let m = mine(); let k = m.to_string(); if u(|u| std::mem::replace(&mut u.me, k.clone()) != k) { send(&["claude"], "me", &m); } if !call.is_empty() { if call == "idle" { u(|u| u.till = millis() + 4000); } layer(); } }); }
/// Who is signed in to Claude, for the pages. The sign-in address itself stays here.
pub fn tell_login(v: Value) { if !one_win() && v["busy"] != json!(true) { let e = text(&v, "error").to_string(); if !e.is_empty() { sorry(&e); } } tell_me(json!({ "login": v })); }
/// Something failed because nobody is signed in: look again, once for each time it happens.
fn check_login(why: &str, at: &str) { if engine::login::needed(why) && u(|u| std::mem::replace(&mut u.signed, format!("{at} {why}")) != format!("{at} {why}")) { thread::spawn(|| { st().login.look(); }); } }
pub fn channel_view() -> Value { let core = &st().core; let l = core.list(); let waits: Vec<String> = u(|u| u.last.as_ref().map(|d| d["approvals"].as_array().into_iter().flatten().map(|a| text(a, "project").to_string()).collect()).unwrap_or_default()); let ch = core.channels(); json!(ch.view(|c| if c.id == MAINID { 0 } else { waits.iter().filter(|n| l.iter().find(|p| text(p, "name") == n.as_str()).and_then(|p| ch.owner(p)).is_some_and(|o| o.id == c.id)).count() })) }
pub fn tell_ask() {
    let ch = st().core.channels(); let v = ch.main().ask.view(); let k = v.to_string(); if u(|u| std::mem::replace(&mut u.now, k.clone()) != k) { send(&["claude"], "asked", &v); phone("asked", &v); }
    for c in ch.all() { let b = c.ask.busy(); let was = u(|u| u.busy.insert(c.id.clone(), b)); if was == Some(true) && !b { if let Some(t) = c.ask.now() { check_login(&t.error, &millis().to_string()); } if let Some(t) = c.ask.now().filter(|t| !(t.text.is_empty() && t.error.is_empty()) && t.error != "You stopped it") { ring(&format!("{} answered", c.name), if t.error.is_empty() { &t.text } else { &t.error }, json!({ "t": "chat", "id": c.id })); } } }
    let l = channel_view(); let k = l.to_string(); if u(|u| std::mem::replace(&mut u.all, k.clone()) != k) { send(&["claude", "chan", "wall"], "channels", &l); phone("channels", &l); }
}
pub fn tell_media() { let v = st().media.lock().unwrap().clone(); send(&["music"], "media", &v); phone("media", &v); }

// ---- the one window. Closing it puts it away, Tokening goes on near the clock.
type Build<'a> = WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>;
fn page(l: &str, at: &str) -> Build<'static> { WebviewWindowBuilder::new(app(), l, WebviewUrl::App(at.into())).visible(false).disable_drag_drop_handler().on_navigation(|x| x.scheme() == "tauri" || matches!(x.host_str(), Some("tauri.localhost" | "localhost"))).on_page_load(|w, p| if p.event() == tauri::webview::PageLoadEvent::Finished { let l = w.label().to_string(); on(move || loaded(&l)); }) }
fn loaded(l: &str) { let Some(w) = win(l) else { return }; if name(l).is_some() { if l == "music" { tell_media(); } place(); if u(|u| u.topped) && !cfg!(target_os = "macos") { let _ = w.set_always_on_top(true); } if !u(|u| u.gone) { desk::show_quietly(&w); } settle(); } else if !w.is_visible().unwrap_or(true) { if some(&st().cfg(l)["max"]) { let _ = w.maximize(); } let _ = w.show(); let _ = w.set_focus(); } if l == "studio" { soon(300, tell_media); } }
/// Where a window was last time, when that is still on a screen. Otherwise the middle of the first one.
fn sit(l: &str, w: f64, h: f64) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)> {
    let b = st().cfg(l); let was = b["x"].as_f64().zip(b["y"].as_f64()); let on = was.and_then(|(x, y)| on_screen(x, y)); let m = on.clone().or_else(first)?; let (a, sf) = (m.work_area(), m.scale_factor()); let n = |k: &str, d: f64, most: u32| b[k].as_f64().filter(|x| *x > 200.0).unwrap_or(d * sf).min(most as f64); let (w, h) = (n("width", w, a.size.width), n("height", h, a.size.height));
    let (x, y) = was.filter(|_| on.is_some()).unwrap_or((a.position.x as f64 + (a.size.width as f64 - w) / 2.0, a.position.y as f64 + (a.size.height as f64 - h) / 2.0)); Some((PhysicalPosition::new(x as i32, y as i32), PhysicalSize::new(w as u32, h as u32)))
}
fn seat(l: &str, w: f64, h: f64) { if let (Some(x), Some((p, s))) = (win(l), sit(l, w, h)) { let _ = x.set_position(p); let _ = x.set_size(s); let _ = x.set_position(p); } }
pub fn open_studio() {
    if let Some(w) = win("studio") { if w.is_minimized().unwrap_or(false) { let _ = w.unminimize(); } let _ = w.show(); let _ = w.set_focus(); return; }
    let b = page("studio", "window.html?look=window").title("Tokening").inner_size(1480.0, 900.0).min_inner_size(760.0, 480.0).background_color(tauri::window::Color(26, 26, 25, 255)); #[cfg(target_os = "macos")] let b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true); #[cfg(not(target_os = "macos"))] let b = b.decorations(false).shadow(true);
    if let Err(e) = b.build() { return sorry(&e.to_string()); } seat("studio", 1480.0, 900.0);
}
pub fn go(to: Value) { let there = win("studio").is_some(); open_studio(); soon(if there { 0 } else { 900 }, move || send(&["window"], "go", &to)); }
pub fn set_layout(l: &str) {
    let w = l == "window"; if w == one_win() || !["window", "cards"].contains(&l) { return; } st().set("layout", if w { None } else { Some(json!("cards")) }); u(|u| { u.window = w; u.told.clear(); u.within.clear(); u.gone = false; }); desk::dock(w);
    if w { for (_, c) in cards() { let _ = c.destroy(); } for n in ["wall", "pick"] { if let Some(b) = win(n) { let _ = b.destroy(); } } open_studio(); } else { make("claude"); if let Some(s) = win("studio") { remember("studio"); let _ = s.destroy(); } if !settings::read(&st().real).contains_key("look") { pick_look(); } } refresh();
}
pub fn open_wall() {
    if one_win() { return go(json!({ "t": "board" })); } if let Some(w) = win("wall") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); return; }
    let l = u(|u| u.look.clone()); let b = page("wall", &format!("wall.html?{}", dress())).title("Tokening board").inner_size(1360.0, 840.0).min_inner_size(560.0, 420.0); let b = if desk::frost(&l) { desk::glass(b) } else { let (r, g, x) = match l.as_str() { "glass" => (26, 38, 50), "liquid" => (223, 233, 245), "paper" => (255, 254, 250), _ => (29, 26, 23) }; b.background_color(tauri::window::Color(r, g, x, 255)) }; if tr_err(b.build()) { seat("wall", 1360.0, 840.0); }
}
pub fn show_card(c: &str) {
    if c == "wall" { return open_wall(); } if name(c).is_none() { return; } if one_win() && c == "chan" { let id = u(|u| u.chan.clone()); return go(json!({ "t": "chat", "id": if id.is_empty() { MAINID } else { &id } })); }
    u(|u| { if !u.asked.iter().any(|x| x == c) { u.asked.push(c.into()); } u.gone = false; }); keep_open(); refresh(); if one_win() { return go(json!({ "t": "widget", "id": c })); } if let Some(w) = win(c) { desk::show_quietly(&w); } u(|u| u.till = millis() + 8000); layer();
}
/// The widgets that come back after a restart.
fn keep_open() { let l = u(|u| u.asked.clone()); st().keep("open", json!(l)); }
pub fn close_card(c: &str) {
    if c == "wall" { if let Some(w) = win("wall") { remember("wall"); let _ = w.destroy(); } return; } if c == "all" { close_card("wall"); for x in &CARDS[1..] { close_card(x.0); } return; } if c == "claude" || name(c).is_none() { return; }
    u(|u| { u.asked.retain(|x| x != c); if OWN.contains(&c) { if let Some(l) = u.last.take() { board::close(&l, &mut u.mem, &u.pipe, c); u.last = Some(l); } } }); keep_open(); if let Some(w) = win(c) { let _ = w.destroy(); u(|u| u.spots.remove(c)); } refresh(); place(); away();
}
pub fn open_channel(id: &str) { let ch = st().core.channels(); if ch.get(id).is_none() { return; } u(|u| u.chan = id.into()); ch.seen(id); if one_win() { return go(json!({ "t": "chat", "id": id })); } show_card("chan"); send(&["chan"], "chan", &json!(id)); }

// ---- the look. A window's glass is set when it is made, so a new look makes the windows again.
fn dress() -> String { let l = u(|u| u.look.clone()); format!("look={l}{}", if desk::frost(&l) { "&frost=1" } else { "" }) }
pub fn theme() { let t = u(|u| match u.look.as_str() { "glass" => Some(tauri::Theme::Dark), "liquid" | "paper" => Some(tauri::Theme::Light), _ => None }); app().set_theme(t); }
pub fn set_look(l: &str) { if !LOOKS.iter().any(|x| x.0 == l) { return; } st().set("look", Some(json!(l))); if u(|u| { let same = u.look == l; u.look = l.into(); u.told.clear(); same }) { return; } theme(); phone("look", &json!(l)); send(&["window"], "look", &json!(l)); let (open, board) = (cards(), win("wall")); for (c, w) in open { let _ = w.destroy(); wait_gone(c); make(c); } if let Some(w) = board { remember("wall"); let _ = w.destroy(); wait_gone("wall"); open_wall(); } if let Some(p) = win("pick") { let _ = p.set_focus(); } }
fn wait_gone(l: &str) { for _ in 0..100 { if win(l).is_none() { return; } thread::sleep(Duration::from_millis(10)); } }
pub fn pick_look() { if let Some(w) = win("pick") { let _ = w.show(); let _ = w.set_focus(); return; } if tr_err(page("pick", "pick.html").title("Pick a look").inner_size(960.0, 910.0).min_inner_size(420.0, 420.0).background_color(tauri::window::Color(29, 26, 23, 255)).build()) { seat("pick", 960.0, 910.0); } }

// ---- where the cards sit. Drawn for a 1920 x 1080 screen, scaled with the monitor.
pub fn screens() -> Vec<Monitor> { app().available_monitors().unwrap_or_default() }
fn scale(m: &Monitor) -> f64 { let (s, w) = (m.size(), m.work_area().size); (s.width as f64 / 1920.0).max(s.height as f64 / 1080.0).min((w.height as f64 - 16.0) / TALLEST) }
fn by(k: &str) -> Option<Monitor> { let n = st().cfg(k); screens().into_iter().find(|m| m.name().is_some_and(|x| n == json!(x))) }
pub fn first() -> Option<Monitor> { by("screen").or_else(|| { let m = u(|u| u.moon.clone())?; screens().into_iter().find(|x| x.name() == Some(&m)) }).or_else(|| app().primary_monitor().ok().flatten()).or_else(|| screens().into_iter().next()) }
/// When the first screen is full, widgets go to another one when there is one: the one you picked, or the next one along.
pub fn second() -> Option<Monitor> { let f = first()?; let mut l: Vec<Monitor> = screens().into_iter().filter(|m| m.position() != f.position()).collect(); l.sort_by_key(|m| (m.position().x - f.position().x).abs()); by("screen2").filter(|m| m.position() != f.position()).or_else(|| l.into_iter().next()) }
fn on_screen(x: f64, y: f64) -> Option<Monitor> { screens().into_iter().find(|m| { let (p, s) = (m.position(), m.size()); x >= p.x as f64 - 300.0 && x < p.x as f64 + s.width as f64 - 60.0 && y >= p.y as f64 - 40.0 && y < p.y as f64 + s.height as f64 - 60.0 }) }
/// Claude sits top left. A widget takes the first free place: right of it, below it, then the other screen, and keeps its column.
pub fn place() {
    let open: Vec<&str> = cards().iter().map(|c| c.0).collect(); if open.is_empty() { return; } let Some(d0) = first() else { return }; let d1 = second(); struct Col { k: f64, x: f64, y: f64, top: f64, end: f64, l: Vec<&'static str> } u(|u| u.placing = millis() + 600);
    let mut cols: Vec<Col> = [Some((&d0, true)), Some((&d0, false)), d1.as_ref().map(|d| (d, false)), d1.as_ref().map(|d| (d, true))].into_iter().flatten().map(|(d, right)| { let (a, k) = (d.work_area(), scale(d)); let (x, y, w, h) = (a.position.x as f64, a.position.y as f64, a.size.width as f64, a.size.height as f64); Col { k, x: if right { x + w - 715.0 * k } else { x + 65.0 * k }, y: y + 62.0 * k, top: y, end: y + h - 10.0, l: vec![] } }).collect();
    let high = u(|u| u.high.clone()); let put = |c: &str, x: f64, y: f64, k: f64| { let Some(w) = win(c) else { return }; let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32)); let _ = w.set_zoom(k / w.scale_factor().unwrap_or(1.0)); let _ = w.set_size(PhysicalSize::new((W * k).ceil() as u32, (high[c] * k).round() as u32)); };
    let m = st().cfg("moved")["claude"].clone(); let was = m["x"].as_f64().zip(m["y"].as_f64()).and_then(|(x, y)| Some((x, y, scale(&on_screen(x, y)?)))); let (bx, by, kc) = was.unwrap_or((cols[1].x, cols[1].y, scale(&d0))); let (bw, bh) = (W * kc, high["claude"] * kc); put("claude", bx, by, kc);
    for c in &mut cols { if bx < c.x + W * c.k && bx + bw > c.x && by < c.end && by + bh > c.y { c.y = by + bh + GAP * c.k; } } // start below Claude, wherever it was dragged
    let mut spots = u(|u| u.spots.clone()); let mut l: Vec<(usize, &'static str)> = CARDS.iter().enumerate().skip(1).filter(|(_, c)| open.contains(&c.0)).map(|(i, c)| (i, c.0)).collect(); l.sort_by(|a, b| { let at = |c: &str| spots.get(c).map(|s| s.at).unwrap_or(f64::INFINITY); at(a.1).total_cmp(&at(b.1)) });
    for (i, c) in &l { let s = spots.entry(c.to_string()).or_insert_with(|| Spot { at: millis() as f64 + *i as f64 / 100.0, ..Default::default() }); if s.xy.is_some() { continue; } let used = |o: &Col| o.l.iter().map(|x| (high[*x] + GAP) * o.k).sum::<f64>(); let n = s.col.filter(|n| *n < cols.len()).or_else(|| cols.iter().position(|o| o.y + used(o) + high[*c] * o.k <= o.end)).unwrap_or(cols.len() - 1); s.col = Some(n); cols[n].l.push(c); }
    for o in &cols { let mut y = o.y; for c in &o.l { put(c, o.x, o.top.max(y.min(o.end - high[*c] * o.k)), o.k); y += (high[*c] + GAP) * o.k; } }
    for (_, c) in &l { if let Some(s) = spots.get_mut(*c) { if let Some((x, y)) = s.xy { match on_screen(x, y) { Some(d) => put(c, x, y, scale(&d)), None => s.xy = None } } } } u(|u| { u.spots = spots; u.placing = millis() + 250; });
}
pub fn put_back() { st().keep("moved", json!({})); u(|u| u.spots.clear()); place(); }
pub fn height(c: &str, h: f64) { if one_win() { if h > 60.0 && h < 3000.0 { send(&["window"], "size", &json!({ "card": c, "h": h.ceil() })); } return; } if h > 100.0 && h < 1200.0 && u(|u| u.high.insert(c.into(), h) != Some(h)) { place(); } }
pub fn moved(l: &str, p: PhysicalPosition<i32>) { if name(l).is_none() { return note(l); } if u(|u| millis() < u.placing) || !win(l).is_some_and(|w| w.is_visible().unwrap_or(false)) { return; } let (x, y) = (p.x as f64, p.y as f64); if l == "claude" { let mut m = st().cfg("moved"); m["claude"] = json!({ "x": x, "y": y }); st().cfg.lock().unwrap()["moved"] = m; } else { u(|u| if let Some(s) = u.spots.get_mut(l) { s.xy = Some((x, y)); }); } }
pub fn sized(l: &str) { if name(l).is_none() { note(l); } if l == "studio" { if let Some(w) = win(l) { send(&["window"], "full", &json!(w.is_maximized().unwrap_or(false))); } } }
/// Where a normal window is now, kept until it closes.
fn note(l: &str) { let Some(w) = win(l) else { return }; if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(false) { return; } let max = w.is_maximized().unwrap_or(false); if max { u(|u| { if let Some(b) = u.bounds.get_mut(l) { b["max"] = json!(true); } else { let mut b = st().cfg(l); if !b.is_object() { b = json!({}); } b["max"] = json!(true); u.bounds.insert(l.into(), b); } }); return; }
    if let (Ok(p), Ok(s)) = (w.outer_position(), w.inner_size()) { u(|u| u.bounds.insert(l.into(), json!({ "x": p.x, "y": p.y, "width": s.width, "height": s.height, "max": false }))); } }
pub fn remember(l: &str) { if let Some(b) = u(|u| u.bounds.get(l).cloned()) { st().keep(l, b); } }
pub fn may_close(_l: &str) -> bool { st().quitting.load(SeqCst) }
pub fn closing(l: &str) { remember(l); match l { "studio" if one_win() => { if let Some(w) = win(l) { let _ = w.hide(); } } "wall" | "pick" | "studio" => { if let Some(w) = win(l) { let _ = w.destroy(); } } c => close_card(c) } }
pub fn gone(_l: &str) {}

/// A card: a window as big as what is drawn in it.
pub fn make(c: &str) {
    if win(c).is_some() || one_win() { return; } let Some(n) = name(c) else { return }; let h = u(|u| u.high[c]); let b = page(c, &format!("index.html?card={c}&{}", dress())).title(format!("Tokening: {n}")).inner_size(W, h).decorations(false).shadow(false).resizable(false).maximizable(false).minimizable(false).skip_taskbar(true).focused(false).visible_on_all_workspaces(cfg!(target_os = "macos"));
    let b = if desk::frost(&u(|u| u.look.clone())) { desk::glass(b) } else { b.transparent(true) }; tr_err(b.build());
}
pub fn lift() { if one_win() { return open_studio(); } u(|u| { u.lifted = true; u.gone = false; u.mem.open_again(); }); refresh(); place(); let l = cards(); if cfg!(target_os = "macos") { settle(); } for (_, w) in &l { let _ = w.show(); let _ = w.set_always_on_top(true); if !u(|u| u.topped) { let _ = w.set_always_on_top(false); } } if let Some(w) = win("claude") { let _ = w.set_focus(); } }
pub fn toggle() {
    if one_win() { match win("studio") { Some(w) if w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false) => { let _ = w.hide(); } _ => open_studio() } return; }
    let seen = cards().iter().any(|(_, w)| w.is_visible().unwrap_or(false)); if seen && (u(|u| u.lifted) || !some(&st().cfg("behind"))) { u(|u| { u.lifted = false; u.gone = true; }); for (_, w) in cards() { let _ = w.hide(); } } else { lift(); }
}
/// While you talk, the cards are in front of your work without taking the keyboard. Afterwards they go back behind it.
pub fn layer() { if one_win() { return; } let talking = st().call.state() != "idle"; let (up, new) = u(|u| { let up = (talking || millis() < u.till) && !u.gone; let new = up != u.topped; u.topped = up; (up, new) }); if !new { return; } if cfg!(target_os = "macos") { return settle(); } for (_, w) in cards() { let _ = w.set_always_on_top(up); } if !up { settle(); } }
pub fn away() { if one_win() { return; } soon(120, || if !focused() { u(|u| u.lifted = false); settle(); }); }
pub fn settle() {
    if one_win() { return; } let behind = some(&st().cfg("behind")); let (topped, lifted) = u(|u| (u.topped, u.lifted));
    #[cfg(target_os = "macos")] { for (_, w) in cards() { let _ = w.set_always_on_bottom(behind && !lifted && !topped); let _ = w.set_always_on_top(topped); } }
    #[cfg(windows)] { if topped || lifted || !behind || MENU.load(SeqCst) || focused() { return; } desk::settle(&cards().into_iter().map(|c| c.1).collect::<Vec<_>>()); }
}
/// One right-click can arrive twice, from Windows and from the page. A second menu would close the first, and so would moving the cards while it is open.
pub fn open_menu(l: &str) { let Some(w) = win(l) else { return }; if MENU.load(SeqCst) || u(|u| millis() < u.menu_at + 300) { return; } MENU.store(true, SeqCst); let m = menu::all(); let _ = w.set_focus(); if let Ok(m) = m { let _ = w.popup_menu(&m); } MENU.store(false, SeqCst); u(|u| u.menu_at = millis()); away(); }
