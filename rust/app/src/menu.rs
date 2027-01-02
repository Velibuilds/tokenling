//! The right-click menu, the icon near the clock, and the keys that work everywhere.
use crate::{app, desk, folder, ipc, set_demo, some, st, ui, unpack, STARTER};
use engine::{agents, runner::ask_to_quit, settings, sys::millis};
use serde_json::{json, Value};
use std::{collections::BTreeSet, thread};
use tauri::{menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

const MAC: bool = cfg!(target_os = "macos");
fn keys(k: &str) -> String { k.replace("Alt", if MAC { "Option" } else { "Alt" }) }
/// The first of these that no other program has taken. "talk" in cards.json picks your own.
pub fn take_key() {
    let g = app().global_shortcut(); let own = st().cfg("talk"); let _ = g.register("Ctrl+Alt+E"); for k in [own.as_str().unwrap_or(""), if MAC { "Ctrl+Alt+V" } else { "Ctrl+Alt+Space" }, "Ctrl+Alt+T", "Ctrl+Alt+C"] { let k = k.replace("Control", "Ctrl"); if !k.is_empty() && g.register(k.as_str()).is_ok() { *st().key.lock().unwrap() = keys(&k); break; } }
    let k = st().key.lock().unwrap().clone(); ui::tell_me(json!({ "status": if k.is_empty() { "Call, and just talk".into() } else { format!("{k} calls Claude") } }));
}
pub fn pressed(k: &Shortcut) { if "Ctrl+Alt+E".parse::<Shortcut>().is_ok_and(|e| e == *k) { ui::on(ui::toggle); } else { thread::spawn(ipc::call); } }
pub fn tray() -> tauri::Result<()> {
    let mut px = vec![0u8; 32 * 32 * 4]; for i in 0..1024 { let (x, y) = (i % 32 / 2, i / 32 / 2); let on = x > 1 && x < 14 && y > 2 && y < 13; let eye = on && (x == 5 || x == 10) && y > 5 && y < 9; px[i * 4..i * 4 + 4].copy_from_slice(&if eye { [20, 20, 19, 255] } else if on { [217, 119, 87, 255] } else { [0; 4] }); }
    TrayIconBuilder::with_id("tray").icon(tauri::image::Image::new_owned(px, 32, 32)).tooltip("Tokening").show_menu_on_left_click(MAC).on_tray_icon_event(|_, e| match e {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } if !MAC => ui::on(ui::toggle), TrayIconEvent::Enter { .. } => ui::on(fill), _ => {} }).build(app())?; ui::on(fill); Ok(())
}
/// The icon's menu has to be there before the click, so it is made when the mouse arrives.
fn fill() { static AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0); use std::sync::atomic::Ordering::SeqCst; if millis() < AT.load(SeqCst) + 1000 { return; } AT.store(millis(), SeqCst); if let (Some(t), Ok(m)) = (app().tray_by_id("tray"), all()) { let _ = t.set_menu(Some(m)); } }

