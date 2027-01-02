//! One Claude you talk to, and channels behind it: a Claude for each part of your work, with its own chat, notes and projects.
//! Everything is kept in your own folder: channels\<id>\channel.json, memory.md, chat.json and said.jsonl.
use crate::{ask::{self, label, Ask, Say, Think, Turn, MAIN}, clients::{self, list, yes}, papers::word, projects::{folders, inside}, store::{load, text}, sys::{b36, cut, es, millis, slug, write_json, Res}};
use regex::Regex;
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::{Path, PathBuf}, sync::{Arc, LazyLock, Mutex, Weak}};

macro_rules! re { ($n:ident, $r:expr) => { static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($r).unwrap()); } }
pub const MAINID: &str = "claude";
fn bare(s: &str) -> String { clients::bare(s).replace(' ', "") }
fn flat(s: &str) -> String { re!(BOLD, r"\*\*([^*\n]+)\*\*"); re!(CODE, r"`([^`\n]+)`"); CODE.replace_all(&BOLD.replace_all(s, "$1"), "$1").into_owned() } // the small cards show plain words
fn strings(v: &Value, k: &str) -> Vec<String> { list(v, k).iter().filter_map(|x| x.as_str().map(String::from)).collect() }

pub struct Channel { pub id: String, pub name: String, pub order: f64, pub folders: Vec<String>, pub brands: Vec<String>, pub ask: Ask }
/// about(channel) and act(what, said, channel) come from acts. news(channel, text): a channel answered something that was passed on to it. changed only rings a bell.
pub struct Around { pub think: Think, pub about: Box<dyn Fn(&Channels, &Channel) -> String + Send + Sync>, pub act: Box<dyn Fn(&Value, &str, &Channels, &Channel) -> String + Send + Sync>, pub changed: Box<dyn Fn() + Send + Sync>, pub news: Box<dyn Fn(&Channel, &str) + Send + Sync> }
pub struct In { root: PathBuf, a: Around, all: Mutex<Vec<Arc<Channel>>>, fresh: Mutex<HashSet<String>>, books: Mutex<()> }
#[derive(Clone)]
pub struct Channels(pub Arc<In>);

