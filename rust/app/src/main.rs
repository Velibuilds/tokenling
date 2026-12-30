#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Tokenling in Rust. The cards are the same web pages as the Electron version; this is everything behind them.
mod projects;
mod store;
mod win;

use serde_json::{json, Value};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::Relaxed}, mpsc, Mutex}, time::Duration};
use tauri::{menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const CARDS: [(&str, &str, f64); 12] = [("claude", "Claude", 344.0), ("music", "Music", 226.0), ("work", "The work", 345.0), ("yes", "Your yes", 388.0), ("notes", "Decisions", 314.0), ("stats", "Usage", 298.0), ("p1", "Project 1", 350.0), ("p2", "Project 2", 350.0), ("p3", "Project 3", 350.0), ("p4", "Project 4", 350.0), ("orca", "Orca", 250.0), ("phone", "Phone and tablet", 291.0)];
const SETS: [[[&str; 3]; 2]; 2] = [[["claude", "music", "work"], ["yes", "notes", "stats"]], [["p1", "p2", "p3"], ["p4", "orca", "phone"]]];
const WIDTH: f64 = 650.0;
const GAP: f64 = 26.0;
const TALLEST: f64 = 1080.0;

#[derive(Default)]
struct Board { high: Mutex<HashMap<String, f64>>, cfg: Mutex<Value>, cfg_file: PathBuf, real: PathBuf, demo_dir: PathBuf, demo: AtomicBool, placing: AtomicBool, lifted: AtomicBool, infos: Mutex<HashMap<String, Value>>, seen: Mutex<projects::Seen>, last: Mutex<String>, me: Mutex<(String, String)>, media: Mutex<Option<mpsc::Sender<String>>>, moon: Option<String> }
impl Board {
    fn root(&self) -> &Path { if self.demo.load(Relaxed) { &self.demo_dir } else { &self.real } }
    fn save(&self) { if let Some(d) = self.cfg_file.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(&self.cfg_file, serde_json::to_string_pretty(&*self.cfg.lock().unwrap()).unwrap()); }
    fn cfg(&self, k: &str) -> Value { self.cfg.lock().unwrap()[k].clone() }
    fn set(&self, k: &str, v: Value) { self.cfg.lock().unwrap()[k] = v; self.save(); }
    fn state(&self) -> Value {
        let mut s = store::read_all(self.root()); let demo = self.demo.load(Relaxed); let chats = if demo { vec![] } else { projects::chats(&mut self.seen.lock().unwrap()) }; let infos = self.infos.lock().unwrap(); let tasks = s["tasks"].as_array().cloned().unwrap_or_default();
        let of = |dir: &str| -> Vec<Value> { chats.iter().filter(|c| projects::inside(store::text(c, "cwd"), dir)).take(4).cloned().collect() }; let list = projects::list(&self.real);
        let folders = |p: &Value| -> Vec<String> { p["folders"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() };
        s["projects"] = list.iter().map(|p| json!({ "id": p["id"], "name": p["name"], "icon": p["icon"], "folders": folders(p).iter().map(|d| { let mut f = infos.get(d).cloned().unwrap_or_else(|| json!({ "dir": d, "name": projects::base(d) })); f["chats"] = json!(of(d)); f }).collect::<Vec<_>>(), "tasks": tasks.iter().filter(|t| t["project"] == p["name"] || t["project"] == p["id"]).take(6).collect::<Vec<_>>() })).collect();
        s["chats"] = chats.iter().take(12).map(|c| { let mut c = c.clone(); let w = store::text(&c, "cwd").to_string(); c["project"] = list.iter().find(|p| folders(p).iter().any(|d| projects::inside(&w, d))).map(|p| p["name"].clone()).unwrap_or_else(|| json!(projects::base(&w))); c }).collect();
        s["demo"] = json!(demo); s["root"] = json!(self.root()); s["orca"] = Value::Null; s
    }
    fn me(&self) -> Value {
        let h = chrono::Timelike::hour(&chrono::Local::now()); let c = self.cfg.lock().unwrap(); let n = c["name"].as_str().filter(|s| !s.is_empty()).map(String::from).or_else(|| std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok()).unwrap_or_else(|| "you".into());
        let name = n.chars().take(1).flat_map(|c| c.to_uppercase()).chain(n.chars().skip(1)).collect::<String>(); let p = c["project"].as_str().unwrap_or(""); let m = self.me.lock().unwrap();
        json!({ "greeting": match h { 5..=11 => "Good morning", 12..=17 => "Good afternoon", _ => "Good evening" }, "name": name, "project": if Path::new(p).is_dir() { projects::base(p) } else { "All projects".into() }, "call": m.0, "status": m.1 })
    }
}
fn board(a: &AppHandle) -> tauri::State<'_, Board> { a.state::<Board>() }
fn wins(a: &AppHandle) -> Vec<(&'static str, WebviewWindow)> { CARDS.iter().filter_map(|c| Some((c.0, a.get_webview_window(c.0)?))).collect() }
fn push(a: &AppHandle, force: bool) { let b = board(a); let s = b.state(); let k = s.to_string(); let mut l = b.last.lock().unwrap(); if force || *l != k { *l = k; let _ = a.emit("data", s); } }
fn tell_me(a: &AppHandle, call: &str, status: &str) { let b = board(a); *b.me.lock().unwrap() = (call.into(), status.into()); let _ = a.emit("me", b.me()); }

// ---- where the cards sit, drawn for a 1920 x 1080 screen and scaled with the monitor
fn scale(m: &Monitor) -> f64 { let (s, w) = (m.size(), m.work_area().size); (s.width as f64 / 1920.0).max(s.height as f64 / 1080.0).min((w.height as f64 - 16.0) / TALLEST) }
fn screens(a: &AppHandle) -> (Option<Monitor>, Option<Monitor>) {
    let l = a.available_monitors().unwrap_or_default(); let b = board(a); let by = |k: &str| { let n = b.cfg(k); l.iter().find(|m| m.name().is_some_and(|x| n == json!(x))).cloned() };
    let first = by("screen").or_else(|| l.iter().find(|m| b.moon.is_some() && m.name() == b.moon.as_ref()).cloned()).or_else(|| a.primary_monitor().ok().flatten()).or_else(|| l.first().cloned()); let Some(f) = first else { return (None, None) };
    let mut rest: Vec<_> = l.iter().filter(|m| m.position() != f.position()).cloned().collect(); rest.sort_by_key(|m| (m.position().x - f.position().x).abs()); let second = by("screen2").filter(|m| m.position() != f.position()).or_else(|| rest.into_iter().next()); (Some(f), second)
}
fn hidden(a: &AppHandle, c: &str) -> bool { board(a).cfg("hidden")[c].as_bool().unwrap_or_else(|| SETS[1].iter().flatten().any(|x| *x == c) && a.available_monitors().map(|l| l.len()).unwrap_or(1) < 2) }
fn place(a: &AppHandle) {
    let (Some(d0), d1) = screens(a) else { return }; let d1 = d1.unwrap_or_else(|| d0.clone()); let b = board(a); b.placing.store(true, Relaxed); let (high, moved) = (b.high.lock().unwrap().clone(), b.cfg("moved")); let mut spot: HashMap<&str, (f64, f64, f64)> = HashMap::new();
    for (n, cols) in SETS.iter().enumerate() { let d = if n == 0 { &d0 } else { &d1 }; let (k, w) = (scale(d), d.work_area()); let (wx, wy, ww, wh) = (w.position.x as f64, w.position.y as f64, w.size.width as f64, w.size.height as f64);
        for (i, col) in cols.iter().enumerate() {
            for c in col { spot.insert(c, (wx + 65.0 * k, wy + 40.0 * k, k)); } let l: Vec<_> = col.iter().filter(|c| !hidden(a, c) && !moved[**c].is_array()).collect(); let sum: f64 = l.iter().map(|c| high[**c]).sum::<f64>() * k; let gaps = (l.len().max(2) - 1) as f64;
            let gap = (GAP * k).min((wh - 16.0 - sum) / gaps).max(0.0); let mut y = wy + ((wh - sum - gap * (l.len().max(1) - 1) as f64) / 2.0).min(125.0 * k).max(8.0); for c in l { spot.insert(c, (if i == 1 { wx + ww - 715.0 * k } else { wx + 65.0 * k }, y, k)); y += high[*c] * k + gap; }
        } }
    let on = |x: f64, y: f64| a.available_monitors().unwrap_or_default().into_iter().find(|m| { let (p, s) = (m.position(), m.size()); x >= p.x as f64 - 300.0 && x < (p.x + s.width as i32) as f64 - 60.0 && y >= p.y as f64 - 40.0 && y < (p.y + s.height as i32) as f64 - 60.0 });
    for (c, w) in wins(a) { let (mut x, mut y, mut k) = spot[c]; if let (Some(mx), Some(my)) = (moved[c][0].as_f64(), moved[c][1].as_f64()) { if let Some(m) = on(mx, my) { (x, y, k) = (mx, my, scale(&m)); } }
        let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32)); let sf = w.scale_factor().unwrap_or(1.0); let _ = w.set_zoom(k / sf); let _ = w.set_size(PhysicalSize::new((WIDTH * k).ceil() as u32, (high[c] * k).round() as u32)); }
    let a2 = a.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(400)); board(&a2).placing.store(false, Relaxed); });
}
fn show(a: &AppHandle) { for (c, w) in wins(a) { let _ = if hidden(a, c) { w.hide() } else { w.show() }; } }
fn toggle(a: &AppHandle) { let b = board(a); if b.lifted.swap(false, Relaxed) { for (_, w) in wins(a) { let _ = w.hide(); } return; } b.lifted.store(true, Relaxed); show(a); for (c, w) in wins(a) { if !hidden(a, c) { let _ = w.set_always_on_top(true); let _ = w.set_always_on_top(false); } } if let Some((_, w)) = wins(a).into_iter().find(|(c, _)| !hidden(a, c)) { let _ = w.set_focus(); } }
fn settle(a: &AppHandle) {
    let b = board(a); if b.lifted.load(Relaxed) || b.cfg("behind") == json!(false) || wins(a).iter().any(|(_, w)| w.is_focused().unwrap_or(false)) { return; }
    #[cfg(windows)] { let l: Vec<isize> = wins(a).iter().filter_map(|(_, w)| w.hwnd().ok().map(|h| h.0 as isize)).collect(); win::settle(&l); } #[cfg(not(windows))] win::settle(&[]);
}

