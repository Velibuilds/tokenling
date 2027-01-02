//! What the computer itself does for Tokenling: opening things, notifications, glass, music, starting when you log in. Windows and Mac each do it their own way.
use engine::sys::{es, is_dir, quiet, Res};
use serde_json::{json, Value};
use std::{path::Path, process::Command, sync::mpsc::Receiver};
use tauri::{window::{Effect, EffectState, EffectsBuilder}, WebviewWindow, WebviewWindowBuilder};

type Build<'a> = WebviewWindowBuilder<'a, tauri::Wry, tauri::AppHandle>;
const MAC: bool = cfg!(target_os = "macos");
fn out(c: &str, a: &[&str]) -> Option<String> { let r = quiet(Command::new(c).args(a)).output().ok()?; r.status.success().then(|| String::from_utf8_lossy(&r.stdout).trim().to_string()) }

/// Opens a link, a file, a folder, or shows a file in its folder, with whatever you use for that.
pub fn open(o: &Value) -> Res<()> {
    let t = |k: &str| o[k].as_str().filter(|s| !s.is_empty()); if let Some(l) = t("link") { let k = l.to_lowercase(); if !["https://", "http://", "mailto:", "wispr-flow://", "whatsapp://send?"].iter().any(|p| k.starts_with(p)) || l.chars().any(|c| c.is_control() || c == '"') { return Err("That link can’t be opened".into()); } return start(l, false); }
    if let Some(d) = t("folder") { if !is_dir(d) { return Err("That folder isn’t there".into()); } return start(d, false); } let (f, show) = match (t("file"), t("reveal")) { (Some(f), _) => (f, false), (_, Some(f)) => (f, true), _ => return Err("There is nothing to open".into()) }; if !Path::new(f).exists() { return Err("That file isn’t there".into()); } start(f, show)
}
#[cfg(windows)]
fn start(what: &str, reveal: bool) -> Res<()> {
    use windows::{core::{w, HSTRING, PCWSTR}, Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}}; let path = if what.contains("://") || what.starts_with("mailto:") { what.to_string() } else { what.replace('/', "\\") };
    let (f, a) = if reveal { (HSTRING::from("explorer.exe"), HSTRING::from(format!("/select,\"{path}\""))) } else { (HSTRING::from(path), HSTRING::new()) }; let r = unsafe { ShellExecuteW(None, w!("open"), &f, if reveal { PCWSTR(a.as_ptr()) } else { PCWSTR::null() }, None, SW_SHOWNORMAL) }; if r.0 as isize > 32 { Ok(()) } else { Err(match r.0 as isize { 31 => "No program is set to open that".into(), n => format!("Windows couldn’t open it ({n})") }) }
}
#[cfg(not(windows))]
fn start(what: &str, reveal: bool) -> Res<()> { let mut c = Command::new(if MAC { "open" } else { "xdg-open" }); if reveal && MAC { c.arg("-R"); } let r = c.arg(what).output().map_err(es)?; if r.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&r.stderr).trim().to_string()) } }

