//! The team's shared Postgres: the projects you chose to share with their status, and the releases of your apps.
//! Only what report() and the release form name is ever sent. Tasks, chats, meetings, code and folders stay here.
use crate::{board::BUSY, clients::{list, yes}, projects as P, settings, store::text, sys::{cut, es, Res}};
use regex::Regex;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, error::Error, fs, io::ErrorKind, path::{Path, PathBuf}, sync::{Arc, Mutex, MutexGuard, PoisonError}, time::Duration};
use tokio::{runtime::Runtime, time::timeout};
use tokio_postgres::{config::SslMode, types::{ToSql, Type}, Client, Config, NoTls, Row};

fn say(code: &str) -> Option<&'static str> {
    Some(match code { "28P01" => "The name or password is wrong", "28000" => "This login may not connect", "3D000" => "There is no database with that name", "3F000" | "42P01" | "42704" => "The team tables aren’t in this database yet. Run db/team.sql first", "23505" => "That release is there already",
        "23514" => "Something in there isn’t allowed. The version needs numbers like 2.4.0 and the link starts with https://", "42501" => "Only the person who added it can do that", _ => return None })
}
/// What went wrong, in plain words, with the code Postgres gave it.
struct Oops { code: String, text: String }
impl From<Oops> for String { fn from(e: Oops) -> String { e.text } }
const SLOW: &str = "The server takes too long to answer";
fn plain(e: tokio_postgres::Error) -> Oops {
    if let Some(d) = e.as_db_error() { let code = d.code().code().to_string(); return Oops { text: say(&code).map_or_else(|| cut(d.message(), 200), String::from), code }; }
    let (mut all, mut kind, mut at) = (e.to_string(), None, e.source()); while let Some(x) = at { all += &format!(": {x}"); if let Some(io) = x.downcast_ref::<std::io::Error>() { kind = kind.or(Some(io.kind())); } at = x.source(); }
    let low = all.to_lowercase(); let t = if low.contains("certificate") { "The server’s certificate isn’t known on this computer. Ask for its certificate file and add ?sslrootcert=/path/to/file to the address" } else if low.contains("tls") || low.contains("ssl") { "The server doesn’t offer an encrypted connection" }
        else if kind == Some(ErrorKind::ConnectionRefused) { "The server doesn’t answer. Check the address and that it is running" } else if kind == Some(ErrorKind::TimedOut) || low.contains("timed out") || low.contains("timeout") { SLOW } else if low.contains("lookup") || low.contains("resolve") || low.contains("host is known") { "That server can’t be found. Check the address" } else { &all };
    Oops { code: String::new(), text: cut(t, 200) }
}

#[derive(Clone)]
pub struct Address { pub host: String, pub port: u16, pub user: String, password: String, pub database: String, pub local: bool, ca: Option<Vec<u8>> }
impl Address { pub fn password(&self) -> &str { &self.password } }
fn decoded(s: &str) -> Res<String> {
    let bad = || "Write % in the password as %25".to_string(); let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() { if b[i] == b'%' { let h = b.get(i + 1..i + 3).filter(|h| h.iter().all(u8::is_ascii_hexdigit)).ok_or_else(bad)?; out.push(u8::from_str_radix(std::str::from_utf8(h).map_err(|_| bad())?, 16).map_err(|_| bad())?); i += 3; } else { out.push(b[i]); i += 1; } } String::from_utf8(out).map_err(|_| bad())
}
/// The address holds the password. Away from this computer it only travels encrypted, to a server that proves who it is.
pub fn address(t: &str) -> Res<Address> {
    let u = url::Url::parse(t.trim()).ok().filter(|u| ["postgres", "postgresql"].contains(&u.scheme()) && u.host_str().is_some_and(|h| !h.is_empty()) && !u.username().is_empty()).ok_or("That isn’t a database address. It looks like postgres://sara:password@server.example:5432/team")?;
    let host = u.host_str().unwrap_or("").trim_start_matches('[').trim_end_matches(']').to_string(); let local = ["localhost", "127.0.0.1", "::1"].contains(&host.as_str()); let of = |k: &str| u.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).unwrap_or_default(); let ca = of("sslrootcert");
    if !local && ["disable", "allow", "prefer", "no-verify"].contains(&of("sslmode").as_str()) { return Err("This server is reached over the internet, so the connection has to be encrypted. Leave sslmode out".into()); }
    let (user, password, database) = (decoded(u.username())?, decoded(u.password().unwrap_or(""))?, decoded(u.path().trim_start_matches('/'))?);
    let ca = if local || ca.is_empty() || ca == "system" { None } else { Some(fs::read(&ca).map_err(|_| format!("The certificate file isn’t there: {ca}"))?) };
    Ok(Address { host, port: u.port().filter(|p| *p > 0).unwrap_or(5432), user, password, database: if database.is_empty() { "postgres".into() } else { database }, local, ca })
}