impl Channels {
    pub fn new(root: &Path, a: Around) -> Self { let c = Channels(Arc::new(In { root: root.into(), a, all: Default::default(), fresh: Default::default(), books: Mutex::new(()) })); c.open(MAINID, "Everything", &Value::Null, MAIN); c.look(); c }
    pub fn dir(&self) -> PathBuf { self.0.root.join("channels") }
    fn open(&self, id: &str, name: &str, o: &Value, who: &str) {
        fn find(w: &Weak<In>, id: &str) -> Option<(Channels, Arc<Channel>)> { let c = Channels(w.upgrade()?); let ch = c.get(id)?; Some((c, ch)) } let (w1, w2, w3) = (Arc::downgrade(&self.0), Arc::downgrade(&self.0), Arc::downgrade(&self.0)); let (i1, i2) = (id.to_string(), id.to_string());
        let ask = Ask::new(&self.dir().join(id), who, ask::Around { think: self.0.a.think.clone(), about: Box::new(move || find(&w1, &i1).map(|(c, ch)| c.words(&ch)).unwrap_or_default()), act: Box::new(move |o, said| find(&w2, &i2).map(|(c, ch)| (c.0.a.act)(o, said, &c, &ch)).unwrap_or_default()), changed: Box::new(move || if let Some(c) = w3.upgrade() { (c.a.changed)(); }) });
        self.0.all.lock().unwrap().push(Arc::new(Channel { id: id.into(), name: name.into(), order: o["order"].as_f64().unwrap_or(99.0), folders: strings(o, "folders"), brands: strings(o, "brands"), ask }));
    }
    pub fn all(&self) -> Vec<Arc<Channel>> { self.0.all.lock().unwrap().clone() }
    pub fn get(&self, id: &str) -> Option<Arc<Channel>> { self.0.all.lock().unwrap().iter().find(|c| c.id == id).cloned() }
    pub fn main(&self) -> Arc<Channel> { self.get(MAINID).expect("the main Claude is always there") }
    pub fn look(&self) { re!(ID, r"^[a-z0-9][a-z0-9-]{0,40}$"); let mut l: Vec<String> = fs::read_dir(self.dir()).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect(); l.sort(); for id in l { if id == MAINID || !ID.is_match(&id) { continue; } let have = self.get(&id); if let Some(c) = load(&self.dir().join(&id).join("channel.json")).filter(|c| yes(&c["name"])) { let n = word(&c["name"]); if let Some(h) = have { if h.name == cut(&n, 40) && h.order == c["order"].as_f64().unwrap_or(99.0) && h.folders == strings(&c, "folders") && h.brands == strings(&c, "brands") || h.ask.busy() { continue; } self.0.all.lock().unwrap().retain(|x| x.id != id); } self.open(&id, &cut(&n, 40), &c, &ask::part(&n)); } } }
    pub fn parts(&self) -> Vec<Arc<Channel>> { let mut l: Vec<_> = self.all().into_iter().filter(|c| c.id != MAINID).collect(); l.sort_by(|a, b| a.order.total_cmp(&b.order).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))); l }
    pub fn find(&self, name: &str) -> Option<Arc<Channel>> { let n = bare(name); if n.is_empty() { return None; } self.parts().into_iter().find(|c| c.id == name || bare(&c.name) == n) }
    /// Which part of the work a project belongs to: by its folder, or by the same name.
    pub fn owner(&self, p: &Value) -> Option<Arc<Channel>> { let (l, d) = (self.parts(), folders(p)); l.iter().find(|c| c.folders.iter().any(|f| d.iter().any(|d| inside(d, f)))).or_else(|| l.iter().find(|c| bare(&c.name) == bare(text(p, "name")))).cloned() }
    pub fn make(&self, name: &str) -> Res<Arc<Channel>> {
        let name = clients::flat(name, 40); if bare(&name).is_empty() { return Err("A channel needs a name".into()); } let id = slug(&name, 41, &format!("channel-{}", b36(millis()))); if self.find(&name).is_some() || self.get(&id).is_some() { return Err("There is already a channel with that name".into()); }
        fs::create_dir_all(self.dir().join(&id)).map_err(es)?; write_json(&self.dir().join(&id).join("channel.json"), &json!({ "name": name, "order": self.parts().len() + 1, "folders": [] }))?; self.look(); (self.0.a.changed)(); self.get(&id).ok_or_else(|| "That channel couldn’t be made".into())
    }
    /// Its chat and notes stay with it. Only the name changes.
    pub fn rename(&self, id: &str, name: &str) -> Res<()> {
        let c = self.parts().into_iter().find(|c| c.id == id).ok_or("That channel is gone")?; let name = clients::flat(name, 40); if bare(&name).is_empty() { return Err("A channel needs a name".into()); } if self.find(&name).is_some_and(|x| x.id != id) { return Err("There is already a channel with that name".into()); } if c.ask.busy() { return Err("It is answering right now. Try again in a moment".into()); }
        let f = self.dir().join(id).join("channel.json"); let mut o = load(&f).ok_or("channel.json can’t be read")?; o["name"] = json!(name); write_json(&f, &o)?; self.look(); (self.0.a.changed)(); Ok(())
    }
    /// Takes it off the list. Nothing is deleted: its chat and notes move to channels-removed.
    pub fn remove(&self, id: &str) -> Res<()> {
        let c = self.parts().into_iter().find(|c| c.id == id).ok_or("That channel is gone")?; if c.ask.busy() { return Err("It is answering right now. Stop it first".into()); } c.ask.close(); let d = self.0.root.join("channels-removed"); fs::create_dir_all(&d).map_err(es)?;
        fs::rename(self.dir().join(id), d.join(format!("{id}-{}", b36(millis())))).map_err(|e| format!("It couldn’t be moved: {e}"))?; self.0.all.lock().unwrap().retain(|x| x.id != id); self.0.fresh.lock().unwrap().remove(id); (self.0.a.changed)(); Ok(())
    }
    /// News waits on disk until the main Claude has heard it.
    fn news(&self) -> Vec<Value> { load(&self.dir().join(MAINID).join("news.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default() }
    fn set_news(&self, l: &[Value]) { let _ = fs::write(self.dir().join(MAINID).join("news.json"), json!(l[l.len().saturating_sub(12)..]).to_string()); }
    pub fn words(&self, ch: &Channel) -> String {
        let base = (self.0.a.about)(self, ch); if ch.id != MAINID { return base; } let or = |l: Vec<String>, n: &str| if l.is_empty() { n.to_string() } else { l.join("\n") };
        let p = self.parts().iter().map(|c| format!("{}{}", c.name, if c.ask.busy() { format!(", busy with: {}", cut(&c.ask.now().map(|n| n.say.q).unwrap_or_default(), 120)) } else { String::new() })).collect(); let n = self.news().iter().map(|x| format!("{} answered “{}”: {}", text(x, "name"), cut(text(x, "q"), 160), cut(text(x, "text"), 900))).collect();
        format!("Channels:\n{}\nNews:\n{}\n{base}", or(p, "none yet. They can ask you for one"), or(n, "none"))
    }
    /// Something you typed or said, to the main Claude or straight to a channel.
    pub fn ask(&self, to: &str, say: Say, done: Option<Box<dyn FnOnce(&Turn) + Send>>) -> bool {
        let Some(c) = self.get(if to.is_empty() { MAINID } else { to }) else { return false }; self.0.fresh.lock().unwrap().remove(&c.id); let had = if c.id == MAINID { self.news().len() } else { 0 }; let (me, id) = (self.clone(), c.id.clone());
        c.ask.ask(say, Some(Box::new(move |n| { if had > 0 && n.error.is_empty() { let _one = me.0.books.lock().unwrap(); let l = me.news(); me.set_news(&l[had.min(l.len())..]); } if n.error != "You stopped it" { me.0.fresh.lock().unwrap().insert(id); } (me.0.a.changed)(); if let Some(d) = done { d(n); } })))
    }
    /// The main Claude passes something on. The answer comes back as news, and is never a reason to start work by itself.
    pub fn tell(&self, name: &str, words: &str) -> String {
        let Some(c) = self.find(name) else { let n = cut(name, 40); return format!("There is no channel called {}.", if n.is_empty() { "that" } else { &n }); }; if words.trim().is_empty() { return "Say what to ask.".into(); } let (me, ch) = (self.clone(), c.clone());
        c.ask.ask(Say { q: words.into(), from: "Everything".into(), ..Default::default() }, Some(Box::new(move |n| { if n.error == "You stopped it" { return; } let said = if n.error.is_empty() { n.text.clone() } else { format!("It went wrong: {}", n.error) }; { let _one = me.0.books.lock().unwrap(); let mut l = me.news(); l.push(json!({ "name": ch.name, "q": n.say.q, "text": said, "at": millis() })); me.set_news(&l); } me.0.fresh.lock().unwrap().insert(ch.id.clone()); (me.0.a.changed)(); (me.0.a.news)(&ch, &said); }))); String::new()
    }
    /// You looked at it, or wrote there yourself.
    pub fn seen(&self, id: &str) { if self.0.fresh.lock().unwrap().remove(id) { (self.0.a.changed)(); } }
    pub fn stop_all(&self) { for c in self.all() { c.ask.close(); } }
    pub fn busy(&self) -> bool { self.all().iter().any(|c| c.ask.busy()) }
    /// The end of a chat in the shape of a Claude Code chat, to suggest what to write next. Calls and answers that broke off suggest nothing.
    pub fn turns(&self, id: &str) -> Option<Value> {
        let c = self.get(id)?; let since = c.ask.kept()["since"].as_f64().unwrap_or(0.0);
        Some(json!({ "turns": c.ask.said(4).iter().filter(|x| x["at"].as_f64().unwrap_or(0.0) > since).map(|x| json!({ "at": x["at"], "text": x["q"], "parts": if x["talk"].is_array() || !text(x, "error").is_empty() { json!([]) } else { json!([{ "say": x["text"] }]) } })).collect::<Vec<_>>() }))
    }
    /// For the cards: who is there, who is busy, and the last of what was said.
    pub fn view(&self, waits: impl Fn(&Channel) -> usize) -> Vec<Value> {
        let mut l = vec![self.main()]; l.extend(self.parts()); l.iter().map(|c| { let v = c.ask.view(); let since = c.ask.kept()["since"].as_f64().unwrap_or(0.0); let k = |k: &str, none: Value| if v.is_null() { none } else { v[k].clone() }; let s = || json!(""); let none = || json!([]);
            json!({ "id": c.id, "name": c.name, "busy": c.ask.busy(), "yes": waits(c), "fresh": self.0.fresh.lock().unwrap().contains(&c.id), "q": label(v["q"].as_str().unwrap_or(""), &strings(&v, "files")), "steps": if yes(&v["busy"]) { v["steps"].clone() } else { none() }, "next": k("next", json!(0)), "line": k("line", none()), "more": k("more", none()), "files": k("files", none()), "live": k("live", s()), "tip": k("tip", s()), "error": if v["state"] == "Stopped" { v["text"].clone() } else { s() },
                "said": c.ask.said(6).iter().filter(|x| x["at"].as_f64().unwrap_or(0.0) > since).map(|x| { let mut q = vec![label(text(x, "q"), &strings(x, "files"))]; q.extend(strings(x, "more")); let (t, e) = (text(x, "text"), text(x, "error")); json!({ "at": x["at"], "from": text(x, "from"), "q": cut(&q.join("\n"), 600), "text": cut(&flat(&[t, e].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n")), 1500), "bad": !e.is_empty() }) }).collect::<Vec<_>>() }) }).collect()
    }
}