/// In the Dock with one window, out of it when it is only cards.
pub fn dock(_window: bool) { #[cfg(target_os = "macos")] { let _ = crate::app().set_activation_policy(if _window { tauri::ActivationPolicy::Regular } else { tauri::ActivationPolicy::Accessory }); } }
/// Real blur of what is behind a window: every Mac has it, and Windows 11 since 22H2. Without it the glass is simply less see-through.
pub fn frost(look: &str) -> bool { static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); ["glass", "liquid"].contains(&look) && *OK.get_or_init(blur) }
#[cfg(windows)]
fn blur() -> bool { reg("HKLM", r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|b| b.parse::<u32>().ok()).is_some_and(|b| b >= 22621) }
#[cfg(not(windows))]
fn blur() -> bool { MAC }
pub fn glass(b: Build<'static>) -> Build<'static> { b.transparent(true).effects(if MAC { EffectsBuilder::new().effect(Effect::UnderWindowBackground).state(EffectState::Active).build() } else { EffectsBuilder::new().effect(Effect::Acrylic).build() }) }
/// Shown without taking the keyboard.
pub fn show_quietly(w: &WebviewWindow) { if !w.is_visible().unwrap_or(false) { let _ = w.set_focusable(false); let _ = w.show(); let _ = w.set_focusable(true); } }

#[cfg(windows)]
fn reg(root: &str, key: &str, name: &str) -> Option<String> { use winreg::{enums::*, RegKey}; RegKey::predef(match root { "HKLM" => HKEY_LOCAL_MACHINE, "HKCR" => HKEY_CLASSES_ROOT, _ => HKEY_CURRENT_USER }).open_subkey(key).ok()?.get_value::<String, _>(name).ok() }
pub fn has_wispr() -> bool { #[cfg(windows)] { reg("HKCR", "wispr-flow", "URL Protocol").is_some() || reg("HKCR", r"wispr-flow\shell\open\command", "").is_some() } #[cfg(not(windows))] { is_dir("/Applications/Wispr Flow.app") || is_dir(engine::sys::home().join("Applications/Wispr Flow.app")) } }
pub fn your_name() -> String { let first = |s: String| s.split_whitespace().next().unwrap_or("").to_string(); if MAC { static N: std::sync::OnceLock<String> = std::sync::OnceLock::new(); let n = N.get_or_init(|| first(out("id", &["-F"]).unwrap_or_default())); if !n.is_empty() { return n.clone(); } } std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default() }

// ---- notifications
#[cfg(windows)]
const ID: &str = "app.tokenling.desktop";
/// Windows only shows a notification from a program it knows by name.
#[cfg(windows)]
fn known() { use winreg::{enums::HKEY_CURRENT_USER, RegKey}; use windows::{core::HSTRING, Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID}; let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(ID)) }; let icon = crate::st().data.join("icon.png"); let _ = std::fs::write(&icon, include_bytes!("../icons/icon.png")); if let Ok((k, _)) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!(r"Software\Classes\AppUserModelId\{ID}")) { let _ = k.set_value("DisplayName", &"Tokenling"); let _ = k.set_value("IconUri", &icon.to_string_lossy().replace("/", "\\")); } }
#[cfg(windows)]
pub fn notify(title: &str, body: &str, click: impl Fn() + Send + 'static) { use tauri_winrt_notification::Toast; static KNOWN: std::sync::Once = std::sync::Once::new(); KNOWN.call_once(known); if let Err(e) = Toast::new(ID).title(title).text1(body).on_activated(move |_| { click(); Ok(()) }).show() { eprintln!("notification: {e}"); } }
#[cfg(target_os = "macos")]
pub fn notify(title: &str, body: &str, click: impl Fn() + Send + 'static) { let (t, b) = (title.to_string(), body.to_string()); std::thread::spawn(move || { use mac_notification_sys::{Notification, NotificationResponse}; if let Ok(NotificationResponse::Click | NotificationResponse::ActionButton(_)) = Notification::new().title(&t).message(&b).wait_for_click(true).send() { click(); } }); }
#[cfg(not(any(windows, target_os = "macos")))]
pub fn notify(title: &str, body: &str, _click: impl Fn() + Send + 'static) { let _ = Command::new("notify-send").args([title, body]).spawn(); }

// ---- starting when you log in
fn exe() -> String { std::env::current_exe().map(|e| e.to_string_lossy().to_string()).unwrap_or_default() }
#[cfg(windows)]
static RUN: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| std::env::var("TOKENLING_RUN").ok().filter(|_| cfg!(debug_assertions)).unwrap_or(r"Software\Microsoft\Windows\CurrentVersion\Run".into())); // another place only while testing
#[cfg(windows)]
pub fn at_login() -> bool { reg("HKCU", &RUN, "Tokenling").is_some_and(|v| v.trim_matches('"').eq_ignore_ascii_case(&exe())) }
/// The Electron version of this same folder started with Windows: from now on this one does, in its place.
#[cfg(windows)]
pub fn take_login(code: &std::path::Path) {
    use winreg::{enums::*, RegKey}; let Ok(k) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(&*RUN, KEY_READ | KEY_WRITE) else { return }; let Ok(here) = std::fs::canonicalize(code) else { return };
    let old: Vec<String> = k.enum_values().flatten().map(|(n, _)| n).filter(|n| n.starts_with("electron.app.")).filter(|n| k.get_value::<String, _>(n).is_ok_and(|v| v.replace("\\\"", "\"").split('"').rfind(|p| !p.trim().is_empty()).is_some_and(|p| std::fs::canonicalize(p.trim()).is_ok_and(|p| p == here)))).collect();
    if !old.is_empty() && set_login(true).is_ok() { for n in old { let _ = k.delete_value(n); } }
}
#[cfg(not(windows))]
pub fn take_login(_: &std::path::Path) {}
#[cfg(windows)]
pub fn set_login(on: bool) -> Res<()> { use winreg::{enums::HKEY_CURRENT_USER, RegKey}; let k = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&*RUN).map_err(es)?.0; if on { k.set_value("Tokenling", &format!("\"{}\"", exe())).map_err(es) } else { match k.delete_value("Tokenling") { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(es(e)), _ => Ok(()) } } }
#[cfg(not(windows))]
fn agent() -> std::path::PathBuf { engine::sys::home().join("Library").join("LaunchAgents").join("tokenling.plist") }
#[cfg(not(windows))]
pub fn at_login() -> bool { agent().exists() }
#[cfg(not(windows))]
pub fn set_login(on: bool) -> Res<()> {
    let f = agent(); if !on { return match std::fs::remove_file(&f) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(es(e)), _ => Ok(()) }; } if let Some(d) = f.parent() { std::fs::create_dir_all(d).map_err(es)?; } let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"); let env = std::env::var("EVERYTHING_CLAUDE").map(|v| format!("<key>EnvironmentVariables</key><dict><key>EVERYTHING_CLAUDE</key><string>{}</string></dict>\n", x(&v))).unwrap_or_default();
    std::fs::write(f, format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>tokenling</string>\n<key>ProgramArguments</key><array><string>{}</string></array>\n{env}<key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n", x(&exe()))).map_err(es)
}

/// An app that isn't started from a terminal gets a short list of program folders on a Mac, without Homebrew, nvm or Claude Code. The list from your own shell is added.
pub fn programs() {
    if !MAC { return; } let h = engine::sys::home(); let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into()); let (t, r) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = t.send(out(&sh, &["-ilc", "printf '<<%s>>' \"$PATH\""])); });
    let own = r.recv_timeout(std::time::Duration::from_secs(6)).ok().flatten().and_then(|s| Some(s.split_once("<<")?.1.split_once(">>")?.0.to_string())).unwrap_or_default(); let mut l: Vec<String> = vec![]; let more = [h.join(".local/bin"), h.join(".claude/local"), "/opt/homebrew/bin".into(), "/usr/local/bin".into()].map(|p: std::path::PathBuf| p.to_string_lossy().to_string());
    for d in own.split(':').chain(std::env::var("PATH").unwrap_or_default().split(':')).map(String::from).chain(more) { if d.starts_with('/') && !l.contains(&d) { l.push(d); } } std::env::set_var("PATH", l.join(":"));
}

