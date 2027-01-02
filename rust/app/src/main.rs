#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Tokenling in Rust. The screens are the same pages as before; the engine does the work, and this puts the two together.
//! Windows are only touched on one thread of their own (see ui::on), so nothing here can wait on itself.
mod lock;
mod desk;
mod ipc;
mod menu;
mod ui;

use engine::{call::{self, Call}, channels::MAINID, clients::yes, core::{Core, Hooks}, history::{self, History}, phone::{self, Phone}, settings, store::{self, load, text}, sys::{es, home, is_dir, millis, write_json, Res}, usage::Collector, team::Team};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, mpsc, Arc, Mutex, OnceLock}, thread, time::Duration};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

pub struct St {
    /** Your folder, this app's own small files, and the made-up work of the demo. */
    pub real: PathBuf, pub data: PathBuf, pub demo: PathBuf, pub core: Core, pub call: Call, pub history: History, pub notes: Mutex<Vec<Value>>, pub cfg: Mutex<Value>, pub ui: Mutex<ui::Ui>, pub index: Mutex<Option<Value>>, pub phone: OnceLock<Phone>, pub link: Mutex<Value>,
    pub me: Mutex<Value>, pub media: Mutex<Value>, pub music: Mutex<Option<mpsc::Sender<String>>>, pub jobs: mpsc::Sender<Box<dyn FnOnce() + Send>>, pub read: mpsc::Sender<()>, pub quitting: AtomicBool, pub key: Mutex<String>, pub apps: Mutex<(u64, Vec<String>)>, pub team: Team, pub login: engine::login::Login,
}
static A: OnceLock<AppHandle> = OnceLock::new();
static S: OnceLock<St> = OnceLock::new();
pub fn app() -> &'static AppHandle { A.get().expect("the app is there") }
pub fn st() -> &'static St { S.get().expect("everything is set up") }
impl St {
    pub fn save(&self) { let v = self.cfg.lock().unwrap().clone(); if let Err(e) = write_json(&self.data.join("cards.json"), &v) { eprintln!("settings: {e}"); } }
    pub fn cfg(&self, k: &str) -> Value { self.cfg.lock().unwrap()[k].clone() }
    pub fn keep(&self, k: &str, v: Value) { self.cfg.lock().unwrap()[k] = v; self.save(); }
    /// One of your own choices, in settings.json in your Tokenling folder.
    pub fn set(&self, k: &str, v: Option<Value>) { if let Err(e) = settings::write(&self.real, &[(k, v)]) { ui::sorry(&e); } ui::tell_me(json!({})); }
}

struct Window;
impl Hooks for Window {
    fn event(&self, name: &str, v: &Value) { if S.get().is_none() { return; } if name == "data" { let v = v.clone(); ui::on(move || ui::push(v)); } else { ui::on(ui::tell_ask); } }
    fn show(&self, c: &str) { let c = c.to_string(); ui::on(move || ui::show_card(&c)); }
    fn close(&self, c: &str) { let c = c.to_string(); ui::on(move || ui::close_card(&c)); }
    fn widgets(&self) -> Vec<String> { let mut l = vec![]; if app().get_webview_window("wall").is_some() { l.push("Board".into()); } l.extend(ui::CARDS[1..].iter().filter(|c| ui::up(c.0)).map(|c| c.1.to_string())); l }
    fn open(&self, o: &Value) -> Res<()> { desk::open(o) }
    fn calling(&self) -> bool { S.get().is_some_and(|s| s.call.state() != "idle") }
}

/// Where Tokenling's own code is, for the Improver: the folder this program was built in.
fn code() -> PathBuf { if let Some(p) = std::env::var_os("TOKENLING_CODE") { return p.into(); } let e = std::env::current_exe().unwrap_or_default(); e.ancestors().find(|d| d.join("rust").join("engine").is_dir()).map(Path::to_path_buf).unwrap_or_default() }
static DEMO: &[(&str, &[u8])] = &include!(concat!(env!("OUT_DIR"), "/demo.rs"));
pub static STARTER: &[(&str, &[u8])] = &include!(concat!(env!("OUT_DIR"), "/starter.rs"));
pub fn unpack(l: &[(&str, &[u8])], to: &Path) -> Res<()> { for (p, b) in l { let f = to.join(p); if let Some(d) = f.parent() { fs::create_dir_all(d).map_err(es)?; } fs::write(f, b).map_err(es)?; } Ok(()) }
/// Fresh made-up work, with recent times whatever day the demo is opened.
pub fn set_demo(on: bool) {
    let s = st(); if on { let _ = fs::remove_dir_all(&s.demo); if let Err(e) = unpack(DEMO, &s.demo) { return ui::sorry(&e); } let by = chrono::Utc::now() - "2026-12-30T13:10:00Z".parse::<chrono::DateTime<chrono::Utc>>().unwrap();
        fn fresh(v: &mut Value, by: chrono::Duration) { match v { Value::Object(m) => for (k, x) in m.iter_mut() { if k == "updated" || k == "last" { if let Some(t) = x.as_str().and_then(|s| s.parse::<chrono::DateTime<chrono::Utc>>().ok()) { *x = json!((t + by).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)); } } else { fresh(x, by); } }, Value::Array(l) => l.iter_mut().for_each(|x| fresh(x, by)), _ => {} } }
        for (p, _) in DEMO.iter().filter(|x| x.0.ends_with(".json")) { let f = s.demo.join(p); if let Some(mut v) = load(&f) { fresh(&mut v, by); let _ = write_json(&f, &v); } } }
    s.ui.lock().unwrap().mem = Default::default(); s.core.set_demo(on.then(|| s.demo.clone()));
}

