//! Everything behind the cards, with no window attached: used by the window and by your phone.
use crate::{acts, carry, agents::{self, Run}, board::BUSY, channels::{self, Channels}, clients::{list, yes}, content::{self, Content}, flow::{self, Flow}, grow::{self, Grow}, keepers::{self, Keepers}, meetings::{self, Meetings, Wispr}, online::Github, outbox::{self, Outbox}, papers::{Hands, Papers}, projects as P, repeat::{self, Repeat}, runner::Runner, settings, store::{self, text}, sys::{base, cut, es, is_dir, millis, Res}, talk, todo, whatsapp::{store_file, WhatsApp}};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicI64, Ordering::SeqCst}, Arc, Condvar, Mutex, OnceLock, Weak}, thread, time::{Duration, Instant}};

/// What only a window can do. Without one, nothing opens and nobody is told.
pub trait Hooks: Send + Sync {
    /// "data", "chat": something changed. Called on a thread of its own, so it may take its time.
    fn event(&self, _name: &str, _v: &Value) {}
    fn show(&self, _widget: &str) {}
    fn close(&self, _widget: &str) {}
    /// The names of the widgets that are open.
    fn widgets(&self) -> Vec<String> { vec![] }
    /// {link}, {file}, {folder}, or {reveal}: a file in its folder.
    fn open(&self, _what: &Value) -> Res<()> { Err("There is no window to open that in".into()) }
    /// Pictures of a page, saved in that folder, and what was measured on it.
    fn view(&self, address: &str, dir: &Path) -> Res<Value> { crate::view::view(address, dir) }
    /// Is a call going on?
    fn calling(&self) -> bool { false }
}
#[derive(Default)]
struct Rung { data: bool, chat: bool }
pub struct In {
    real: PathBuf, hooks: Arc<dyn Hooks>, demo: Mutex<Option<PathBuf>>, list: Mutex<Vec<Value>>, infos: Mutex<HashMap<String, Value>>, seen: Mutex<P::Seen>, since: Arc<AtomicI64>, closing: AtomicBool, looking: AtomicBool, bell: Mutex<Rung>, rings: Condvar,
    runner: Runner, papers: Papers, outbox: Outbox, flow: Flow, meetings: Meetings, keepers: Keepers, grow: Grow, repeat: Repeat, content: Content, channels: OnceLock<Channels>, pub old: OnceLock<Box<dyn Fn() -> String + Send + Sync>>,
}
#[derive(Clone)]
pub struct Core(pub Arc<In>);
type Back = Weak<In>;
fn has_git(d: &str) -> bool { P::has_first(d) }
fn answer(r: Res<Value>) -> Value { match r { Ok(mut v) => { v["ok"] = json!(true); v } Err(e) => json!({ "ok": false, "error": cut(&e, 200) }) } }