// ---- screens and music
#[cfg(windows)]
#[path = "win.rs"]
mod win;
#[cfg(windows)]
pub fn moon() -> Option<String> { win::moon() }
#[cfg(not(windows))]
pub fn moon() -> Option<String> { None }
#[cfg(windows)]
pub fn settle(l: &[WebviewWindow]) { win::settle(&l.iter().filter_map(|w| w.hwnd().ok().map(|h| h.0 as isize)).collect::<Vec<_>>()); }
/// What is playing, told only when it changed.
pub fn media(cmds: Receiver<String>, show: impl Fn(Value)) { let last = std::cell::RefCell::new(json!({ "has": false, "art": "" })); let say = |mut v: Value| { for k in ["pos", "dur"] { if let Some(n) = v[k].as_f64() { v[k] = json!((n * 10.0).round() / 10.0); } } if *last.borrow() != v { *last.borrow_mut() = v.clone(); show(v); } }; #[cfg(windows)] win::media(cmds, say); #[cfg(target_os = "macos")] mac::media(cmds, say); #[cfg(not(any(windows, target_os = "macos")))] { let _ = (cmds, say); } }

/// Spotify and Apple Music, asked only while one of them is open. macOS asks you once whether that is all right.
#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{sync::mpsc::RecvTimeoutError, time::Duration};
    fn js(s: &str) -> Option<String> { out("osascript", &["-l", "JavaScript", "-e", s]) }
    fn ask(a: &str) -> Value { let more = if a == "Spotify" { "/ 1000, cover: t.artworkUrl()" } else { "" }; js(&format!("const a = Application({a:?}); let o = {{ has: false }}; try {{ const t = a.currentTrack, s = String(a.playerState()); if (s !== 'stopped') o = {{ has: true, playing: s === 'playing', title: t.name(), artist: t.artist(), pos: a.playerPosition(), dur: t.duration() {more} }}; }} catch (e) {{ if (/-1743|not allowed/i.test(String(e) + e.errorNumber)) o.denied = true; }} JSON.stringify(o)")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({})) }
    fn cover(u: &str) -> Option<String> { let h = u.strip_prefix("https://")?.split('/').next()?; if !(h.ends_with(".scdn.co") || h.ends_with(".spotifycdn.com")) { return None; } let a: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into(); super::pixel_art(&a.get(u).call().ok()?.body_mut().with_config().limit(8 << 20).read_to_vec().ok()?) }
    pub fn media(cmds: Receiver<String>, show: impl Fn(Value)) {
        let (mut key, mut art) = (String::new(), String::new()); loop {
            let (mut app, mut o, mut wait) = ("", json!({ "has": false }), 2500); for a in ["Spotify", "Music"] { if out("pgrep", &["-x", a]).is_none() { continue; } let x = ask(a); if x["denied"] == true { wait = 60_000; } if x["has"] == true && (o["has"] != true || (x["playing"] == true && o["playing"] != true)) { o = x; app = a; } }
            let u = o.as_object_mut().and_then(|m| m.shift_remove("cover")).and_then(|c| c.as_str().map(String::from)).unwrap_or_default(); let k = if o["has"] == true { format!("{}|{}", o["title"], o["artist"]) } else { String::new() }; if k != key { key = k; art = cover(&u).unwrap_or_default(); } o["art"] = json!(art); show(o);
            match cmds.recv_timeout(Duration::from_millis(wait)) { Ok(c) => { let does = match c.as_str() { "play" => "playpause", "next" => "nextTrack", _ => "previousTrack" }; if !app.is_empty() { js(&format!("Application({app:?}).{does}();")); } } Err(RecvTimeoutError::Disconnected) => return, _ => {} }
        }
    }
}
/// Shrinks a cover to 17 x 17 big pixels.
pub fn pixel_art(bytes: &[u8]) -> Option<String> {
    use base64::Engine; let i = image::load_from_memory(bytes).ok()?; let n = i.width().min(i.height());
    let s = i.crop_imm((i.width() - n) / 2, (i.height() - n) / 2, n, n).resize_exact(17, 17, image::imageops::FilterType::Triangle); let mut out = std::io::Cursor::new(vec![]);
    s.write_to(&mut out, image::ImageFormat::Png).ok()?; Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out.into_inner())))
}