fn listen_phone() {
    let s = st(); let port = std::env::var("TOKENLING_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(4713); let l = s.cfg("devices").as_array().cloned().unwrap_or_default();
    let p = Phone::new(port, l, phone::Around { page: Box::new(|f| { let b = app().asset_resolver().get(f.into())?.bytes; if f == "index.html" { return Some(String::from_utf8_lossy(&b).replace("<script src=\"shell.js\"></script>", "").into_bytes()); } Some(b) }), look: Box::new(|| st().ui.lock().unwrap().look.clone()), api: Box::new(ipc::phone), save: Box::new(|l| st().keep("devices", json!(l))), paired: Box::new(|| { thread::spawn(|| look_phone(json!({}))); }) });
    if p.listen() { let _ = s.phone.set(p); } look_phone(json!({}));
}
pub fn phone_info(more: Value) -> Value { let mut o = st().link.lock().unwrap().clone(); let now = st().phone.get().map(|p| p.current()).unwrap_or(json!({ "code": "", "devices": [] })); for m in [now, more] { for (k, v) in m.as_object().into_iter().flatten() { o[k] = v.clone(); } } o }
pub fn look_phone(more: Value) { let p = st().phone.get(); *st().link.lock().unwrap() = p.map(|p| phone::tail(p.port())).unwrap_or(json!({ "tail": "missing" })); ui::send(&["phone"], "phone", &phone_info(if p.is_some() { more } else { json!({ "error": "Another copy is using the phone link" }) })); }

/// Usage, read from the chats on this computer: now, every five minutes, and when you ask.
fn read_usage(ask: mpsc::Receiver<()>) {
    let mut c = Collector::new(&st().data.join("usage.json")); loop {
        let r = c.refresh(&|done, all| if st().index.lock().unwrap().is_none() { ui::send(&["stats"], "usage", &json!({ "reading": { "done": done, "total": all } })); });
        match r { Ok(v) => { *st().index.lock().unwrap() = Some(v.clone()); ui::send(&["stats"], "usage", &v); if let Some(p) = st().phone.get() { p.send("usage", &v); } } Err(e) => { eprintln!("usage: {e}"); if st().index.lock().unwrap().is_none() { ui::send(&["stats"], "usage", &json!({ "error": "Couldn’t read the chats" })); } } }
        if let Err(mpsc::RecvTimeoutError::Disconnected) = ask.recv_timeout(Duration::from_secs(300)) { return; }
    }
}

/// The choices of the version before this one: paired phones, open widgets, meetings on or off. Places on the screen are counted in another way, so those start fresh.
fn old_choices(data: &Path) { let Some(d) = data.parent().map(|d| d.join("tokenling")) else { return }; if data.join("cards.json").exists() { return; } if let Some(mut o) = load(&d.join("cards.json")).filter(|o| o.is_object()) { for k in ["moved", "screen", "screen2", "studio", "wall"] { if let Some(m) = o.as_object_mut() { m.shift_remove(k); } } let _ = write_json(&data.join("cards.json"), &o); let _ = fs::copy(d.join("usage.json"), data.join("usage.json")); desk::take_login(&code()); } }

fn set_up(a: &AppHandle) -> Res<()> {
    let _ = A.set(a.clone()); let real = std::env::var_os("EVERYTHING_CLAUDE").map(PathBuf::from).unwrap_or_else(|| if cfg!(windows) { r"C:\Everything Claude".into() } else { home().join("Everything Claude") }); let own = std::env::var_os("TOKENLING_DATA").map(PathBuf::from); let data = own.clone().or_else(|| a.path().app_config_dir().ok()).ok_or("There is no folder for the app’s own files")?; fs::create_dir_all(&data).map_err(es)?; if own.is_none() || (cfg!(debug_assertions) && std::env::var_os("TOKENLING_RUN").is_some()) { old_choices(&data); }
    let first = !data.join("cards.json").exists() && !settings::read(&real).contains_key("look"); let mut cfg = load(&data.join("cards.json")).filter(|v| v.is_object()).unwrap_or_else(|| json!({})); if !cfg["moved"].is_object() { cfg["moved"] = json!({}); } if cfg["behind"].is_null() { cfg["behind"] = json!(true); }
    let core = Core::new(&real, Arc::new(Window), &code(), &data.join("log.txt")); let _ = core.0.old.set({ let r = real.clone(); Box::new(move || format!("Old chats, from Claude Code and the Claude app: one file each in {}, listed by title in {}. Old notes: {}. Search them with Grep when the person mentions something from before.", r.join("history").join("chats").display(), r.join("history").join("list.md").display(), r.join("history").join("memories").display())) });
    let _ = core.runner().0.past.set(Box::new(|t: Value| { let s = st(); let l = s.core.list(); let notes = s.notes.lock().unwrap(); let mut d: Vec<&str> = vec![]; for n in notes.iter().filter(|n| n["name"] == "MEMORY" && !text(n, "cwd").is_empty() && history::owner(text(n, "cwd"), &l) == text(&t, "project")) { if !d.contains(&text(n, "id")) { d.push(text(n, "id")); } } if d.is_empty() { String::new() } else { format!(" Earlier Claude chats left notes about this project. Read the ones that matter, starting with {}. They are background and can be out of date.", d[..d.len().min(3)].join(" and ")) } }));
    let act = { let c = core.clone(); move |o: &Value, said: &str| { let m = c.channels().main(); if o["do"] == "remember" { m.ask.remember(text(o, "text")) } else { engine::acts::act(&c, o, said, c.channels(), &m) } } }; let (w, l, k) = (core.clone(), core.clone(), core.clone());
    let call = Call::new(&real.join("channels").join(MAINID).join("call"), &real.join("claude-for-calls"), call::Around { words: Box::new(move || w.channels().words(&w.channels().main())), act: Box::new(act), tell: Box::new(|state, status, fix| ui::tell_me(json!({ "call": state, "status": status, "fix": fix }))), log: Box::new(move |said, did| { l.channels().main().ask.log(if said.is_empty() { "On the call" } else { said }, if did.is_empty() { "Done." } else { did }); ui::on(ui::tell_ask); }), save: Box::new(move |c| k.channels().main().ask.call(c)) });
    let (jobs, todo) = mpsc::channel::<Box<dyn FnOnce() + Send>>(); let (read, ask) = mpsc::channel(); let set = settings::read(&real); let window = set.get("layout") != Some(&json!("cards")); let look = ui::chosen(&real); let open: Vec<String> = cfg["open"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).filter(|c| c != "claude" && ui::name(c).is_some()).collect()).unwrap_or_else(|| vec!["stats".into(), "music".into()]);
    let (l, k) = (core.clone(), core.clone()); let team = Team::new(&real, &data.join("team.bin"), engine::team::Around { hide: Box::new(lock::hide), show: Box::new(lock::show), list: Box::new(move || l.list()), state: Box::new(move || k.state()) });
    let started = core.clone(); let _ = S.set(St { team, history: History::new(&real, None), demo: std::env::temp_dir().join(format!("tokenling-demo-{}", std::process::id())), real, data, core, call, notes: Default::default(), cfg: Mutex::new(cfg), ui: Mutex::new(ui::Ui::new(window, look, open)), index: Mutex::new(None), phone: OnceLock::new(), link: Mutex::new(json!({ "tail": "missing" })), me: Mutex::new(json!({ "call": "idle", "status": "Call, and just talk" })), media: Mutex::new(json!({ "has": false, "art": "" })), music: Mutex::new(None), jobs, read, quitting: AtomicBool::new(false), key: Default::default(), apps: Default::default(), login: engine::login::Login::new(ui::tell_login) });
    thread::Builder::new().name("windows".into()).spawn(move || for f in todo { let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)); }).map_err(es)?; let s = st(); s.save(); desk::dock(window); ui::theme();
    let demo = std::env::args().any(|x| x == "--demo"); menu::take_key(); menu::tray().map_err(es)?; menu::mac_quit().map_err(es)?; ui::on(move || { if demo { set_demo(true); } if ui::one_win() { ui::open_studio(); } else { ui::make("claude"); } ui::begin(); if first && !demo && !ui::one_win() { ui::pick_look(); } });
    // The heavy reading starts once the window is there.
    thread::spawn(move || { if let Err(e) = started.start() { ui::sorry(&format!("Your folder can’t be made: {e}")); ui::on(|| set_demo(true)); } let since = s.cfg("meetings").as_i64().unwrap_or(0); s.core.hear_meetings(since); s.call.watch(); listen_phone(); s.team.start(); s.team.tick(); }); thread::spawn(|| { st().login.look(); });
    s.history.start(|| { let h = &st().history; if !h.busy() { *st().notes.lock().unwrap() = h.notes(); } ui::send(&["window"], "old-news", &Value::Null); }); thread::spawn(move || read_usage(ask));
    let (tx, rx) = mpsc::channel(); *s.music.lock().unwrap() = Some(tx); thread::spawn(move || desk::media(rx, |v| { *st().media.lock().unwrap() = v; ui::tell_media(); }));
    let tick = |ms: u64, f: fn()| { thread::spawn(move || loop { thread::sleep(Duration::from_millis(ms)); if st().quitting.load(SeqCst) { return; } f(); }); };
    tick(1000, || ui::on(|| { ui::refresh(); ui::layer(); })); tick(1500, || if !ui::one_win() { ui::on(ui::settle); }); tick(20_000, || st().team.tick()); tick(30_000, || look_phone(json!({}))); tick(60_000, || ui::tell_me(json!({}))); tick(900_000, || { st().login.look(); }); Ok(())
}