enum M { Go(String, String, bool), Tick(String, String, bool, bool), Line, Sub(String, bool, Vec<M>) }
fn go(id: &str, t: impl Into<String>) -> M { M::Go(id.into(), t.into(), true) }
fn tick(id: impl Into<String>, t: impl Into<String>, on: bool) -> M { M::Tick(id.into(), t.into(), true, on) }
fn build(l: Vec<M>) -> tauri::Result<Vec<Box<dyn IsMenuItem<Wry>>>> {
    let a = app(); let t = |s: String| s.replace('&', "&&"); l.into_iter().map(|m| -> tauri::Result<Box<dyn IsMenuItem<Wry>>> { Ok(match m { M::Line => Box::new(PredefinedMenuItem::separator(a)?), M::Go(id, s, on) => Box::new(MenuItem::with_id(a, id, t(s), on, None::<&str>)?), M::Tick(id, s, on, yes) => Box::new(CheckMenuItem::with_id(a, id, t(s), on, yes, None::<&str>)?), M::Sub(s, on, l) => { let l = build(l)?; let r: Vec<&dyn IsMenuItem<Wry>> = l.iter().map(|x| &**x).collect(); Box::new(Submenu::with_items(a, t(s), on, &r)?) } }) }).collect()
}
/// The apps connected to your Claude. Asking takes a while, so the menu shows what was known a moment ago.
fn look_apps() { { let mut a = st().apps.lock().unwrap(); if millis() < a.0 + 60_000 { return; } a.0 = millis(); } thread::spawn(|| { let l = settings::apps(&agents::claude_cmd()); if !l.is_empty() { st().apps.lock().unwrap().1 = l; } }); }
fn setup() -> Vec<M> {
    look_apps(); let s = st(); let c = &s.core; let wa = c.meetings().0.whatsapp.as_ref(); if let Some(w) = wa { w.look(true); } let (now, set) = (agents::chosen(&s.real), settings::read(&s.real)); let look = s.ui.lock().unwrap().look.clone(); let mut ai: Vec<M> = [("claude", "Claude Code"), ("codex", "Codex")].iter().map(|(id, n)| { let there = agents::there(id); M::Tick(format!("agent:{id}"), format!("{n}{}", if there { "" } else { " (not installed)" }), there, now.id == *id) }).collect(); if now.id == "own" { ai.push(tick("", now.name.clone(), true)); }
    let cals = c.outbox().calendars(); let bare = |n: &str| n.strip_prefix("claude.ai ").unwrap_or(n).to_string(); let more: Vec<String> = s.apps.lock().unwrap().1.iter().filter(|n| n.to_lowercase().contains("calendar") && !cals.iter().any(|x| x.1 == **n)).cloned().collect(); let mut cal: Vec<M> = cals.iter().map(|x| tick(format!("cal-off:{}", x.0), x.0.clone(), true)).collect(); cal.extend(more.iter().map(|n| tick(format!("cal-on:{n}"), bare(n), false))); if cal.is_empty() { cal.push(M::Go("".into(), "None connected to your Claude. Invites open in your calendar app".into(), false)); }
    let picked = chats(&set); let names: BTreeSet<String> = picked.iter().cloned().chain(wa.map(|w| w.names()).unwrap_or_default()).collect(); let wl = if names.is_empty() { vec![M::Go("".into(), if wa.is_some_and(|w| w.found()) { "A chat shows up here after it sends you a notification" } else if MAC { "Not on a Mac yet. Calls come in through Wispr Flow" } else { "Windows notifications weren’t found" }.into(), false)] } else { names.iter().map(|n| tick(format!("whatsapp:{n}"), n.clone(), picked.contains(n))).collect() };
    let mut looks: Vec<M> = ui::LOOKS.iter().map(|l| tick(format!("look:{}", l.0), l.1, look == l.0)).collect(); looks.extend([M::Line, go("looks", "See them side by side")]);
    vec![M::Sub("Look".into(), true, looks), go("claude-login", "Log in with Claude..."), M::Sub("The AI that does the work".into(), true, ai), M::Sub("Calendar for invites".into(), true, cal), M::Sub("WhatsApp chats to read".into(), true, wl), M::Go("documents".into(), "My documents folder".into(), c.papers().kinds().is_empty()), go("settings", "Open settings.json")]
}
fn chats(set: &serde_json::Map<String, Value>) -> Vec<String> { set.get("whatsapp").and_then(|l| l.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }
pub fn all() -> tauri::Result<Menu<Wry>> {
    let s = st(); let c = &s.core; let set = settings::read(&s.real); let one = ui::one_win(); let on = |k: &str| set.get(k) == Some(&json!(true)); let key = s.key.lock().unwrap().clone(); let going = c.keepers().hearing(); let idle = |w: &str| !going.iter().any(|g| g["id"] == w); let paper = !c.papers().kinds().is_empty(); let (f1, f2, l) = (ui::first(), ui::second(), ui::screens()); let picked = some(&s.cfg("screen"));
    let screen = |k: &str| -> Vec<M> { l.iter().enumerate().map(|(i, m)| { let t = format!("Screen {}: {} x {}", i + 1, m.size().width, m.size().height); let n = m.name().cloned().unwrap_or_default(); let is = |x: &Option<tauri::Monitor>| x.as_ref().is_some_and(|x| x.position() == m.position()); if k == "screen" { tick(format!("screen:{n}"), t, picked && is(&f1)) } else { M::Tick(format!("screen2:{n}"), t, !is(&f1), is(&f2)) } }).collect() };
    let mut v = vec![go("toggle", format!("Bring to front or hide ({})", keys("Ctrl+Alt+E"))), go("call", format!("Call Everything{}", if key.is_empty() { String::new() } else { format!(" ({key})") })), go("clear", "New chat with Everything"), go("board", "Open the board"),
        M::Sub("Layout".into(), true, vec![tick("layout:window", "One window", one), tick("layout:cards", "Cards on the desktop", !one)]), M::Sub("Widgets".into(), true, ui::CARDS[1..].iter().filter(|c| !one || c.0 != "chan").map(|c| tick(format!("card:{}", c.0), c.1, ui::up(c.0))).collect())];
    if !one { let mut a = vec![tick("screen:", "Moon wallpaper, or the main one", !picked)]; a.extend(screen("screen")); v.extend([M::Sub("Screen".into(), true, a), M::Sub("Second screen".into(), l.len() > 2, screen("screen2")), go("back", "Put cards back")]); }
    v.extend([tick("meetings", format!("Take work from my meetings{}", if c.meetings().0.wispr.found() { "" } else { " (Wispr Flow not found)" }), some(&s.cfg("meetings"))), M::Sub("My setup".into(), true, setup()),
        M::Sub("Agents that keep going".into(), true, vec![tick("keep:improver", "Improver: ideas for Tokening, once a day", on("improver")), tick("keep:caretaker", "Caretaker: checks one project a day", on("caretaker")), tick("selfImprove", "Every agent learns from what you correct", set.get("selfImprove") != Some(&json!(false))), M::Line, M::Go("run:improver".into(), "Look for improvements now".into(), idle("improver")), M::Go("run:caretaker".into(), "Check the next project now".into(), idle("caretaker"))]),
        M::Sub("Agents at the same time".into(), true, { let now = set.get("atOnce").and_then(|v| v.as_u64()); let mut l = vec![tick("atonce:", format!("As many as this computer carries ({})", settings::fits()), now.is_none())]; l.extend([4u64, 8, 16, 24].map(|n| tick(format!("atonce:{n}"), n.to_string(), now == Some(n)))); l.push(tick("atonce:0", "No limit", now == Some(0))); l }),
        tick("carryOn", "Carry on by itself after a limit or a restart", set.get("carryOn") != Some(&json!(false))), tick("notify", "Notifications", set.get("notify") != Some(&json!(false))), go("own", "Use another Claude account for calls...")]);
    if !one { v.push(tick("behind", "Stay behind other windows", some(&s.cfg("behind")))); }
    v.extend([M::Line, tick("demo", "Demo work", c.demo()), go("folder", "Open the folder"), M::Go("papers".into(), "My documents".into(), paper), go("add", "Add a project folder..."), go("usage", "Read usage again"), M::Line, tick("login", if MAC { "Open at login" } else { "Start with Windows" }, desk::at_login()), go("quit", "Quit")]);
    let l = build(v)?; Menu::with_items(app(), &l.iter().map(|x| &**x as &dyn IsMenuItem<Wry>).collect::<Vec<_>>())
}
/// Runs on the windows' own thread.
pub fn chosen(id: &str) {
    let s = st(); let c = &s.core; let set = settings::read(&s.real); let (k, v) = id.split_once(':').unwrap_or((id, "")); let say = |r: Result<(), String>| if let Err(e) = r { ui::sorry(&e); }; let flip = |k: &str| s.set(k, Some(json!(set.get(k) != Some(&json!(true)))));
    match k {
        "toggle" => ui::toggle(), "call" => { thread::spawn(ipc::call); } "clear" => ipc::clear_ask(&Value::Null), "board" => ui::open_wall(), "layout" => ui::set_layout(v), "card" => if ui::up(v) { ui::close_card(v) } else { ui::show_card(v) }, "back" => ui::put_back(),
        "screen" => { { let mut c = s.cfg.lock().unwrap(); if v.is_empty() { if let Some(o) = c.as_object_mut() { o.shift_remove("screen"); } } else { c["screen"] = json!(v); } } s.keep("moved", json!({})); ui::place(); } "screen2" => { s.keep(k, json!(v)); ui::place(); }
        "meetings" => { let on = !some(&s.cfg(k)); let at = if on { millis() as i64 } else { 0 }; s.keep(k, json!(at)); c.hear_meetings(at); } "agent" => s.set(k, Some(json!(v))), "look" => ui::set_look(v), "looks" => ui::pick_look(),
        "cal-off" | "cal-on" => { let mut l: serde_json::Map<String, Value> = c.outbox().calendars().into_iter().map(|(a, b)| (a, json!(b))).collect(); if k == "cal-off" { l.shift_remove(v); } else { l.insert(v.strip_prefix("claude.ai ").unwrap_or(v).into(), json!(v)); } s.set("calendars", Some(Value::Object(l))); }
        "whatsapp" => { let mut l = chats(&set); if l.iter().any(|x| x == v) { l.retain(|x| x != v); } else { l.push(v.into()); } s.set(k, Some(json!(l))); }
        "documents" => { let d = s.real.join("documents"); if !d.exists() { say(unpack(STARTER, &d)); } say(folder(&d.join("brands"))); } "settings" => { let f = s.real.join("settings.json"); if !f.exists() { s.set("look", set.get("look").cloned()); } say(desk::open(&json!({ "file": f }))); }
        "atonce" => { s.set("atOnce", v.parse::<u64>().ok().map(|n| json!(n))); c.runner().next(); }
        "keep" => flip(v), "run" => say(c.keepers().run(v, "")), "notify" | "carryOn" | "selfImprove" => s.set(k, if set.get(k) == Some(&json!(false)) { None } else { Some(json!(false)) }), "claude-login" => { ui::lift(); say(s.login.start()); } "own" => { thread::spawn(|| ipc::set_up_calls("own")); } "behind" => { s.keep(k, json!(!some(&s.cfg(k)))); ui::settle(); }
        "demo" => set_demo(!c.demo()), "folder" => say(folder(&c.root())), "papers" => say(folder(&c.papers().clients().dir())), "add" => ipc::add_project(), "usage" => { let _ = s.read.send(()); } "login" => say(desk::set_login(!desk::at_login())), "quit" => quit(), _ => {}
    }
}
/// Every Quit comes through here. Quitting stops the running jobs, so with any of those it asks first. The computer shutting down doesn't come this way, so nothing holds that up.
fn quit() {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst}; use tauri_plugin_dialog::{DialogExt, MessageDialogButtons}; static OPEN: AtomicBool = AtomicBool::new(false);
    let Some(q) = ask_to_quit(st().core.runner().running()) else { return leave() }; if OPEN.swap(true, SeqCst) { return; }
    // Closing the question counts as the second button, so that one has to be the one that keeps it open.
    app().dialog().message(q).title("Tokening").buttons(MessageDialogButtons::OkCancelCustom("Quit anyway".into(), "Keep it open".into())).show(|yes| { OPEN.store(false, SeqCst); if yes { ui::on(leave); } });
}
fn leave() { ui::remember("studio"); ui::remember("wall"); app().exit(0); }
/// The Quit in a Mac's own app menu (Cmd+Q) ends the app by itself. This puts one there that comes through here.
pub fn mac_quit() -> tauri::Result<()> {
    if !MAC { return Ok(()); } let Some(m) = app().menu() else { return Ok(()) }; let l = m.items()?; let Some(s) = l.first().and_then(|x| x.as_submenu()) else { return Ok(()) };
    let n = s.items()?.len(); if n > 0 { s.remove_at(n - 1)?; } s.append(&MenuItem::with_id(app(), "quit", "Quit Tokening", true, Some("Cmd+Q"))?)
}