/// github.com/shop/app, however it was cloned. Only a fingerprint of it leaves this computer.
pub fn same(url: &str) -> String { let mut s = url.trim().to_string(); for (r, to) in [(r"(?i)^[a-z+]+://", ""), (r"^[^@/]*@", ""), (r"^([^/:]+):(?:\d+/)?", "$1/"), (r"\.git/?$|/$", "")] { s = Regex::new(r).unwrap().replace(&s, to).into_owned(); } s.to_lowercase() }
pub fn print(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect() }
/// What the team sees of one project: a word and two numbers.
pub fn report(s: &Value, p: &Value) -> Value {
    let (name, id) = (text(p, "name"), text(p, "id")); let mine: Vec<&Value> = list(s, "tasks").iter().filter(|t| { let x = text(t, "project"); !x.is_empty() && (x == name || x == id) }).collect(); let at = |g: &str| mine.iter().filter(|t| text(t, "stage") == g).count();
    let busy = mine.iter().filter(|t| BUSY.contains(&text(t, "stage"))).count(); let chats = list(s, "chats").iter().filter(|c| c["state"] == "working" && text(c, "project") == name).count(); let waiting = at("waiting");
    let state = if chats > 0 { "working" } else if let Some(g) = ["working", "qa", "planned", "heard"].into_iter().find(|g| at(g) > 0) { g } else if waiting > 0 { "waiting" } else if mine.first().is_some_and(|t| text(t, "stage") == "done") { "done" } else { "idle" };
    json!({ "state": state, "working": (busy + chats).min(999), "waiting": waiting.min(999) })
}

/// One connection, for as long as one thing takes.
struct Db { run: Runtime, client: Option<Client>, line: Option<tokio::task::JoinHandle<()>> }
type Args<'a> = &'a [(&'a (dyn ToSql + Sync), Type)];
impl Db {
    fn open(a: &Address) -> Result<Db, Oops> {
        let other = |e: String| Oops { code: String::new(), text: e }; let run = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| other(es(e)))?;
        let mut c = Config::new(); c.host(&a.host).port(a.port).user(&a.user).password(&a.password).dbname(&a.database).application_name("tokenling").connect_timeout(Duration::from_secs(8)).ssl_mode(if a.local { SslMode::Disable } else { SslMode::Require });
        let tls = if a.local { None } else { Some(tokio_postgres_rustls::MakeRustlsConnect::new(trust(a.ca.as_deref()).map_err(other)?)) };
        let (client, line) = run.block_on(async { let go = async { Ok::<_, tokio_postgres::Error>(match tls { None => { let (c, l) = c.connect(NoTls).await?; (c, tokio::spawn(async move { let _ = l.await; })) } Some(t) => { let (c, l) = c.connect(t).await?; (c, tokio::spawn(async move { let _ = l.await; })) } }) }; match timeout(Duration::from_secs(10), go).await { Ok(r) => r.map_err(plain), Err(_) => Err(other(SLOW.into())) } })?;
        Ok(Db { run, client: Some(client), line: Some(line) })
    }
    /// Values travel apart from the SQL. Nothing is prepared on the server, so it also works behind a connection pooler.
    fn ask(&self, sql: &str, v: Args) -> Result<Vec<Row>, Oops> { let c = self.client.as_ref().expect("open until it is dropped"); self.run.block_on(async { match timeout(Duration::from_secs(10), c.query_typed(sql, v)).await { Ok(r) => r.map_err(plain), Err(_) => Err(Oops { code: String::new(), text: SLOW.into() }) } }) }
}
impl Drop for Db { fn drop(&mut self) { self.client.take(); if let Some(l) = self.line.take() { self.run.block_on(async { let _ = timeout(Duration::from_secs(1), l).await; }); } } }
#[allow(deprecated)] // ring is the one that builds everywhere without extra tools
fn trust(ca: Option<&[u8]>) -> Res<rustls::ClientConfig> {
    use rustls::pki_types::{pem::PemObject, CertificateDer}; let mut roots = rustls::RootCertStore::empty();
    match ca { Some(pem) => { for c in CertificateDer::pem_slice_iter(pem) { roots.add(c.map_err(es)?).map_err(es)?; } if roots.is_empty() { return Err("There is no certificate in that certificate file".into()); } } None => roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()) }
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions().map_err(es)?.with_root_certificates(roots).with_no_client_auth())
}

