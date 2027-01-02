//! What Claude may do when you talk to it: start, change or stop a job, and open or close a widget.
//! There is no way to approve anything from here. That takes your press on the widget.
use crate::{board::{parsed, BUSY}, channels::{Channel, Channels, MAINID}, clients::{flat, list, yes}, core::Core, papers::word, projects::folders, store::text, sys::{base, millis}};
use chrono::{DateTime, Local};
use serde_json::{json, Value};

const WHAT: [(&str, &str); 9] = [("board", "wall"), ("pipeline", "pipe"), ("yes", "yes"), ("channels", "chan"), ("clients", "clients"), ("usage", "stats"), ("music", "music"), ("decisions", "notes"), ("phone", "phone")];
fn same(a: &str, b: &str) -> bool { a.trim().to_lowercase() == b.trim().to_lowercase() }
fn or(l: Vec<String>, none: &str) -> String { if l.is_empty() { none.into() } else { l.join("\n") } }
fn code(p: &Value) -> bool { let k = text(p, "kind"); k.is_empty() || k == "git" }

/// What Claude is told about right now, with every message. A channel hears about its own part only.
pub fn about(core: &Core, all: &Channels, ch: &Channel) -> String {
    let part = (ch.id != MAINID).then_some(ch); let l: Vec<Value> = core.list().into_iter().filter(|p| part.is_none_or(|c| all.owner(p).is_some_and(|o| o.id == c.id))).collect(); let ours: Vec<String> = l.iter().map(|p| text(p, "name").into()).collect(); let mine = |x: &Value| part.is_none() || ours.iter().any(|n| x["project"] == **n);
    let s = core.state(); let needs = |p: &Value| { let n: Vec<String> = list(p, "needs").iter().map(word).collect(); if n.is_empty() { "nothing".into() } else { n.join(", ") } }; let (papers, out) = (core.papers(), core.outbox()); let kinds = papers.kinds();
    let jobs: Vec<String> = list(&s, "tasks").iter().filter(|t| yes(&t["runner"]) && { let g = text(t, "stage"); BUSY.contains(&g) || g == "waiting" || parsed(text(t, "updated")).is_some_and(|u| (millis() as i64) - u < 43_200_000) }).take(10).filter(|t| mine(t)).map(|t| format!("{} | {} | {} | {} | {}", text(t, "id"), text(t, "project"), if t["stage"] == "waiting" { "finished, waiting for Approve on Your yes".into() } else { format!("{}, {}", text(t, "stage"), flat(text(t, "step"), 120)) }, flat(text(t, "ask"), 200), flat(text(t, "summary"), 300))).collect();
    let mut o = format!("Now: {}\n", Local::now().format("%A, %-d %B %Y, %H:%M")); if let Some(c) = part { o += &format!("Your folder: {}\n", c.ask.file("").to_string_lossy().trim_end_matches(['\\', '/'])); }
    o += &format!("Projects (name | folder):\n{}\n", or(l.iter().map(|x| format!("{} | {}{}", text(x, "name"), folders(x).first().map_or("", |f| f), if code(x) { "" } else { " | plain folder, agents can’t work here" })).collect(), "none yet, you can make one, or they can add a folder in the right-click menu"));
    let old = core.old(); if !old.is_empty() { o += &old; o.push('\n'); }
    o += &format!("Jobs (id | project | state | asked for | result):\n{}\nDocuments: {}\n", or(jobs, "none"), if kinds.is_empty() { "none, there is no documents folder".into() } else { kinds.join(", ") });
    o += &format!("Documents waiting on Your yes (id | what | still needs):\n{}\n", or(papers.waiting().iter().take(8).map(|p| format!("{} | {}: {} | {}", text(p, "id"), text(p, "kind"), flat(text(p, "name"), 90), needs(p))).collect(), "none"));
    let made: Vec<Value> = { let mut l: Vec<Value> = papers.all().into_iter().filter(|p| p["state"] == "ready").collect(); l.sort_by(|a, b| text(b, "updated").cmp(text(a, "updated"))); l }; o += &format!("Documents already approved, newest first (id | what). A change line works on these too, and asks for their yes again:\n{}\n", or(made.iter().take(8).map(|p| format!("{} | {}: {}", text(p, "id"), text(p, "kind"), flat(text(p, "name"), 90))).collect(), "none"));
    o += &format!("Invites and messages waiting on Your yes (id | what | still needs):\n{}\n", or(out.waiting().iter().take(8).map(|p| format!("{} | {} | {}", text(p, "id"), out.label(p), needs(p))).collect(), "none"));
    o += &format!("Clients (client | from | project | stage | next | open):\n{}\n", or(core.flow().lines(|x| part.is_none_or(|c| c.brands.iter().any(|b| x["business"] == **b) || ours.iter().any(|n| x["code"] == **n))), "none yet"));
    let people: Vec<String> = out.people().values().take(60).map(|p| format!("{} ({})", text(p, "name"), [("email", "email"), ("phone", "WhatsApp")].iter().filter(|(k, _)| yes(&p[*k])).map(|x| x.1).collect::<Vec<_>>().join(", "))).collect(); o += &format!("People: {}\n", if people.is_empty() { "none saved yet".into() } else { people.join(", ") });
    o += &format!("Project health, from the Caretaker (project | state | when | note):\n{}\n", or(core.keepers().notes().iter().filter(|h| mine(h)).take(12).map(|h| format!("{} | {} | {} | {}", text(h, "project"), text(h, "health"), DateTime::from_timestamp_millis(h["at"].as_f64().unwrap_or(0.0) as i64).unwrap_or_default().with_timezone(&Local).format("%d/%m/%Y"), flat(text(h, "note"), 200))).collect(), "nothing checked yet"));
    let taught: Vec<Value> = crate::learn::all(core.real()).into_iter().rev().filter(|x| mine(x)).take(12).collect(); if !taught.is_empty() && !core.demo() { o += &format!("What earlier jobs taught, agents get this with new jobs (id | project | lesson):\n{}\n", taught.iter().map(|x| format!("{} | {} | {}: {}", text(x, "id"), text(x, "project"), text(x, "when"), text(x, "lesson"))).collect::<Vec<_>>().join("\n")); }
    o += &format!("Ideas waiting on Your yes:\n{}\n", or(list(&s, "approvals").iter().filter(|a| yes(&a["idea"]) && mine(a)).map(|a| format!("{}: {}", text(a, "project"), text(a, "title"))).collect(), "none"));
    let cals: Vec<String> = out.calendars().into_iter().map(|c| c.0).collect(); o += &format!("Calendars: {}\nOther agents waiting for the person:\nnone\n", if cals.is_empty() { "none connected, an invite opens in their own calendar app".into() } else { cals.join(", ") });
    o += &format!("Other busy agents:\n{}\n", or(list(&s, "chats").iter().filter(|c| c["state"] == "working" && mine(c)).map(|c| format!("{}: {}: {}", text(c, "project"), text(c, "title"), flat(text(c, "step"), 100))).collect(), "none"));
    o += &core.grow().told(part.map(|c| &c.id[..])); o += &core.repeat().told(part.map(|c| &c.id[..])); o += &core.content().told(); let open = core.hooks().widgets(); o + &format!("Open widgets: {}", if open.is_empty() { "none".into() } else { open.join(", ") })
}
fn projects(core: &Core, name: &str) -> Vec<Value> { let l = core.list(); let n: Vec<Value> = l.iter().filter(|p| same(text(p, "name"), name)).cloned().collect(); if !n.is_empty() { return n; } l.into_iter().filter(|p| folders(p).first().is_some_and(|f| same(&base(f), name) || same(f, name))).collect() }
/// Does one thing. Gives back "" when it worked, or a sentence that says why not.
pub fn act(core: &Core, o: &Value, said: &str, all: &Channels, ch: &Channel) -> String { go(core, o, said, all, ch).err().map(|e| flat(&e, 160)).unwrap_or_default() }
fn go(core: &Core, o: &Value, said: &str, all: &Channels, ch: &Channel) -> Result<(), String> {
    let t = |k: &str| if yes(&o[k]) { word(&o[k]) } else { String::new() }; let no = |s: String| if s.is_empty() { Ok(()) } else { Err(s) }; let words = t("text").trim().to_string(); let dot = |r: Value| if r["ok"] == json!(true) { Ok(()) } else { Err(format!("{}.", text(&r, "error"))) }; let nameless = |n: String, or: &str| if n.is_empty() { or.to_string() } else { n };
    let what = text(o, "do"); match what {
        "tell" => if ch.id != MAINID { Err("Only the main Claude can pass things on.".into()) } else { no(all.tell(&t("channel"), &t("text"))) },
        "project" => dot(core.create(&t("name"), t("in").trim())),
        "channel" => all.make(&t("name")).map(|_| ()),
        "paper" => { if t("about").trim().is_empty() { return Err("Say what it is about.".into()); } core.papers().create(json!({ "kind": t("kind"), "about": format!("{}{}", t("about"), if said.is_empty() { String::new() } else { format!("\n\nIn their own words: {said}") }), "brand": if ch.brands.len() == 1 { &ch.brands[0][..] } else { "" } })).map(|_| ()) }
        "folder" => core.hooks().open(&json!({ "folder": core.flow().place(o)? })),
        "accepted" | "declined" | "unaccept" | "again" | "paid" | "finished" | "client" => { if flat(&t("client"), 80).is_empty() { return Err("Say which client.".into()); } let f = core.flow(); no(match what { "accepted" => f.accepted(o)?, "paid" => f.paid(o, said)?, "finished" => f.finished(o)?, "declined" => f.declined(o)?, "unaccept" => f.unaccept(o)?, "again" => f.again(o)?, _ => f.about(o, said)? }) }
        "check" | "improve" => { let mut n = String::new(); if what == "check" && yes(&o["project"]) { let f = projects(core, &t("project")); if f.len() != 1 { return Err(if f.is_empty() { format!("I couldn’t find a project called {}.", flat(&t("project"), 60)) } else { format!("There is more than one {}.", text(&f[0], "name")) }); } n = text(&f[0], "name").into(); } core.keepers().run(if what == "check" { "caretaker" } else { "improver" }, &n) }
        "invite" | "message" => core.outbox().create(what, o, said, "", "").map(|_| ()),
        // A channel does this for itself only. What isn't said stays as it is.
        "grow" => {
            let n = t("channel"); let to = if n.trim().is_empty() { if ch.id != MAINID { ch.id.clone() } else { return Err("Say which channel.".into()); } } else { all.find(&n).map(|c| c.id.clone()).ok_or_else(|| format!("I couldn’t find a channel called {}.", flat(&n, 60)))? }; if ch.id != MAINID && to != ch.id { return Err("A channel can only do that for itself.".into()); }
            let mut w = json!({ "channel": to }); if let Some(b) = o["on"].as_bool() { w["on"] = json!(b); } for k in ["project", "site", "rivals", "start"] { if yes(&o[k]) { w[k] = o[k].clone(); } } if o["now"] == json!(true) { w["now"] = json!(true); } if w.as_object().is_some_and(|w| w.len() < 2) { return Err("Say what to do with it: on, off or look now.".into()); } core.grow().act(&w, true).map_err(|e| format!("{}.", e.trim_end_matches('.')))
        }
        // Made in the channel you are in. Everything can do it for any project. Nothing from a meeting, a message or a web page gets here.
        "repeat" => {
            let id = t("id"); let new = ["project", "task", "every", "at", "ends"].iter().any(|k| yes(&o[*k])); let what = if o["remove"] == json!(true) { "remove" } else if o["now"] == json!(true) { "now" } else if id.is_empty() { "make" } else if o["on"] == json!(false) { "off" } else if new || o["on"] != json!(true) { "change" } else { "on" };
            let mut w = json!({ "channel": ch.id, "do": what }); for (k, n) in [("id", "id"), ("project", "project"), ("task", "text"), ("every", "every"), ("at", "at"), ("ends", "end")] { if yes(&o[k]) { w[n] = o[k].clone(); } }
            if id.is_empty() && what != "make" { return Err("Say which repeating job.".into()); } if what == "make" && w["project"].is_null() { return Err("Say which project.".into()); } if core.demo() { return Err("Leave the demo first.".into()); } core.repeat().act(&w, true).map_err(|e| format!("{}.", e.trim_end_matches('.')))
        }
        "research" => core.content().look_up(), "post" => core.content().write(&if said.is_empty() || flat(said, 4000) == flat(&t("about"), 4000) { t("about") } else { format!("{}\n\nIn their own words: {said}", t("about")) }, &t("account"), &t("lang"), &t("kind")),
        "lead" => core.content().lead(&json!({ "name": o["name"], "from": t("from"), "about": t("about"), "stage": t("stage"), "note": t("note") })),
        "change" if t("job").starts_with("content-") => { if words.is_empty() { return Err("Say what to change.".into()); } if core.amend(&t("job"), &words)? { Ok(()) } else { Err("That post isn’t waiting any more.".into()) } }
        "change" if t("job").starts_with("out-") || t("job").starts_with("paper-") => { if words.is_empty() { return Err("Say what to change.".into()); } let out = t("job").starts_with("out-"); if core.amend(&t("job"), &if out && !said.is_empty() { format!("{said} ({words})") } else { words })? { Ok(()) } else { Err(if out { "That isn’t waiting any more." } else { "That document isn’t waiting any more." }.into()) } }
        "work" => { let f = projects(core, &t("project")); let Some(p) = f.first() else { return Err(format!("I couldn’t find a project called {}.", nameless(flat(&t("project"), 60), "that"))) }; if f.len() > 1 { return Err(format!("There is more than one {}. Say the folder name.", text(p, "name"))); } if !code(p) { return Err(format!("{} is a plain folder without git, so agents can’t work on it yet.", text(p, "name"))); } dot(core.task_as(text(p, "id"), "", &t("task"), o["twice"] == json!(true))) }
        "unlearn" => dot(core.forget(t("lesson").trim())),
        "change" | "stop" => {
            let s = core.state(); let Some(j) = list(&s, "tasks").iter().find(|x| yes(&x["runner"]) && x["id"] == o["job"]) else { return Err("I couldn’t find that job.".into()) }; let stage = text(j, "stage");
            if what == "stop" { return if BUSY.contains(&stage) { if core.stop_task(text(j, "id"))["ok"] == json!(true) { Ok(()) } else { Err("I couldn’t stop it.".into()) } } else if stage == "waiting" { Err("It’s already built. Press No on Your yes to drop it.".into()) } else { Err("It’s already over.".into()) }; }
            if words.is_empty() { return Err("Say what to change.".into()); } if ["done", "stopped"].contains(&stage) { return Err("That job is over. Ask for it as new work.".into()); } if core.amend(text(j, "id"), &words)? { Ok(()) } else { Err("It’s not at a point where it can take changes. Say it again in a moment.".into()) }
        }
        "show" | "close" => { let w = WHAT.iter().find(|w| o["what"] == w.0).map(|w| w.1); if what == "close" && o["what"] == "all" { core.hooks().close("all"); return Ok(()); } let Some(w) = w else { return Err("I don’t have that widget.".into()) }; if what == "show" { core.hooks().show(w); } else { core.hooks().close(w); } Ok(()) }
        _ => Err("I can’t do that from here.".into()),
    }
}
