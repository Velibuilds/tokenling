//! What the pages and your phone ask for. Each page call has the same name here as in src/preload.js.
use crate::{app, desk, folder, look_phone, phone_info, set_demo, some, st, ui};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use engine::{ask::Say, channels::MAINID, history::owner, store::text, sys::{base, cut, es, is_dir, millis, write_json, Res, WORDS}, todo};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::mpsc, thread};
use tauri::WebviewWindow;

const BIG: u64 = 50 << 20;
fn yes(r: Res<Value>) -> Value { match r { Ok(v) => if v.get("ok").is_some() { v } else { let mut o = json!({ "ok": true }); for (k, x) in v.as_object().into_iter().flatten() { o[k] = x.clone(); } o }, Err(e) => json!({ "ok": false, "error": e }) } }
fn no(e: &str) -> Value { json!({ "ok": false, "error": e }) }

/// Every call from a page comes through here: which one, with what, and from which card. It may take its time, so it never runs where windows are drawn.
#[tauri::command]
pub async fn live(w: WebviewWindow, f: String, a: Vec<Value>, from: String) -> Value { let l = w.label().to_string(); tauri::async_runtime::spawn_blocking(move || { let from = if l == "studio" { from } else { l.clone() }; page(&w, &f, &a, &from) }).await.unwrap_or(Value::Null) }

/// The first question waits until your projects are known, or Claude would say there are none.
fn ask_now(q: &str, spoken: bool, to: &str, files: Vec<String>, done: Option<mpsc::Sender<(String, String)>>) -> bool { let c = &st().core; if c.list().is_empty() { c.look(); } let say = Say { q: q.into(), spoken, from: String::new(), files }; c.channels().ask(to, say, done.map(|d| Box::new(move |t: &engine::ask::Turn| { let _ = d.send((t.text.clone(), t.error.clone())); }) as Box<dyn FnOnce(&engine::ask::Turn) + Send>)) }
fn chat(to: &Value) -> Option<std::sync::Arc<engine::channels::Channel>> { let t = to.as_str().unwrap_or(""); st().core.channels().get(if t.is_empty() { MAINID } else { t }) }
fn stop_ask(to: &Value) { if let Some(c) = chat(to) { c.ask.stop(false); } }
pub fn clear_ask(to: &Value) { if let Some(c) = chat(to) { c.ask.clear(); } }
fn media(c: &str) { if ["play", "next", "prev"].contains(&c) { if let Some(t) = &*st().music.lock().unwrap() { let _ = t.send(c.into()); } } }
/// A picture that belongs to an idea on Your yes, small enough for a phone.
fn picture(id: &str) -> String { st().core.keepers().picture(id).ok().and_then(|f| small(&f)).unwrap_or_default() }
fn small(f: &Path) -> Option<String> {
    let i = image::ImageReader::open(f).ok()?.with_guessed_format().ok()?.decode().ok()?; let (w, h) = (i.width(), i.height()); let i = i.crop_imm(0, 0, w, h.min((w as f64 * 1.6).round() as u32)); let i = if w > 640 { i.resize(640, u32::MAX, image::imageops::FilterType::Triangle) } else { i }; let mut o = std::io::Cursor::new(vec![]); i.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut o, 80)).ok()?; Some(format!("data:image/jpeg;base64,{}", B64.encode(o.into_inner())))
}
/// A picture of a post. The page gives a name and a number, never a place on the disk.
fn post_picture(id: &str, n: u64, phone: bool) -> Value {
    let c = &st().core; if c.demo() { return Value::Null; } let Ok(f) = c.content().picture(id, n as usize) else { return Value::Null }; if phone { return json!(small(&f)); }
    let kind = match f.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() { "jpg" | "jpeg" => "jpeg", "webp" => "webp", _ => "png" }; fs::read(&f).map_or(Value::Null, |b| json!(format!("data:image/{kind};base64,{}", B64.encode(b))))
}
/// A file you drop on the message box is copied into the chat's own folder, so Claude can read it there.
fn add_file(to: &Value, name: &str, put: impl FnOnce(&Path) -> Res<()>) -> Res<Value> {
    let c = chat(to).or_else(|| chat(&Value::Null)).ok_or("That channel is gone")?; let d = c.ask.file("files"); let mut s = String::new(); for ch in name.chars() { if ch.is_alphanumeric() || "._ -".contains(ch) { s.push(ch); } else if !s.ends_with('-') { s.push('-'); } } let s = s.trim_start_matches(['.', ' ']); let n = s.chars().count(); let s: String = s.chars().skip(n.saturating_sub(80)).collect(); let s = if s.is_empty() { "file".to_string() } else { s };
    let f = d.join(format!("{}-{s}", engine::sys::b36(millis()))); fs::create_dir_all(&d).map_err(es)?; put(&f)?; Ok(json!({ "path": f, "name": s }))
}
fn pick(files: bool, zip: bool) -> Vec<PathBuf> { use tauri_plugin_dialog::DialogExt; let mut d = app().dialog().file(); if zip { d = d.set_title("Pick the zip files from your Claude export").add_filter("Claude export", &["zip"]); } if let Some(w) = tauri::Manager::get_webview_window(app(), "studio") { d = d.set_parent(&w); } let l = if files { d.blocking_pick_files().unwrap_or_default() } else { d.set_title("Pick a project folder").blocking_pick_folder().into_iter().collect() }; l.into_iter().filter_map(|f| f.into_path().ok()).collect() }
pub fn add_project() { thread::spawn(|| if let Some(d) = pick(false, false).first() { if let Err(e) = engine::projects::add(&st().real, &d.to_string_lossy()) { return ui::sorry(&e); } st().core.look(); }); }