// ---- what the cards ask for
#[tauri::command(async)] fn get(a: AppHandle) -> Value { board(&a).state() }
#[tauri::command(async)] fn answer(a: AppHandle, id: String, choice: String, note: String) -> Value { let b = board(&a); let r = store::answer(b.root(), &id, &choice, &note); push(&a, true); match r { Ok(()) => json!({ "ok": true }), Err(e) => json!({ "ok": false, "error": e }) } }
static DEMO: &[(&str, &str)] = &include!(concat!(env!("OUT_DIR"), "/demo.rs"));
fn set_demo(a: &AppHandle, on: bool) {
    let b = board(a); if on { let _ = fs::remove_dir_all(&b.demo_dir); let shift = chrono::Utc::now() - "2026-12-30T13:10:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap();
        for (p, s) in DEMO { let f = b.demo_dir.join(p); let _ = fs::create_dir_all(f.parent().unwrap()); let mut v: Value = serde_json::from_str(s).unwrap_or_default(); fresh(&mut v, shift); let _ = fs::write(f, v.to_string()); } } b.demo.store(on, Relaxed); push(a, true);
}
fn fresh(v: &mut Value, by: chrono::Duration) { match v { Value::Object(m) => for (k, x) in m.iter_mut() { if k == "updated" || k == "last" { if let Some(t) = x.as_str().and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok()) { *x = json!((t + by).to_rfc3339()); } } else { fresh(x, by); } }, Value::Array(l) => l.iter_mut().for_each(|x| fresh(x, by)), _ => {} } }
#[tauri::command(async)] fn demo(a: AppHandle, on: bool) { set_demo(&a, on) }
#[tauri::command(async)] fn open_folder(a: AppHandle) { let _ = open::that_detached(board(&a).root()); }
#[tauri::command] fn height(a: AppHandle, w: WebviewWindow, h: f64) { if !(100.0..1200.0).contains(&h) { return; } let same = board(&a).high.lock().unwrap().insert(w.label().into(), h) == Some(h); if !same { place(&a); } }
#[tauri::command] fn me(a: AppHandle) -> Value { board(&a).me() }
fn enc(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
#[tauri::command(async)] fn ask(a: AppHandle, q: String) -> bool { let q: String = q.trim().chars().take(4000).collect(); let ok = open::that_detached(format!("claude://claude.ai/new?q={}", enc(&q))).is_ok(); tell_me(&a, "idle", if !ok { "Couldn’t open the Claude app" } else if q.is_empty() { "Opened Claude" } else { "In Claude now: press Enter to send" }); ok }
#[tauri::command(async)] fn call(a: AppHandle) { let p = board(&a).cfg("project").as_str().unwrap_or("").to_string(); let l = if Path::new(&p).is_dir() { format!("claude://code/new?folder={}", enc(&p)) } else { "claude://code/new".into() }; tell_me(&a, "idle", if open::that_detached(l).is_ok() { "Now press Talk to Claude in the app" } else { "Couldn’t open the Claude app" }); }
#[tauri::command(async)] fn media(a: AppHandle, c: String) { if ["play", "next", "prev"].contains(&c.as_str()) { if let Some(t) = &*board(&a).media.lock().unwrap() { let _ = t.send(c); } } }
#[tauri::command(async)] fn open_orca() { if let Some(p) = std::env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("Programs/orca/Orca.exe")).filter(|p| p.exists()) { let _ = open::that_detached(p); } }
#[tauri::command] fn drag(w: WebviewWindow) { let _ = w.start_dragging(); }
#[tauri::command] fn project_menu(a: AppHandle, w: WebviewWindow) { if let Ok(m) = projects_menu(&a) { let _ = w.popup_menu(&m); } }
#[tauri::command] fn card_menu(a: AppHandle, w: WebviewWindow) { if let Ok(m) = main_menu(&a) { let _ = w.popup_menu(&m); } }

fn projects_menu(a: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let b = board(a); let now = b.cfg("project").as_str().unwrap_or("").to_string(); let m = Menu::new(a)?; m.append(&CheckMenuItem::with_id(a, "project:", "All projects", true, now.is_empty(), None::<&str>)?)?; m.append(&PredefinedMenuItem::separator(a)?)?;
    for p in projects::list(&b.real) { for d in p["folders"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).filter(|d| Path::new(d).is_dir()) { m.append(&CheckMenuItem::with_id(a, format!("project:{d}"), projects::base(d), true, now == d, None::<&str>)?)?; } } Ok(m)
}
fn main_menu(a: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let b = board(a); let item = |id: &str, t: &str| MenuItem::with_id(a, id, t, true, None::<&str>); let tick = |id: String, t: &str, on: bool| CheckMenuItem::with_id(a, id, t, true, on, None::<&str>); let sep = || PredefinedMenuItem::separator(a);
    let cards = Submenu::new(a, "Cards", true)?; for (c, n, _) in CARDS { let names = projects::list(&b.real); let n = c.strip_prefix('p').and_then(|i| i.parse::<usize>().ok()).and_then(|i| names.get(i - 1)?["name"].as_str()).unwrap_or(n); cards.append(&tick(format!("card:{c}"), n, !hidden(a, c))?)?; } let (s1, s2) = screens(a); let l = a.available_monitors()?; let (one, two) = (Submenu::new(a, "Screen", true)?, Submenu::new(a, "Screen for projects", l.len() > 2)?);
    for (i, m) in l.iter().enumerate() { let t = format!("Screen {}: {} x {}", i + 1, m.size().width, m.size().height); let n = m.name().cloned().unwrap_or_default(); let is = |s: &Option<Monitor>| s.as_ref().is_some_and(|x| x.position() == m.position()); one.append(&tick(format!("screen:{n}"), &t, is(&s1))?)?; two.append(&tick(format!("screen2:{n}"), &t, is(&s2))?)?; }
    Menu::with_items(a, &[&item("toggle", "Bring to front or hide (Ctrl+Alt+E)")?, &cards, &one, &two, &item("back", "Put cards back")?, &tick("behind".into(), "Stay behind other windows", b.cfg("behind") != json!(false))?, &sep()?, &tick("demo".into(), "Demo work", b.demo.load(Relaxed))?, &item("folder", "Open the folder")?, &sep()?, &item("quit", "Quit")?])
}
fn chosen(a: &AppHandle, id: &str) {
    let b = board(a); let (k, v) = id.split_once(':').unwrap_or((id, ""));
    match k { "toggle" => toggle(a), "quit" => a.exit(0), "folder" => { let _ = open::that_detached(b.root()); } "demo" => set_demo(a, !b.demo.load(Relaxed)), "behind" => b.set("behind", json!(b.cfg("behind") == json!(false))), "project" => { b.set("project", json!(v)); let _ = a.emit("me", b.me()); }
        "card" => { let mut h = b.cfg("hidden"); if !h.is_object() { h = json!({}); } h[v] = json!(!hidden(a, v)); b.set("hidden", h); place(a); show(a); } "back" => { b.set("moved", json!({})); place(a); } "screen" | "screen2" => { b.set(k, json!(v)); b.set("moved", json!({})); place(a); } _ => {} }
}

fn main() {
    let real = std::env::var_os("EVERYTHING_CLAUDE").map(PathBuf::from).unwrap_or_else(|| if cfg!(windows) { r"C:\Everything Claude".into() } else { projects::home().join("Everything Claude") }); let start_demo = std::env::args().any(|x| x == "--demo");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|a, _, _| { board(a).lifted.store(false, Relaxed); toggle(a) }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|a, _, e| if e.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed { toggle(a) }).build())
        .invoke_handler(tauri::generate_handler![get, answer, demo, open_folder, height, me, ask, call, media, open_orca, drag, project_menu, card_menu]).on_menu_event(|a, e| chosen(a, e.id().as_ref()))
        .on_window_event(|w, e| { let a = w.app_handle(); let b = board(a); match e {
            WindowEvent::Moved(p) if !b.placing.load(Relaxed) && w.is_visible().unwrap_or(false) => { let mut m = b.cfg("moved"); if !m.is_object() { m = json!({}); } m[w.label()] = json!([p.x, p.y]); b.cfg.lock().unwrap()["moved"] = m; }
            WindowEvent::Focused(false) => { b.save(); let a = a.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(150)); if !wins(&a).iter().any(|(_, w)| w.is_focused().unwrap_or(false)) { board(&a).lifted.store(false, Relaxed); settle(&a); } }); }
            WindowEvent::CloseRequested { api, .. } => api.prevent_close(), WindowEvent::ScaleFactorChanged { .. } if !b.placing.load(Relaxed) => place(a), _ => {} } })
        .setup(move |app| {
            let a = app.handle().clone(); let cfg_file = app.path().app_config_dir()?.join("cards.json"); let _ = store::ensure(&real); let (tx, rx) = mpsc::channel();
            app.manage(Board { high: Mutex::new(CARDS.iter().map(|c| (c.0.to_string(), c.2)).collect()), cfg: Mutex::new(store::load(&cfg_file).filter(|v| v.is_object()).unwrap_or_else(|| json!({ "moved": {}, "hidden": {}, "behind": true }))), cfg_file, real: real.clone(), demo_dir: std::env::temp_dir().join(format!("tokenling-demo-{}", std::process::id())), me: Mutex::new(("idle".into(), "Voice call in Claude Code".into())), media: Mutex::new(Some(tx)), moon: win::moon(), ..Default::default() });
            for (c, n, h) in CARDS { WebviewWindowBuilder::new(app, c, WebviewUrl::App(format!("index.html?card={c}").into())).title(format!("Tokenling: {n}")).inner_size(WIDTH, h).decorations(false).transparent(true).shadow(false).resizable(false).maximizable(false).minimizable(false).skip_taskbar(true).visible(false).focused(false).build()?; }
            TrayIconBuilder::with_id("tray").icon(app.default_window_icon().unwrap().clone()).tooltip("Tokenling").menu(&Menu::with_items(app, &[&MenuItem::with_id(app, "toggle", "Bring to front or hide", true, None::<&str>)?, &MenuItem::with_id(app, "back", "Put cards back", true, None::<&str>)?, &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?])?).show_menu_on_left_click(false).on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { toggle(t.app_handle()) }).build(app)?;
            { use tauri_plugin_global_shortcut::GlobalShortcutExt; let _ = app.global_shortcut().register("Ctrl+Alt+E"); } if start_demo { set_demo(&a, true); } place(&a); show(&a);
            let b = a.clone(); std::thread::spawn(move || win::media(rx, move |v| { let _ = b.emit("media", v); }));
            let b = a.clone(); std::thread::spawn(move || loop { for p in projects::list(&board(&b).real) { for d in p["folders"].as_array().into_iter().flatten().filter_map(|x| x.as_str()) { let i = projects::info(d); board(&b).infos.lock().unwrap().insert(d.into(), i); } } std::thread::sleep(Duration::from_secs(45)); });
            std::thread::spawn(move || loop { std::thread::sleep(Duration::from_millis(1500)); push(&a, false); settle(&a); let _ = a.emit("me", board(&a).me()); }); Ok(())
        }).build(tauri::generate_context!()).expect("Tokenling could not start").run(|a, e| if let tauri::RunEvent::Exit = e { let b = board(a); b.save(); let _ = fs::remove_dir_all(&b.demo_dir); });
}