type Turn = Box<dyn Fn(&[u8]) -> Res<Vec<u8>> + Send + Sync>;
/// What Team needs from around it. `hide` and `show` keep the address unreadable for others on this computer.
pub struct Around { pub hide: Turn, pub show: Turn, pub list: Box<dyn Fn() -> Vec<Value> + Send + Sync>, pub state: Box<dyn Fn() -> Value + Send + Sync> }
#[derive(Default)]
struct Now { at: Option<Address>, sent: String, error: String }
pub struct Team { root: PathBuf, file: PathBuf, around: Around, now: Mutex<Now> }
type Held<'a> = MutexGuard<'a, Now>;
fn put(s: &Value, n: usize) -> String { let t = match s { Value::String(s) => s.clone(), Value::Null => String::new(), x => x.to_string() }; t.trim().chars().take(n).collect() }
fn number(id: &str) -> Res<i64> { id.parse().map_err(|_| "That release isn’t there".into()) }

impl Team {
    pub fn new(root: &Path, file: &Path, around: Around) -> Team { Team { root: root.into(), file: file.into(), around, now: Default::default() } }
    /// One thing at a time, so a report that is under way can't bring back what you just stopped sharing.
    fn hold(&self) -> Held<'_> { self.now.lock().unwrap_or_else(PoisonError::into_inner) }
    /// The saved address, if there is one.
    pub fn start(&self) { let mut n = self.hold(); match fs::read(&self.file) { Ok(b) => match (self.around.show)(&b).and_then(|b| String::from_utf8(b).map_err(es)).and_then(|t| address(&t)) { Ok(a) => n.at = Some(a), Err(_) => n.error = "The saved address can’t be read. Connect again".into() }, Err(e) if e.kind() == ErrorKind::NotFound => {} Err(_) => n.error = "The saved address can’t be read. Connect again".into() } }
    fn open(&self, n: &Held) -> Res<Db> { Ok(Db::open(n.at.as_ref().ok_or("Connect to the team first")?)?) }
    fn shared(&self) -> Map<String, Value> { settings::read(&self.root).get("team").and_then(|t| t.as_object().cloned()).unwrap_or_default() }
    /// Every 20 seconds. Only a change is sent.
    pub fn tick(&self) { let mut n = self.hold(); if n.at.is_none() { return; } n.error = self.send(&mut n, None).err().unwrap_or_default(); }
    fn send(&self, n: &mut Held, db: Option<&Db>) -> Res<()> {
        let s = (self.around.state)(); if yes(&s["demo"]) || n.at.is_none() { return Ok(()); } let shared = self.shared(); let mut seen = HashSet::new();
        let l: Vec<(String, Value)> = (self.around.list)().iter().filter_map(|p| { let k = text(&Value::Object(shared.clone()), text(p, "id")).to_string(); (!k.is_empty() && seen.insert(k.clone())).then(|| (k, report(&s, p))) }).collect(); let k = json!(l).to_string(); if k == n.sent { return Ok(()); }
        if !l.is_empty() {
            let num = |k: &str| l.iter().map(|x| x.1[k].as_i64().unwrap_or(0) as i32).collect::<Vec<i32>>(); let keys: Vec<&str> = l.iter().map(|x| x.0.as_str()).collect(); let states: Vec<&str> = l.iter().map(|x| text(&x.1, "state")).collect(); let own; let db = match db { Some(d) => d, None => { own = self.open(n)?; &own } };
            db.ask("insert into tokenling.status (project, state, working, waiting) select * from unnest($1::text[], $2::text[], $3::int[], $4::int[]) on conflict (project, member) do update set state = excluded.state, working = excluded.working, waiting = excluded.waiting", &[(&keys, Type::TEXT_ARRAY), (&states, Type::TEXT_ARRAY), (&num("working"), Type::INT4_ARRAY), (&num("waiting"), Type::INT4_ARRAY)])?;
        }
        n.sent = k; Ok(())
    }
    /// The address is only kept after it worked, for a login that the rules in the database apply to.
    fn connect(&self, t: &str) -> Res<()> {
        let mut n = self.hold(); let kept = (self.around.hide)(t.trim().as_bytes()).map_err(|_| "This computer can’t keep the password safely, so it isn’t saved")?; if n.at.is_some() { return Err("Disconnect first".into()); } let a = address(t)?; let db = Db::open(&a)?;
        let r = db.ask("select rolsuper or rolbypassrls or coalesce(pg_has_role(current_user, (select nspowner from pg_namespace where nspname = 'tokenling'), 'member'), false) as boss, pg_has_role(current_user, 'tokenling_team', 'member') as ok from pg_roles where rolname = current_user", &[])?; let is = |k: &str| r.first().is_some_and(|r| r.get::<_, Option<bool>>(k) == Some(true));
        if is("boss") { return Err("This is the administrator’s login. Make one for yourself, so the team’s rules count for you too".into()); } if !is("ok") { return Err("This login isn’t on the team yet. The administrator adds it".into()); } db.ask("select from tokenling.projects limit 1", &[])?;
        if let Some(d) = self.file.parent() { fs::create_dir_all(d).map_err(es)?; } fs::write(&self.file, kept).map_err(es)?; #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; fs::set_permissions(&self.file, fs::Permissions::from_mode(0o600)).map_err(es)?; }
        *n = Now { at: Some(a), ..Default::default() }; Ok(())
    }
    /// Leaving takes your status along. Without a connection it can't, and then you are told.
    fn leave(&self) -> Res<bool> { let mut n = self.hold(); let left = self.open(&n).and_then(|d| Ok(d.ask("delete from tokenling.status where member = current_user", &[])?)).is_err(); settings::write(&self.root, &[("team", None)])?; if let Err(e) = fs::remove_file(&self.file) { if e.kind() != ErrorKind::NotFound { return Err(es(e)); } } *n = Now::default(); Ok(left) }
    fn key(p: &Value) -> String { let url = P::folders(p).iter().find(|d| Path::new(d).join(".git").exists()).and_then(|d| P::git(d, &["remote", "get-url", "origin"]).ok()).unwrap_or_default(); print(&if url.trim().is_empty() { format!("name/{}", text(p, "name").trim().to_lowercase()) } else { same(&url) }) }
    fn share(&self, id: &str, on: bool) -> Res<()> {
        let mut n = self.hold(); let mut shared = self.shared(); let p = (self.around.list)().into_iter().find(|p| text(p, "id") == id);
        let key = if on { p.as_ref().map(Self::key) } else { shared.get(id).and_then(|k| k.as_str()).map(String::from) }.ok_or("No such project")?; let db = self.open(&n)?; let k: (&(dyn ToSql + Sync), Type) = (&key, Type::TEXT);
        if on { let name: String = p.as_ref().map(|p| text(p, "name").chars().take(80).collect()).unwrap_or_default(); db.ask("insert into tokenling.projects (key, name) values ($1, $2) on conflict do nothing", &[k, (&name, Type::TEXT)])?; shared.insert(id.into(), json!(key)); }
        else { db.ask("delete from tokenling.status where project = $1 and member = current_user", std::slice::from_ref(&k))?; match db.ask("delete from tokenling.projects p where key = $1 and added_by = current_user and not exists (select from tokenling.status where project = p.key) and not exists (select from tokenling.releases where project = p.key)", &[k]) { Err(e) if e.code != "23503" => return Err(e.into()), _ => {} } shared.shift_remove(id); }
        settings::write(&self.root, &[("team", Some(Value::Object(shared)))])?; n.sent.clear(); if on { self.send(&mut n, Some(&db))?; } Ok(())
    }
    fn view(&self) -> Value {
        let n = self.hold(); let shared = self.shared(); let mut o = json!({ "ok": true, "on": n.at.is_some(), "host": n.at.as_ref().map(|a| &a.host), "me": n.at.as_ref().map(|a| &a.user), "error": n.error, "mine": (self.around.list)().iter().map(|p| json!({ "id": p["id"], "name": p["name"], "shared": shared.contains_key(text(p, "id")) })).collect::<Vec<_>>() }); if n.at.is_none() { return o; }
        let all = || -> Res<Value> {
            let db = self.open(&n)?; let projects = rows(&db.ask("select key, name from tokenling.projects order by lower(name)", &[])?)?; let status = rows(&db.ask("select project, member, state, working, waiting, updated from tokenling.status order by updated desc", &[])?)?;
            let l = db.ask("select id, project, platform, version, build, stage, link, notes, checks, added_by, changed_by, updated from tokenling.releases order by updated desc limit 100", &[])?; let ids: Vec<i64> = l.iter().map(|r| r.get("id")).collect();
            let tests = if ids.is_empty() { json!([]) } else { rows(&db.ask("select release, member, device, works, note, updated from tokenling.tests where release = any($1::bigint[]) order by updated desc", &[(&ids, Type::INT8_ARRAY)])?)? }; Ok(json!({ "projects": projects, "status": status, "releases": rows(&l)?, "tests": tests })) };
        match all() { Ok(v) => for (k, x) in v.as_object().into_iter().flatten() { o[k] = x.clone(); }, Err(e) => o["error"] = json!(e) } o
    }
    /// What the page may ask for. The database checks every value again.
    pub fn act(&self, o: &Value) -> Res<Value> {
        let t = |k: &str, n: usize| put(&o[k], n); let id = t("id", 100); let on = yes(&o["on"]); let one = |sql: &str, v: Args| -> Res<Vec<Row>> { let n = self.hold(); Ok(self.open(&n)?.ask(sql, v)?) }; let s = Type::TEXT;
        match text(o, "do") {
            "connect" => self.connect(text(o, "address"))?, "leave" => return Ok(json!({ "ok": true, "left": self.leave()? })), "share" => self.share(&id, on)?, "see" => {}
            "release" => { one("insert into tokenling.releases (project, platform, version, build, link, notes) values ($1, $2, $3, $4, $5, $6)", &[(&t("project", 40), s.clone()), (&t("platform", 10), s.clone()), (&t("version", 31), s.clone()), (&t("build", 30), s.clone()), (&t("link", 501), s.clone()), (&t("notes", 1000), s)])?; }
            "stage" => { one("update tokenling.releases set stage = $2 where id = $1", &[(&number(&id)?, Type::INT8), (&t("stage", 10), s)])?; }
            "check" => { one("update tokenling.releases set checks = case when $3 then array_append(array_remove(checks, $2), $2) else array_remove(checks, $2) end where id = $1", &[(&number(&id)?, Type::INT8), (&t("check", 20), s), (&on, Type::BOOL)])?; }
            "test" => { let d = t("device", 60); if d.is_empty() { return Err("Write what you tested it on".into()); } one("insert into tokenling.tests (release, device, works, note) values ($1, $2, $3, $4) on conflict (release, member, device) do update set works = excluded.works, note = excluded.note", &[(&number(&id)?, Type::INT8), (&d, s.clone()), (&yes(&o["works"]), Type::BOOL), (&t("note", 300), s)])?; }
            "remove" => if one("delete from tokenling.releases where id = $1 returning id", &[(&number(&id)?, Type::INT8)])?.is_empty() { return Err("Only the person who added it can do that".into()); },
            _ => return Err("Not here".into()),
        }
        Ok(self.view())
    }
}
/// Rows as the page reads them: big numbers as text, times as text.
fn rows(l: &[Row]) -> Res<Value> {
    let mut out = vec![]; for r in l { let mut o = Map::new(); for (i, c) in r.columns().iter().enumerate() { let v = match *c.type_() { Type::INT8 => r.try_get::<_, i64>(i).map(|n| json!(n.to_string())), Type::INT4 => r.try_get::<_, i32>(i).map(|n| json!(n)), Type::BOOL => r.try_get::<_, bool>(i).map(|b| json!(b)), Type::TEXT_ARRAY => r.try_get::<_, Vec<String>>(i).map(|a| json!(a)), Type::TIMESTAMPTZ => r.try_get::<_, chrono::DateTime<chrono::Utc>>(i).map(|t| json!(t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))), _ => r.try_get::<_, String>(i).map(|s| json!(s)) }.map_err(es)?; o.insert(c.name().into(), v); } out.push(Value::Object(o)); } Ok(Value::Array(out))
}