/// A voice call: Claude's own /voice call, out of sight.
pub fn call() { let s = st(); if s.core.demo() { return ui::tell_me(json!({ "status": "Leave the demo first" })); } let fix = s.call.fix(); if s.call.state() == "idle" && !fix.is_empty() { return set_up_calls(fix); } s.call.press(); }
/// A window you can see, for what only you can do: trust the folder, or sign in. "own" keeps a sign-in just for calls, next to the one you work with.
pub fn set_up_calls(kind: &str) {
    let c = &st().call; c.hang_up(); let go = || -> Res<bool> {
        c.room()?; if kind == "own" { fs::create_dir_all(c.own()).map_err(es)?; } let again = kind == "own" && !c.signed().is_empty(); let mut l = engine::call::Call::cmd(); if again { l.push("/login".into()); } let (off, own) = c.env(); let own = own.or_else(|| (kind == "own").then(|| c.own().to_path_buf()));
        let mut p = if cfg!(target_os = "macos") { let q = |x: &str| format!("'{}'", x.replace('\'', "'\\''")); let f = c.dir().join("set-up.command"); let s = format!("#!/bin/bash\ncd {}\nexport PATH={}\n{}exec {}\n", q(&c.dir().to_string_lossy()), q(&std::env::var("PATH").unwrap_or_default()), own.as_ref().map(|o| format!("export CLAUDE_CONFIG_DIR={}\n", q(&o.to_string_lossy()))).unwrap_or_default(), l.iter().map(|x| q(x)).collect::<Vec<_>>().join(" ")); fs::write(&f, s).map_err(es)?; #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).map_err(es)?; } let mut p = Command::new("open"); p.args(["-a", "Terminal"]).arg(f); p }
            else if cfg!(windows) { let mut p = Command::new("cmd.exe"); p.args(["/d", "/c", "start", "Set up calls", "/d"]).arg(c.dir()).args(&l); engine::sys::quiet(&mut p); p } else { let mut p = Command::new("x-terminal-emulator"); p.arg("-e").args(&l); p };
        for k in off { p.env_remove(k); } if let Some(o) = own { p.env("CLAUDE_CONFIG_DIR", o); } p.current_dir(c.dir()).spawn().map_err(es)?; Ok(again) };
    match go() { Ok(again) => { c.forget_fix(); ui::tell_me(json!({ "fix": "", "status": if again { "Pick your other account in the browser. Then close the terminal and press Call" } else if kind == "own" { "Sign in there and trust the folder. Then close it and press Call" } else { "Say yes there, close it, and press Call" } })) } Err(e) => ui::tell_me(json!({ "status": cut(&e, 120) })) }
}
fn web(u: &str, only: &str) { let l = u.to_lowercase(); let ok = if only.is_empty() { l.starts_with("https://") || l.starts_with("http://") } else { l.starts_with(&format!("https://{only}/")) }; if ok && !u.chars().any(|c| c.is_control() || c == '"') { if let Err(e) = desk::open(&json!({ "link": u })) { eprintln!("link: {e}"); } } }
/// The documents of one channel: its business, or all clients.
fn open_docs(id: &str) { let c = st().core.papers().clients(); let d = match st().core.channels().get(id) { Some(x) if x.brands.len() == 1 => c.home(&x.brands[0]), _ => c.dir() }; if let Err(e) = folder(&d) { ui::sorry(&e); } }
/// Only papers and pictures open; anything else is shown in its folder.
fn open_doc(f: &str, what: &str) -> Res<Value> {
    let c = st().core.papers().clients(); let mut p = c.path(f)?; if what == "email" { let s = if f.to_lowercase().ends_with(".pdf") { &f[..f.len() - 4] } else { f }; p = c.path(&format!("{s} email.html")).or_else(|_| c.path(&format!("{s} email.txt")))?; }
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default(); let ok = ["pdf", "png", "jpg", "jpeg", "webp", "gif", "txt", "md", "csv", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "htm", "html"].contains(&e.as_str()); desk::open(&if what == "folder" || !ok { json!({ "reveal": p }) } else { json!({ "file": p }) })?; Ok(json!({}))
}
fn phone_step() {
    let s = st(); let l = s.link.lock().unwrap().clone(); if l["tail"] == "missing" { return web("https://tailscale.com/download", ""); } let Some(p) = s.phone.get().filter(|_| l["tail"] == "ready") else { return look_phone(json!({})) };
    ui::send(&["phone"], "phone", &phone_info(json!({ "error": "Switching it on..." }))); let r = engine::phone::tail_on(p.port(), some(&l["taken"])); let k = text(&r, "link"); if !k.is_empty() { web(k, "login.tailscale.com"); look_phone(json!({ "error": "Allow it on the page that opened, then press again" })); } else { look_phone(r); }
}
fn amend(id: &str, t: &str) -> Value { let t = cut(t.trim(), WORDS); if t.is_empty() { return no("Say what to change"); } if st().core.demo() { return no("Leave the demo first"); } match st().core.amend(id, &t) { Ok(true) => json!({ "ok": true }), Ok(false) => no("It is being checked right now. Try again in a moment"), Err(e) => no(&cut(&e, 160)) } }
fn owned(l: Vec<Value>) -> Vec<Value> { let p = st().core.list(); l.into_iter().map(|mut c| { c["project"] = json!(owner(text(&c, "cwd"), &p)); c }).collect() }

fn page(w: &WebviewWindow, f: &str, a: &[Value], from: &str) -> Value {
    let s = st(); let c = &s.core; let v = |i: usize| a.get(i).cloned().unwrap_or(Value::Null); let x = |i: usize| a.get(i).and_then(|v| v.as_str()).unwrap_or(""); let demo = c.demo(); let main = from == "window"; let board = main || from == "wall";
    // Your chats, meetings and files are for the one window itself, not for a widget in it.
    if ["meetings", "meeting", "oldChats", "oldChat", "oldNotes", "oldNote", "talk", "talkPicture", "talkChange", "talkTip", "talkCommands", "talkFiles", "talkFile", "talkOpen", "carry", "carryStop", "bringChats", "unfinished", "bring", "newProject", "addProject", "addFile", "pickFiles", "dictate", "openWeb", "askBack", "drafts", "team", "login", "readAgain", "channelDo", "projectDo", "content", "contentDo", "contentResults", "grow", "growDo", "repeats", "repeatDo"].contains(&f) { if !main { return if f == "meetings" { json!({ "list": [] }) } else { no("Not here") }; } if demo && f != "openWeb" { return match f { "meetings" => json!({ "list": [], "error": "Leave the demo to see your meetings" }), "meeting" => Value::Null, _ => no("Leave the demo first") }; } }
    match f {
        "get" => ui::with_pipe(c.state()), "me" => ui::mine(), "usage" => s.index.lock().unwrap().clone().unwrap_or(Value::Null), "answer" => c.answer(x(0), x(1), x(2), x(3)), "reason" => c.reason(x(0), x(1)), "demo" => { set_demo(some(&v(0))); Value::Null }
        "openFolder" => { if let Err(e) = folder(&c.root()) { ui::sorry(&e); } Value::Null } "height" => { let (n, h) = (from.to_string(), v(0).as_f64().unwrap_or(0.0)); ui::on(move || ui::height(&n, h)); Value::Null }
        "ask" => ask_now(x(0), false, x(2), own_files(&v(2), &v(3)), None).into(),
        "askNow" => c.channels().main().ask.view(), "askStop" => { stop_ask(&v(0)); Value::Null } "askClear" => { clear_ask(&v(0)); Value::Null } "askBack" => json!(chat(&v(0)).is_some_and(|c| c.ask.back())) , "dropWaiting" => { if let Some(c) = chat(&v(0)) { c.ask.drop(v(1).as_u64().unwrap_or(u64::MAX) as usize, x(2)); } Value::Null }
        "channels" => json!({ "list": ui::channel_view(), "open": s.ui.lock().unwrap().chan }), "newChannel" => match c.channels().make(x(0)) { Ok(c) => json!({ "ok": true, "id": c.id }), Err(e) => no(&e) }, "seenChannel" => { c.channels().seen(x(0)); Value::Null } "openChannel" => { let id = x(0).to_string(); ui::on(move || ui::open_channel(&id)); Value::Null }
        "said" => said(x(0), v(1).as_u64().unwrap_or(60)),
        // What you were writing, on every page, so closing Tokening doesn't lose it.
        "drafts" => { let f = s.data.join("drafts.json"); if v(0).is_object() { if let Err(e) = write_json(&f, &v(0)) { eprintln!("drafts: {e}"); } Value::Null } else { engine::store::load(&f).unwrap_or_else(|| json!({})) } }
        "team" => yes(s.team.act(&v(0))),
        "addFile" => yes((|| { let big = || "That file is over 50 MB".to_string(); if let Some(b) = a.get(2).and_then(|b| b.as_str()) { let b = B64.decode(b).map_err(es)?; if b.len() as u64 > BIG { return Err(big()); } add_file(&v(0), x(1), |f| fs::write(f, b).map_err(es)) } else { let p = Path::new(x(1)); let m = fs::metadata(p).map_err(es)?; if !m.is_file() { return Err("Drop a file, not a folder".into()); } if m.len() > BIG { return Err(big()); } add_file(&v(0), &base(x(1)), |f| fs::copy(p, f).map(|_| ()).map_err(es)) } })()),
        "pickFiles" => json!({ "ok": true, "list": pick(true, false) }), "dictate" => if !desk::has_wispr() { no(if cfg!(target_os = "macos") { "Install Wispr Flow for this, or press the dictation key on your keyboard" } else { "Install Wispr Flow for this, or press Windows and H" }) } else { yes(desk::open(&json!({ "link": if some(&v(0)) { "wispr-flow://start-hands-free" } else { "wispr-flow://stop-hands-free" } })).map(|_| json!({}))) },
        "openWeb" => { web(x(0), ""); Value::Null } "openLink" => { web(x(0), "github.com"); Value::Null } "openDocs" => { open_docs(x(0)); Value::Null } "openClient" => { match c.flow().place(&json!({ "client": x(0), "project": x(1) })) { Ok(d) => { let _ = folder(&d); } Err(e) => eprintln!("client: {e}") } Value::Null }
        "call" => { call(); Value::Null } "media" => { media(x(0)); Value::Null } "task" => c.task(x(0), x(1), x(2)), "stopTask" => c.stop_task(x(0)), "carryOn" => c.carry_on(x(0)), "reopen" => c.reopen(x(0)), "amend" => amend(x(0), x(1)), "ready" => c.ready(x(0)), "undo" => c.undo(x(0)), "forget" => c.forget(x(0)), "lessons" => engine::better::lessons(c, x(0)), "readAgain" => yes(c.meetings().again(x(0)).map(|_| json!({}))),
        "channelDo" => yes(match x(0) { "rename" => c.channels().rename(x(1), x(2)), "remove" => c.channels().remove(x(1)), _ => Err("Not here".into()) }.map(|_| json!({}))),
        "grow" => c.grow_view(x(0), true), "repeats" => c.repeat_view(x(0), true), "repeatDo" => c.repeat_do(&v(0), true), "growDo" => c.grow_do(&v(0), true), "content" => c.content_view(true), "contentDo" => c.content_do(&v(0), true), "contentResults" => c.content_results(&v(0)), "contentPicture" => post_picture(x(0), v(1).as_u64().unwrap_or(0), false),
        "projectDo" => match x(0) { "rename" => c.rename_project(x(1), x(2)), "remove" => c.remove_project(x(1)), "move" => match pick(false, false).first() { Some(d) => c.move_project(x(1), &d.to_string_lossy()), None => no("Nothing picked") }, _ => no("Not here") },
        "login" => yes(match x(0) { "start" => s.login.start(), "stop" => { s.login.stop(); Ok(()) } "out" => s.login.out(), "page" => { let l = s.login.link(); if l.is_empty() { Err("The page isn’t ready yet. Try again in a moment".into()) } else { web(&l, ""); Ok(()) } } _ => { s.login.look(); Ok(()) } }.map(|_| json!({}))),
        "oldChats" => json!({ "ok": true, "busy": s.history.busy(), "list": owned(s.history.list(x(0))) }), "oldChat" => { let r = s.history.chat(x(0)); if r.is_null() { r } else { yes(owned(vec![r]).pop().ok_or_else(String::new)) } } "oldNotes" => json!({ "ok": true, "list": owned(s.history.notes()) }), "oldNote" => s.history.note(x(0)), "talk" => yes(c.talk(x(0))), "talkFiles" => yes(engine::talk::files(x(0), x(1), x(2))), "talkFile" => yes(engine::talk::file(x(0), x(1))), "talkTip" => match c.channels().turns(x(0)).map_or_else(|| c.talk(x(0)), Ok) { Ok(t) => json!({ "ok": true, "tip": engine::smart::tip(x(0), &t) }), Err(e) => no(&e) }, "talkCommands" => match engine::smart::commands(x(0)) { Ok(l) => json!({ "ok": true, "list": l }), Err(e) => no(&e) }, "talkOpen" => match engine::talk::place(x(0), "").and_then(|(p, _)| folder(&p)) { Ok(()) => json!({ "ok": true }), Err(e) => no(&e) }, "talkChange" => json!(engine::talk::change(x(0), x(1), v(2).as_array().map_or(&[], |l| l))), "carry" => yes(c.carry(x(0), x(1))), "carryStop" => { engine::carry::stop(x(0)); Value::Null } "talkPicture" => json!(engine::talk::picture(x(0), &v(1), v(2).as_u64().unwrap_or(0) as usize)),
        "bringChats" => { let l = pick(true, true); if l.is_empty() { no("Nothing picked") } else { yes(s.history.bring(&l)) } } "unfinished" => c.unfinished(x(0)), "bring" => c.bring(x(0), x(1), &cut(x(2), 2000)), "newProject" => c.create(x(0), ""), "addProject" => match pick(false, false).first() { None => no("Nothing picked"), Some(d) => match engine::projects::add(&s.real, &d.to_string_lossy()) { Err(e) => no(&e), Ok(()) => { c.look(); json!({ "ok": true, "name": engine::projects::name_of(&s.real, &d.to_string_lossy()) }) } } },
        "picture" => json!(picture(x(0))), "openPaper" => { let r = if x(1) == "email" { c.papers().page(x(0)) } else { c.papers().pdf(x(0)) }; if let Err(e) = r.and_then(|p| desk::open(&json!({ "file": p }))) { eprintln!("paper: {e}"); } Value::Null }
        "closeMe" => { let n = from.to_string(); ui::on(move || ui::close_card(&n)); Value::Null } "openYes" => { ui::on(|| ui::show_card("yes")); Value::Null } "openWall" => { ui::on(ui::open_wall); Value::Null } "openProject" => { if s.index.lock().unwrap().as_ref().is_some_and(|i| i["projects"].as_array().into_iter().flatten().any(|p| p["path"] == x(0))) && is_dir(x(0)) { let _ = desk::open(&json!({ "folder": x(0) })); } Value::Null }
        "phone" => phone_info(json!({})), "phoneStep" => { phone_step(); Value::Null } "removeDevice" => { if let Some(p) = s.phone.get() { p.remove(x(0)); look_phone(json!({})); } Value::Null }
        "wall" => if board { todo::act(c, &if v(0).is_object() { v(0) } else { json!({}) }) } else { no("Not here") }, "openDoc" => if board && !demo { yes(open_doc(x(0), x(1))) } else { no("Not here") },
        "docs" => { if !board { return json!({ "list": [] }); } if demo { return json!({ "list": [], "error": "Leave the demo to see your documents" }); } match c.papers().clients().files() { Ok(l) => json!({ "list": l, "drafts": c.papers().waiting().iter().map(|p| { let w = &p["where"]; let or = |a: &str, b: &str| if a.is_empty() { b.to_string() } else { a.to_string() }; json!({ "id": p["id"], "kind": p["kind"], "title": or(text(p, "name"), &or(text(p, "title"), text(p, "kind"))), "client": text(w, "client"), "project": text(w, "project"), "business": or(text(w, "business"), text(p, "from")), "date": text(p, "date") }) }).collect::<Vec<_>>() }), Err(e) => json!({ "list": [], "error": e }) } }
        "looks" | "pickLook" => { if f == "pickLook" { if from != "pick" && w.label() != "studio" { return Value::Null; } let (l, (t, r)) = (x(0).to_string(), mpsc::channel()); ui::on(move || { ui::set_look(&l); let _ = t.send(()); }); let _ = r.recv(); } looks() }
        "meetings" => c.meetings().shelf(x(0)), "meeting" => c.meetings().one(x(0)), "widgets" => ui::widgets(), "widget" => { let (n, up) = (x(0).to_string(), some(&v(1))); if n != "claude" { ui::on(move || if up { ui::show_card(&n) } else { ui::close_card(&n) }); } Value::Null } "openMenu" => { let l = w.label().to_string(); ui::on(move || ui::open_menu(&l)); Value::Null }
        // The window's own buttons and edges, which the page draws.
        "drag" => { let _ = w.start_dragging(); Value::Null } "small" => { let _ = w.minimize(); Value::Null } "full" => { let _ = if w.is_maximized().unwrap_or(false) { w.unmaximize() } else { w.maximize() }; Value::Null } "shut" => { let l = w.label().to_string(); ui::on(move || ui::closing(&l)); Value::Null } "isFull" => json!(w.is_maximized().unwrap_or(false)),
        #[cfg(debug_assertions)] "shown" => json!(w.is_visible().unwrap_or(false)),
        #[cfg(debug_assertions)] "press" => { let id = x(0).to_string(); ui::on(move || crate::menu::chosen(&id)); Value::Null } // only for the tests
        _ => Value::Null,
    }
}

/// Only files that were added to this chat go with a question.
fn own_files(to: &Value, l: &Value) -> Vec<String> { l.as_array().into_iter().flatten().filter_map(|f| f.as_str()).filter(|f| chat(to).is_some_and(|c| Path::new(f).parent() == Some(&c.ask.file("files")))).take(10).map(String::from).collect() }
fn said(id: &str, n: u64) -> Value { let Some(ch) = st().core.channels().get(id) else { return json!([]) }; let since = ch.ask.kept()["since"].as_f64(); json!(ch.ask.said(n.min(5000) as usize).iter().map(|m| { let mut o = json!({ "at": m["at"], "from": text(m, "from"), "q": text(m, "q"), "text": text(m, "text"), "old": since.is_some_and(|s| m["at"].as_f64().unwrap_or(0.0) <= s) }); for k in ["error", "more", "files", "talk", "did", "start"] { if let Some(y) = m.get(k) { o[k] = y.clone(); } } o }).collect::<Vec<_>>()) }

/// What a paired phone or tablet asks for.
fn looks() -> Value { json!({ "now": st().ui.lock().unwrap().look, "looks": ui::LOOKS.iter().map(|l| (l.0.to_string(), json!([l.1, l.2]))).collect::<serde_json::Map<_, _>>() }) }
pub fn phone(f: &str, a: &Value) -> Option<Value> {
    let c = &st().core; let t = |k: &str| text(a, k); Some(match f {
        "get" => c.state(), "usage" => st().index.lock().unwrap().clone().unwrap_or(json!({ "reading": true })), "me" => ui::mine(), "answer" => c.answer(t("id"), t("choice"), t("note"), t("seen")), "reason" => c.reason(t("id"), t("note")), "task" => c.task(t("project"), t("dir"), t("text")), "stop" => c.stop_task(t("id")), "carryon" => c.carry_on(t("id")), "reopen" => c.reopen(t("id")),
        "picture" => json!(picture(t("id"))), "media" => { media(t("c")); Value::Null } "asknow" => c.channels().main().ask.view(), "channels" => ui::channel_view(), "askstop" => { stop_ask(&a["to"]); Value::Null } "askclear" => { clear_ask(&a["to"]); Value::Null } "orca" | "orcareply" | "orcalater" => no("Not in this version"),
        "ask" => { let (q, files) = (t("q").trim(), own_files(&a["to"], &a["files"])); if q.is_empty() && files.is_empty() { return Some(no("I didn’t hear anything")); } if !t("to").is_empty() && c.channels().get(t("to")).is_none() { return Some(no("That channel is gone")); } let spoken = some(&a["spoken"]); let (d, r) = mpsc::channel(); ask_now(q, spoken, t("to"), files, spoken.then_some(d)); if !spoken { return Some(json!({ "ok": true })); } match r.recv() { Ok((t, e)) if e.is_empty() => json!({ "ok": true, "text": t }), Ok((_, e)) => no(&e), Err(_) => no("Stopped") } }
        "said" => said(t("id"), a["n"].as_u64().unwrap_or(60)), "seen" => { c.channels().seen(t("id")); Value::Null } "askback" => json!({ "ok": chat(&a["id"]).is_some_and(|c| c.ask.back()) }), "drop" => { if let Some(c) = chat(&a["id"]) { c.ask.drop(a["i"].as_u64().unwrap_or(u64::MAX) as usize, t("q")); } Value::Null }
        "newchannel" => match c.channels().make(t("name")) { Ok(c) => json!({ "ok": true, "id": c.id }), Err(e) => no(&e) }, "newproject" => c.create(t("name"), ""), "ready" => c.ready(t("name")), "undo" => c.undo(t("id")), "forget" => c.forget(t("id")), "lessons" => engine::better::lessons(c, t("id")), "amend" => amend(t("id"), t("text")),
        "grow" => c.grow_view(t("id"), false), "repeats" => c.repeat_view(t("id"), false), "repeatdo" => c.repeat_do(a, false), "growdo" => c.grow_do(a, false), "content" => c.content_view(false), "contentdo" => c.content_do(a, false), "contentresults" => c.content_results(a), "contentpicture" => post_picture(t("id"), a["n"].as_u64().unwrap_or(0), true),
        "looks" => looks(), "picklook" => { let (l, (d, r)) = (t("look").to_string(), mpsc::channel()); ui::on(move || { ui::set_look(&l); let _ = d.send(()); }); let _ = r.recv(); looks() }
        "addfile" => { if c.demo() { return Some(no("Leave the demo first")); } yes(B64.decode(t("data")).map_err(es).and_then(|b| add_file(&a["to"], t("name"), |f| fs::write(f, b).map_err(es)))) }
        _ => return None,
    })
}