impl Core {
    /// app: Tokening's own code, for the Improver. log: its error file.
    pub fn new(root: &Path, hooks: Arc<dyn Hooks>, app: &Path, log: &Path) -> Self {
        let since = Arc::new(AtomicI64::new(0));
        let core = Core(Arc::new_cyclic(|w: &Back| {
            fn ring(w: &Back) -> impl Fn() + Send + Sync + 'static { let w = w.clone(); move || if let Some(c) = w.upgrade() { Core(c).push(); } } fn projects(w: &Back) -> Box<dyn Fn() -> Vec<Value> + Send + Sync> { let w = w.clone(); Box::new(move || w.upgrade().map(|c| Core(c).list()).unwrap_or_default()) }
            let real = root.to_path_buf(); let runner = Runner::new(root, Box::new(Github), Duration::from_secs(15), ring(w)); let papers = Papers::new(root, Hands::real(root), ring(w)); let begin = |r: &Runner| { let r = r.clone(); move |o: &Value| r.create(text(o, "project"), text(o, "folder"), text(o, "text"), o["from"].clone(), "").map(|_| ()) };
            { let h = hooks.clone(); let _ = papers.0.opened.set(Box::new(move |file, link| if let Err(e) = h.open(&if link.starts_with("https://mail.google.com/") { json!({ "link": link }) } else { json!({ "reveal": file }) }) { eprintln!("paper: {e}"); })); }
            let (h, r) = (hooks.clone(), real.clone()); let outbox = Outbox::new(root, outbox::Around { think: Box::new(move |p| { let job = Default::default(); let mut o = Run::new(&r, &job, p); o.allow = vec![]; o.turns = 3; agents::think(&r, o, &mut |_| {}).map(|a| a.text) }), open: Box::new(move |v| h.open(v)), send: outbox::calendar(root), changed: Box::new(ring(w)) });
            let (r, t) = (real.clone(), runner.clone()); let flow = Flow::new(root, papers.clone(), flow::Around { tasks: Box::new(move || t.ids().iter().filter_map(|n| t.read(n).ok()).collect()), ask: { let bell = ring(w); Box::new(move |a| { if let Err(e) = meetings::ask(&r, a) { eprintln!("ask: {e}"); } bell(); }) }, codes: projects(w), changed: Box::new(ring(w)), now: Box::new(|| millis() as i64) });
            { let f = flow.clone(); let _ = papers.0.ready.set(Box::new(move |p, d| f.ready(p, d))); let f = flow.clone(); let _ = papers.0.dropped.set(Box::new(move |p, _| f.dropped(p))); let f = flow.clone(); let _ = runner.0.over.set(Box::new(move |_| f.safely())); }
            let (r, s) = (real.clone(), since.clone()); let whatsapp = WhatsApp::new(root, store_file(), millis() as i64, move || if s.load(SeqCst) == 0 { vec![] } else { settings::read(&r).get("whatsapp").and_then(|l| l.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() });
            let (r, p1, p2, o) = (real.clone(), papers.clone(), papers.clone(), outbox.clone()); let meetings = Meetings::new(root, Wispr::default(), Some(whatsapp), meetings::Around {
                think: Box::new(move |d, p| { let job = Default::default(); let mut o = Run::new(d, &job, p); o.allow = vec![]; o.turns = 3; agents::think(&r, o, &mut |_| {}).map(|a| a.text) }), list: projects(w), start: Box::new(begin(&runner)),
                minutes: Box::new(move |m| { if p1.kinds().iter().any(|k| k == "minutes") { let k: String = text(m, "id").chars().filter(|c| c.is_ascii_alphanumeric()).collect(); p1.create(json!({ "kind": "minutes", "about": m["text"], "title": m["title"], "meeting": m["title"], "at": m["at"], "exact": m["exact"], "key": k[k.len().saturating_sub(24)..].to_lowercase() }))?; } Ok(()) }),
                invite: Box::new(move |v, m, key| o.create("invite", v, text(m, "text"), text(m, "title"), key).map(|_| ())), offer: Box::new(move |v, m, key| { if p2.kinds().iter().any(|k| k == "proposal") { p2.create(json!({ "kind": "proposal", "key": format!("offer{key}"), "title": v["client"], "about": format!("Write a proposal for {}: {}\n\nIt comes from this meeting:\n{}", text(v, "client"), text(v, "what"), text(m, "text")) }))?; } Ok(()) }),
                add: Box::new(|| "No projects yet. Right-click and choose Add a project folder".into()), changed: Box::new(ring(w)),
            });
            let (r, h, back, own) = (real.clone(), hooks.clone(), w.clone(), w.clone()); let keepers = Keepers::new(root, keepers::Around { think: Box::new(move |job, d, p| agents::think(&r, Run::new(d, job, p), &mut |_| {}).map(|a| a.text)), list: Box::new(move || own.upgrade().map(|c| { let c = Core(c); let l = c.0.grow.cares(); c.list().into_iter().map(|mut p| { if l.iter().any(|i| i == text(&p, "id")) { p["grown"] = json!(true); } p }).collect() }).unwrap_or_default()), start: Box::new(begin(&runner)), view: Box::new(move |u, d| h.view(u, d)), busy: Box::new(move || back.upgrade().is_some_and(|c| Core(c).busy())), changed: Box::new(ring(w)), log: log.into(), app: app.into() });
            let (b1, b2) = (w.clone(), w.clone()); let content = Content::new(root, content::Around::real(root, move || { let c = b1.upgrade().map(Core).ok_or("Tokening is closing")?; if c.channels().get("content").is_some() { Ok(()) } else { c.channels().make("Content").and_then(|x| if x.id == "content" { Ok(()) } else { Err("The channel Content couldn’t be made".into()) }) } }, move || b2.upgrade().is_some_and(|c| Core(c).busy()), ring(w)));
            // Keep it growing is for your own channels: Everything has no project of its own, and Content finds its topics itself.
            let (r1, r2, r3) = (real.clone(), real.clone(), real.clone()); let (g1, g2, g3, g4) = (w.clone(), w.clone(), w.clone(), w.clone()); let (t1, t2) = (runner.clone(), runner.clone()); let grow = Grow::new(root, grow::Around {
                think: Box::new(move |job, d, p| { if agents::chosen(&r1).id == "own" { return Err("This needs Claude Code or Codex. Choose one in My setup".into()); } agents::think(&r1, Run::new(d, job, p), &mut |_| {}).map(|a| a.text) }), search: Box::new(move |job, d, p| content::search(&r2, job, d, p)), web: Box::new(move || agents::chosen(&r3).id == "claude"),
                chans: Box::new(move || g1.upgrade().map(|c| Core(c).channels().parts().iter().filter(|c| c.id != "content").map(|c| (c.id.clone(), c.name.clone())).collect()).unwrap_or_default()), list: projects(w), owner: Box::new(move |p| g2.upgrade().and_then(|c| Core(c).channels().owner(p).map(|c| c.id.clone()))),
                names: Box::new(move || g3.upgrade().map(|c| { let c = Core(c); c.outbox().people().values().chain(&c.papers().clients().all().unwrap_or_default()).chain(&c.papers().clients().brands()).flat_map(|x| [text(x, "name").to_string(), text(x, "legal").to_string()]).collect() }).unwrap_or_default()),
                start: Box::new(move |o| t1.create(text(o, "project"), text(o, "folder"), text(o, "text"), o["from"].clone(), "").map(|t| text(&t, "id").to_string())), jobs: Box::new(move || t2.ids().iter().filter_map(|n| t2.read(n).ok()).collect()), busy: Box::new(move || g4.upgrade().is_some_and(|c| Core(c).busy())), changed: Box::new(ring(w)),
            });
            let (g1, g2, t1, t2) = (w.clone(), w.clone(), runner.clone(), runner.clone()); let repeat = Repeat::new(root, repeat::Around { list: projects(w), chans: Box::new(move || g1.upgrade().map(|c| Core(c).channels().parts().iter().filter(|c| c.id != "content").map(|c| c.id.clone()).collect()).unwrap_or_default()), owner: Box::new(move |p| g2.upgrade().and_then(|c| Core(c).channels().owner(p).map(|c| c.id.clone()))), start: Box::new(move |o| t1.create(text(o, "project"), text(o, "folder"), text(o, "text"), o["from"].clone(), "").map(|t| text(&t, "id").to_string())), jobs: Box::new(move || t2.ids().iter().filter_map(|n| t2.read(n).ok()).collect()), changed: Box::new(ring(w)) });
            In { real, hooks: hooks.clone(), demo: Default::default(), list: Default::default(), infos: Default::default(), seen: Default::default(), since: since.clone(), closing: AtomicBool::new(false), looking: AtomicBool::new(false), bell: Default::default(), rings: Condvar::new(), runner, papers, outbox, flow, meetings, keepers, grow, repeat, content, channels: OnceLock::new(), old: OnceLock::new() }
        }));
        let (w1, w2, w3, r) = (Arc::downgrade(&core.0), Arc::downgrade(&core.0), Arc::downgrade(&core.0), root.to_path_buf()); let _ = core.0.channels.set(Channels::new(root, channels::Around { think: Arc::new(move |o, saw| agents::think(&r, o, saw)), about: Box::new(move |all, ch| w1.upgrade().map(|c| acts::about(&Core(c), all, ch)).unwrap_or_default()), act: Box::new(move |o, said, all, ch| w2.upgrade().map(|c| acts::act(&Core(c), o, said, all, ch)).unwrap_or_default()), changed: Box::new(move || if let Some(c) = w3.upgrade() { Core(c).ring(|r| r.chat = true); }), news: Box::new(|_, _| {}) })); core
    }
    pub fn hooks(&self) -> &dyn Hooks { &*self.0.hooks }
    pub fn runner(&self) -> &Runner { &self.0.runner }
    pub fn papers(&self) -> &Papers { &self.0.papers }
    pub fn outbox(&self) -> &Outbox { &self.0.outbox }
    pub fn flow(&self) -> &Flow { &self.0.flow }
    pub fn meetings(&self) -> &Meetings { &self.0.meetings }
    pub fn keepers(&self) -> &Keepers { &self.0.keepers }
    pub fn content(&self) -> &Content { &self.0.content }
    pub fn grow(&self) -> &Grow { &self.0.grow }
    pub fn repeat(&self) -> &Repeat { &self.0.repeat }
    pub fn channels(&self) -> &Channels { self.0.channels.get().expect("the channels are made with the core") }
    /// Where the old chats are, for Claude.
    pub fn old(&self) -> String { self.0.old.get().map(|f| f()).unwrap_or_default() }
    pub fn real(&self) -> &Path { &self.0.real }
    pub fn demo(&self) -> bool { self.0.demo.lock().unwrap().is_some() }
    pub fn root(&self) -> PathBuf { self.0.demo.lock().unwrap().clone().unwrap_or_else(|| self.0.real.clone()) }
    pub fn set_demo(&self, dir: Option<PathBuf>) { *self.0.demo.lock().unwrap() = dir; self.push(); }
    pub fn list(&self) -> Vec<Value> { self.0.list.lock().unwrap().clone() }
    /// Tokening itself is at work, so the helper agents wait. Other Claude chats on this computer don't count, or they would hardly ever run.
    pub(crate) fn busy(&self) -> bool { let s = self.state(); self.channels().busy() || self.hooks().calling() || list(&s, "tasks").iter().any(|t| yes(&t["runner"]) && BUSY.contains(&text(t, "stage"))) || !list(&s, "hearing").is_empty() }

    /// Takes up where it was, and then keeps looking by itself. The helpers and the meetings start only when they are switched on.
    pub fn start(&self) -> Res<()> {
        store::ensure(&self.0.real).map_err(es)?; self.0.runner.recover(); self.0.runner.next(); self.reload(); self.0.papers.recover(); self.0.outbox.recover(); self.0.content.recover(); self.0.flow.start();
        self.every(45_000, true, |c| { c.look(); c.channels().look(); }); self.every(4000, false, |c| if let Some(w) = &c.0.meetings.0.whatsapp { w.look(false) }); self.every(20_000, false, |c| c.0.meetings.look()); self.every(60_000, false, |c| if !c.demo() { c.0.keepers.look(millis() as i64); }); self.every(60_000, false, |c| if !c.demo() { c.0.grow.look(millis() as i64); }); self.every(30_000, false, |c| if !c.demo() { c.0.repeat.look(millis() as i64); }); self.every(60_000, false, |c| if !c.demo() { c.0.content.look(millis() as i64); }); self.every(180_000, true, |c| c.0.runner.already()); self.every(30_000, false, |c| c.0.runner.rise()); self.every(60_000, false, |c| if !c.demo() { c.0.runner.learn(); crate::better::look(&c, millis() as i64); });
        let w = Arc::downgrade(&self.0); thread::spawn(move || { let mut last = String::new(); while let Some(i) = w.upgrade() { let c = Core(i); if c.0.closing.load(SeqCst) { return; } let r = { let g = c.0.bell.lock().unwrap(); let mut g = if g.data || g.chat { g } else { c.0.rings.wait_timeout(g, Duration::from_millis(1500)).unwrap().0 }; std::mem::take(&mut *g) }; if c.0.closing.load(SeqCst) { return; }
            if r.chat { c.hooks().event("chat", &Value::Null); } if r.data || !r.chat { let mut s = c.state(); let at = s["at"].take(); let k = s.to_string(); if k != last { last = k; s["at"] = at; c.hooks().event("data", &s); } } } }); Ok(())
    }
    /// A small job again and again, until the app closes.
    fn every(&self, ms: u64, now: bool, f: impl Fn(&Core) + Send + 'static) { let w = Arc::downgrade(&self.0); thread::spawn(move || { let mut wait = !now; loop { if wait { let from = Instant::now(); while from.elapsed() < Duration::from_millis(ms) { thread::sleep(Duration::from_millis(ms.min(500))); if w.upgrade().is_none_or(|i| i.closing.load(SeqCst)) { return; } } } wait = true; let Some(i) = w.upgrade() else { return }; f(&Core(i)); } }); }
    pub fn stop(&self) { self.0.closing.store(true, SeqCst); self.0.rings.notify_all(); self.channels().stop_all(); self.0.runner.stop_all(); self.0.papers.stop_all(); self.0.keepers.stop_all(); self.0.grow.stop_all(); self.0.content.stop_all(); carry::stop_all(); crate::better::stop(); }
    /// Off until you switch it on, and then only meetings that end from that moment. 0 is off.
    pub fn hear_meetings(&self, since: i64) { self.0.since.store(since, SeqCst); self.0.meetings.switch(since > 0, since); if since > 0 { let m = self.0.meetings.clone(); thread::spawn(move || m.look()); } }

    fn reload(&self) { let l = P::load_all(&self.0.real); *self.0.list.lock().unwrap() = l; }
    pub fn looking(&self) -> bool { self.0.looking.load(SeqCst) }
    /// The projects, and what git says about the four that are shown.
    pub fn look(&self) { if self.0.looking.swap(true, SeqCst) { return; } self.reload(); for p in self.list().iter().take(4) { let l: Vec<Value> = P::folders(p).iter().map(|d| P::info(d)).collect(); self.0.infos.lock().unwrap().insert(text(p, "id").into(), json!(l)); } self.0.looking.store(false, SeqCst); self.push(); }
    pub fn state(&self) -> Value {
        let (demo, all) = (self.demo(), self.list()); let mut s = store::read_all(&self.root()); let real = self.0.real.to_string_lossy().into_owned(); let ours: HashSet<String> = list(&s, "tasks").iter().map(|t| P::norm(text(t, "dir"))).filter(|d| !d.is_empty()).collect();
        let chats: Vec<Value> = if demo { vec![] } else { P::chats(&mut self.0.seen.lock().unwrap()).into_iter().filter(|c| { let d = text(c, "cwd"); !yes(&c["helper"]) && !P::inside(d, &real) && !ours.iter().any(|o| P::inside(d, o)) }).map(carry::mark).collect() }; let names = |git: bool| all.iter().filter(|p| { let k = text(p, "kind"); if git { k.is_empty() || k == "git" } else { k == "folder" && P::folders(p).iter().any(is_dir) } }).map(|p| p["name"].clone()).collect::<Vec<_>>();
        let infos = self.0.infos.lock().unwrap().clone(); let projects: Vec<Value> = all.iter().take(4).map(|p| { let l = infos.get(text(p, "id")).and_then(|i| i.as_array().cloned()).unwrap_or_else(|| P::folders(p).iter().map(|d| json!({ "dir": d, "name": base(d) })).collect()); let mut o = json!({ "id": p["id"], "name": p["name"] }); if p.get("icon").is_some() { o["icon"] = p["icon"].clone(); }
            o["folders"] = l.into_iter().map(|mut f| { f["chats"] = chats.iter().filter(|c| millis().saturating_sub(c["at"].as_u64().unwrap_or(0)) < 7_200_000 && P::inside(text(c, "cwd"), text(&f, "dir"))).take(4).cloned().collect(); f }).collect(); o["tasks"] = list(&s, "tasks").iter().filter(|t| t["project"] == p["name"] || t["project"] == p["id"]).take(6).cloned().collect(); o }).collect();
        let owner = |c: &Value| all.iter().find(|x| P::folders(x).iter().any(|d| P::inside(text(c, "cwd"), d))).map(|p| p["name"].clone()).unwrap_or_else(|| json!(base(text(c, "cwd")))); let hearing: Vec<Value> = if demo { vec![] } else { [self.0.meetings.hearing(), self.0.papers.hearing(), self.0.outbox.hearing(), self.0.keepers.hearing(), self.0.grow.hearing(), self.0.content.hearing()].concat() }; let ch = self.0.channels.get().filter(|_| !demo);
        let o = json!({ "todo": todo::view(self), "gone": if demo { vec![] } else { all.iter().filter(|p| !P::folders(p).iter().any(is_dir)).map(|p| p["name"].clone()).collect::<Vec<_>>() }, "names": names(true), "plain": if demo { vec![] } else { names(false) }, "clients": if demo { Value::Null } else { self.0.flow.card() }, "hearing": hearing, "demo": demo, "root": self.root(), "at": millis(), "chats": chats.iter().take(12).map(|c| { let mut c = c.clone(); c["project"] = owner(&c); c }).collect::<Vec<_>>(), "projects": projects, "needs": [], "orca": null, "content": if demo { Value::Null } else { self.0.content.news() },
            "owners": ch.map(|ch| all.iter().filter_map(|p| Some((text(p, "name").to_string(), json!(ch.owner(p)?.id)))).collect::<serde_json::Map<_, _>>()).unwrap_or_default() }); if let (Value::Object(s), Value::Object(o)) = (&mut s, o) { s.extend(o); } s
    }
    /// Content for a page. `desk`: the page is on this computer, so a video can open here. Your phone can't do that.
    pub fn content_view(&self, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } let mut v = self.0.content.view(); if desk { v["opens"] = json!(true); } else if let Some(l) = v["accounts"].as_array_mut() { for a in l { if Path::new(text(a, "kit")).is_absolute() { a["kit"] = json!(crate::sys::base(text(a, "kit"))); } } } v }
    pub fn content_do(&self, o: &Value, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } if !desk && (o["do"] == "settings" && (o.get("footage").is_some() || o.get("posted").is_some() || o.get("kit").is_some()) || o["do"] == "account" && o["account"].get("kit").is_some()) { return json!({ "ok": false, "error": "Pick that folder on your computer" }); } if !desk && (o["do"] == "settings" && o.get("credits").is_some() || o["do"] == "reshoot") { return json!({ "ok": false, "error": "That changes what may be spent, so it only works on your computer" }); } if text(o, "do") != "open" { return self.0.content.act(o); } if !desk { return json!({ "ok": false, "error": "That opens on your computer only" }); } answer(self.0.content.opens(o).and_then(|w| self.hooks().open(&w)).map(|_| json!({}))) }
    /// How the posts did. It only reads what was kept here.
    pub fn content_results(&self, o: &Value) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } self.0.content.results(o) }
    /// Keep it growing, for the page of one channel. Your phone can see it, switch it on or off and ask for a look. The other choices are made here.
    pub fn grow_view(&self, ch: &str, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } answer(self.0.grow.view(ch, desk)) }
    pub fn grow_do(&self, o: &Value, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } answer(self.0.grow.act(o, desk).map(|_| json!({}))) }
    /// Jobs that repeat, for the page of one channel. Your phone can see them, switch one on or off and run one now.
    pub fn repeat_view(&self, ch: &str, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } answer(self.0.repeat.view(ch, desk)) }
    pub fn repeat_do(&self, o: &Value, desk: bool) -> Value { if self.demo() { return json!({ "ok": false, "error": "Leave the demo first" }); } answer(self.0.repeat.act(o, desk).map(|_| json!({}))) }
    fn ring(&self, f: impl FnOnce(&mut Rung)) { f(&mut self.0.bell.lock().unwrap()); self.0.rings.notify_all(); }
    /// Something changed. The new state is read a moment later, on a thread of its own.
    pub fn push(&self) { self.ring(|r| r.data = true); }

    pub fn answer(&self, id: &str, choice: &str, note: &str, seen: &str) -> Value {
        let r = store::answer_seen(&self.root(), id, choice, note, seen).and_then(|_| { if !self.demo() { self.0.runner.answered(id); self.0.meetings.answered(id)?; if id.starts_with("paper-") { self.0.papers.answered(id)?; } self.0.outbox.answered(id)?; self.0.keepers.answered(id)?; self.0.grow.answered(id)?; self.0.content.answered(id)?; if id.starts_with("ask-job-") { self.0.flow.safely(); } } Ok(json!({})) }); self.push(); answer(r)
    }
    /// Why you said no, added after it. It is only kept and shown: no step that acts on an answer runs here.
    pub fn reason(&self, id: &str, note: &str) -> Value { let r = store::reason(&self.root(), id, note).and_then(|_| { if !self.demo() { self.0.runner.reason(id)?; self.0.keepers.reason(id); self.0.grow.reason(id); } Ok(json!({})) }); self.push(); answer(r) }
    /// One chat from the list as a conversation, with what isn't committed in its folder.
    fn chat_file(&self, id: &str) -> Option<PathBuf> { self.0.seen.lock().unwrap().keys().find(|f| f.file_stem().is_some_and(|s| s == id)).cloned() }
    pub fn carry(&self, id: &str, words: &str) -> Res<Value> { let c = P::chats(&mut self.0.seen.lock().unwrap()).into_iter().find(|c| c["id"] == id).map(carry::mark); let (f, me) = (self.chat_file(id), self.clone()); carry::send(c.zip(f.as_deref()), id, words, move || me.push()) }
    pub fn talk(&self, id: &str) -> Res<Value> { let f = self.chat_file(id).ok_or("This chat isn’t on the list any more. You’ll find it under History")?; let mut t = talk::talk(&f, id)?; t["git"] = talk::changed(text(&t, "cwd")); t["open"] = json!(carry::elsewhere(id)); Ok(t) }
    pub fn detail(&self, id: &str) -> String { list(&store::read_all(&self.root()), "approvals").iter().find(|x| x["id"] == id).map(|a| [text(a, "more"), text(a, "detail")].into_iter().find(|x| !x.is_empty()).unwrap_or("").to_string()).unwrap_or_default() }
    /// A project and the folder in it that agents work from.
    pub fn folder(&self, project: &str, dir: &str) -> Res<(Value, String)> { let all = self.list(); let p = all.iter().find(|x| x["id"] == project).or_else(|| all.iter().find(|x| x["name"] == project)).cloned().ok_or("No such project")?; let l = P::folders(&p); let d = if dir.is_empty() { l.iter().find(|d| has_git(d)).or_else(|| l.iter().find(|d| is_dir(d))) } else { l.iter().find(|d| *d == dir) }; let d = d.filter(|d| is_dir(d)).cloned().ok_or("That folder isn’t there")?; Ok((p, d)) }
    fn named(&self, name: &str) -> Option<Value> { self.list().into_iter().find(|p| p["name"] == name) }
    fn main_folder(&self, name: &str) -> Option<String> { P::folders(&self.named(name)?).into_iter().find(|d| has_git(d)) }
    fn left(&self, name: &str) -> Res<Vec<Value>> { if self.demo() { return Ok(vec![]); } let Some(d) = self.main_folder(name) else { return Ok(vec![]) }; let s = store::read_all(&self.0.real); let t = list(&s, "tasks"); let busy: HashSet<String> = t.iter().map(|t| P::norm(text(t, "dir"))).filter(|d| !d.is_empty()).collect(); let taken: HashSet<String> = t.iter().filter(|t| yes(&t["start"]) && !["done", "stopped"].contains(&text(t, "stage"))).map(|t| P::norm(text(t, "start"))).collect(); let real = self.0.real.to_string_lossy().into_owned(); Ok(P::left(&d, |x| P::inside(x, &real) || busy.contains(&P::norm(x)))?.into_iter().map(|mut x| { x["taken"] = json!(taken.contains(&P::norm(text(&x, "dir")))); x }).collect()) }
    /// Work that was started before Tokening: your own unsaved files, and copies made by hand.
    pub fn unfinished(&self, name: &str) -> Value { match self.left(name) { Ok(l) => json!({ "ok": true, "list": l }), Err(e) => json!({ "ok": false, "list": [], "error": cut(&e, 200) }) } }
    pub fn bring(&self, name: &str, dir: &str, words: &str) -> Value {
        answer((|| { let l = self.left(name)?; let w = l.iter().find(|x| x["dir"] == dir).ok_or("That work isn’t there any more")?; if yes(&w["taken"]) { return Err("An agent already has this one".into()); } let d = self.main_folder(name).ok_or("That folder isn’t there")?; let b = text(w, "branch").rsplit('/').next().unwrap_or(""); let what = if b.is_empty() { "the earlier work".into() } else { b.split(['-', '_']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ") };
            let log = P::git(dir, &["log", "-12", "--format=- %s", &format!("{}..HEAD", P::main_of(&d))]).unwrap_or_default(); let ask = if !words.is_empty() { words.to_string() } else if yes(&w["own"]) { "Finish the unsaved work in my folder".into() } else { format!("Finish {what}") };
            let t = self.0.runner.create(name, &d, &format!("{ask}\n\nThis was started earlier. Find out from the changes what it was meant to do, finish that and nothing else.{}", if log.is_empty() { String::new() } else { format!("\nIts commits so far:\n{log}") }), Value::Null, dir)?; Ok(json!({ "id": t["id"] })) })())
    }
    pub fn create(&self, name: &str, place: &str) -> Value { answer((|| { if self.demo() { return Err("Leave the demo first".into()); } let d = P::create(&self.0.real, name, place)?; self.reload(); self.push(); let c = self.clone(); thread::spawn(move || c.look()); Ok(json!({ "name": base(&d), "dir": d })) })()) }
    fn on_list(&self, name: &str, f: impl FnOnce(&Path) -> Res<Value>) -> Value { answer((|| { if self.demo() { return Err("Leave the demo first".into()); } if list(&store::read_all(&self.0.real), "tasks").iter().any(|t| t["project"] == name && yes(&t["runner"]) && (BUSY.contains(&text(t, "stage")) || t["stage"] == "waiting" || t["check"].is_object())) { return Err("There is still work going on or waiting for your yes in it".into()); } let r = f(&self.0.real)?; self.look(); self.push(); Ok(r) })()) }
    /// The name on your list. Its jobs, your to-do cards and the client it belongs to move along.
    pub fn rename_project(&self, name: &str, to: &str) -> Value { self.on_list(name, |r| {
        let to = P::rename(r, name, to)?; for id in self.0.runner.ids() { if let Ok(t) = self.0.runner.read(&id) { if t["project"] == name { let mut t = t; t["project"] = json!(to); let _ = crate::sys::write_json(&r.join("tasks").join(format!("{id}.json")), &t); } } } todo::renamed(self, name, &to)?; crate::learn::renamed(r, name, &to)?;
        { let _one = crate::clients::books(); let c = self.0.papers.clients(); for mut x in c.all().unwrap_or_default() { let mut hit = false; for p in x["projects"].as_array_mut().into_iter().flatten() { if p["code"] == name { p["code"] = json!(to); hit = true; } } if hit { c.save(&x)?; } } } Ok(json!({ "name": to }))
    }) }
    pub fn remove_project(&self, name: &str) -> Value { self.on_list(name, |r| P::remove(r, name).map(|_| json!({}))) }
    pub fn move_project(&self, name: &str, dir: &str) -> Value { self.on_list(name, |r| P::moved(r, name, dir).map(|_| json!({}))) }
    /// A plain folder gets git, on your press.
    pub fn ready(&self, name: &str) -> Value { answer((|| { if self.demo() { return Err("That doesn’t work here".into()); } let d = self.named(name).and_then(|p| P::folders(&p).into_iter().find(|d| is_dir(d))).ok_or("That folder isn’t there")?; P::ready(&d)?; self.look(); self.push(); Ok(json!({})) })()) }
    pub fn task(&self, project: &str, dir: &str, words: &str) -> Value { self.task_as(project, dir, words, false) }
    /// twice: two agents each make it their own way.
    pub fn task_as(&self, project: &str, dir: &str, words: &str, twice: bool) -> Value { answer((|| { if self.demo() { return Err("Leave the demo first".into()); } let (p, d) = self.folder(project, dir)?; let t = self.0.runner.create_as(text(&p, "name"), &d, words, Value::Null, "", twice)?; Ok(json!({ "id": t["id"] })) })()) }
    /// More words about a job that is already under way: a change while it waits for your yes, a message while it is being built.
    pub fn amend(&self, id: &str, words: &str) -> Res<bool> { if id.starts_with("paper-") { return self.0.papers.change(id, words); } if id.starts_with("out-") { return self.0.outbox.change(id, words); } if id.starts_with("content-") { return self.0.content.change(id, words); } let t = self.0.runner.read(id)?; if t["stage"] == "waiting" { store::answer(&self.0.real, id, "change", words)?; self.0.runner.answered(id); return Ok(true); } Ok(self.0.runner.add(id, words)) }
    pub fn stop_task(&self, id: &str) -> Value { json!({ "ok": self.0.runner.stop(id) }) }
    /// Takes out something an earlier job taught.
    pub fn forget(&self, lesson: &str) -> Value { answer((|| { if self.demo() { return Err("Leave the demo first".into()); } self.0.runner.forget(lesson)?; self.push(); Ok(json!({})) })()) }
    pub fn undo(&self, id: &str) -> Value { answer((|| { if self.demo() { return Err("Leave the demo first".into()); } self.0.runner.undo_done(id)?; Ok(json!({})) })()) }
    pub fn carry_on(&self, id: &str) -> Value { json!({ "ok": self.0.runner.carry_on(id) }) }
    pub fn reopen(&self, id: &str) -> Value { answer(todo::reopen(self, id).map(|_| json!({}))) }
}