/// Two copies on the same folder would do every job twice. The phone link's door shows whether another one is open, also the version before this one.
fn alone() -> bool { if std::env::var_os("EVERYTHING_CLAUDE").is_some() { return true; } let port = std::env::var("TOKENLING_PORT").ok().and_then(|p| p.parse::<u16>().ok()).unwrap_or(4713); std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(400)).is_err() }
fn stop() { let Some(s) = S.get() else { return }; if s.quitting.swap(true, SeqCst) { return; } s.login.stop(); s.call.stop(); s.core.stop(); s.history.stop(); if let Some(p) = s.phone.get() { p.close(); } s.save(); let _ = fs::remove_dir_all(&s.demo); }

fn main() {
    engine::browser::offer(); desk::programs(); let mut b = tauri::Builder::default(); if std::env::var_os("TOKENLING_DATA").is_none() { b = b.plugin(tauri_plugin_single_instance::init(|_, _, _| if S.get().is_some() { ui::on(ui::lift) })); }
    std::panic::set_hook(Box::new(|i| { eprintln!("{i}"); if let Some(s) = S.get() { use std::io::Write; if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(s.data.join("log.txt")) { let _ = writeln!(f, "{} {i}", store::now()); } } }));
    let a = b.plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|_, k, e| if e.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed { menu::pressed(k) }).build()).invoke_handler(tauri::generate_handler![ipc::live]).on_menu_event(|_, e| { let id = e.id().as_ref().to_string(); ui::on(move || menu::chosen(&id)); })
        .on_window_event(|w, e| { if S.get().is_none() { return; } let l = w.label().to_string(); match e {
            WindowEvent::CloseRequested { api, .. } if ui::may_close(&l) => { let _ = api; } WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); ui::on(move || ui::closing(&l)); }
            WindowEvent::Moved(p) => { let p = *p; ui::on(move || ui::moved(&l, p)); } WindowEvent::Resized(_) => ui::on(move || ui::sized(&l)), WindowEvent::Focused(false) => ui::away(), WindowEvent::ScaleFactorChanged { .. } => ui::on(ui::place), WindowEvent::Destroyed => ui::on(move || ui::gone(&l)), _ => {} } })
        .setup(|app| { if !alone() { use tauri_plugin_dialog::DialogExt; app.dialog().message("Tokenling is already open. Quit that one first, from its icon near the clock.").title("Tokenling").show(|_| std::process::exit(0)); return Ok(()); } set_up(app.handle())?; Ok(()) }).build(tauri::generate_context!()).expect("Tokenling could not start");
    a.run(|_, e| match e { RunEvent::ExitRequested { code: None, api, .. } => if S.get().is_none_or(|s| !s.quitting.load(SeqCst)) { api.prevent_exit() }, RunEvent::Exit => stop(), #[cfg(target_os = "macos")] RunEvent::Reopen { .. } => if ui::one_win() { ui::on(ui::open_studio) }, _ => {} });
}
/// Nothing here is a real question: is there something in it?
pub fn some(v: &Value) -> bool { yes(v) }
pub fn folder(d: &Path) -> Res<()> { fs::create_dir_all(d).map_err(es)?; if is_dir(d) { desk::open(&json!({ "folder": d })) } else { Err("That folder isn’t there".into()) } }
pub fn soon(ms: u64, f: impl FnOnce() + Send + 'static) { thread::spawn(move || { thread::sleep(Duration::from_millis(ms)); ui::on(f); }); }
pub fn now() -> u64 { millis() }
/// Did it work? Otherwise it is written down.
pub fn tr_err<T, X: std::fmt::Display>(r: Result<T, X>) -> bool { match r { Ok(_) => true, Err(e) => { eprintln!("window: {e}"); false } } }
