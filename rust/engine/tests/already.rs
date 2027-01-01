//! A card that waits while its work reaches the main version another way. Real git, on small practice projects.
use engine::{online::Online, projects::git, runner::Runner, store::{ensure, load}, sys::{write_json, Res}};
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}, sync::{atomic::{AtomicUsize, Ordering::SeqCst}, Arc}, time::Duration};

struct Nobody; impl Online for Nobody { fn site(&self, _: &str) -> String { String::new() } fn checks(&self, _: &str, _: &str) -> Res<Vec<Value>> { Ok(vec![]) } }
type Files<'a> = &'a [(&'a str, Option<&'a str>)]; // None takes the file away
const WORK: Files = &[("a.txt", Some("ONE\ntwo\nthree\nfour\nfive\nsix\nseven\n")), ("new file.txt", Some("new\n")), ("old.txt", None)];
fn g(d: &Path, a: &[&str]) -> String { git(&d.to_string_lossy(), a).unwrap_or_else(|e| panic!("git {a:?}: {e}")) }
fn put(d: &Path, l: Files) { for (f, s) in l { match s { Some(s) => fs::write(d.join(f), s).unwrap(), None => fs::remove_file(d.join(f)).unwrap() } } }
fn who(d: &Path) { for (k, v) in [("user.name", "Try"), ("user.email", "try@localhost"), ("commit.gpgsign", "false"), ("core.autocrlf", "false")] { g(d, &["config", k, v]); } }

struct Try { d: PathBuf, online: bool, r: Runner, over: Arc<AtomicUsize> }
impl Drop for Try { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.d); } }
impl Try {
    /// A project with one job that waits for a yes. `first` is in the project before the job starts.
    fn new(name: &str, online: bool, first: Files, work: Files) -> Self {
        let d = std::env::temp_dir().join(format!("tokenling-already-{name}-{}", std::process::id())); let _ = fs::remove_dir_all(&d); let (site, root) = (d.join("site"), d.join("root")); fs::create_dir_all(&site).unwrap(); ensure(&root).unwrap(); fs::create_dir_all(root.join("work")).unwrap();
        g(&site, &["init", "-q", "-b", "main"]); who(&site); put(&site, &[("a.txt", Some("one\ntwo\nthree\nfour\nfive\nsix\nseven\n")), ("old.txt", Some("old\n"))]); put(&site, first); g(&site, &["add", "-A"]); g(&site, &["commit", "-q", "-m", "First"]);
        if online { g(&d, &["init", "-q", "--bare", "-b", "main", "online.git"]); g(&site, &["remote", "add", "origin", &d.join("online.git").to_string_lossy()]); g(&site, &["push", "-q", "origin", "main"]); g(&d, &["clone", "-q", "-c", "core.autocrlf=false", "online.git", "other"]); who(&d.join("other")); }
        let over = Arc::new(AtomicUsize::new(0)); let r = Runner::new(&root, Box::new(Nobody), Duration::from_secs(1), || {}); let n = over.clone(); let _ = r.0.over.set(Box::new(move |_| { n.fetch_add(1, SeqCst); }));
        let t = Try { d, online, r, over }; g(&site, &["worktree", "add", "-q", "-b", "tokenling/job1", &t.copy().to_string_lossy(), "HEAD"]); put(&t.copy(), work); let files = t.r.changes(&t.copy().to_string_lossy()).map_err(|e| e.msg).unwrap();
        write_json(&t.task(), &json!({ "id": "job1", "title": "Try", "ask": "Try", "project": "site", "folder": site, "stage": "waiting", "agent": "", "runner": true, "step": "QA passed", "base": g(&site, &["rev-parse", "HEAD"]), "branch": "tokenling/job1", "updated": "1" })).unwrap();
        write_json(&t.card(), &json!({ "id": "job1", "title": "Put live: Try", "kind": "Code", "live": true, "project": "site", "files": files, "updated": "1" })).unwrap(); t
    }
    fn copy(&self) -> PathBuf { self.d.join("root/work/job1") }
    fn task(&self) -> PathBuf { self.d.join("root/tasks/job1.json") }
    fn card(&self) -> PathBuf { self.d.join("root/approvals/waiting/job1.json") }
    fn set(&self, f: &Path, k: &str, v: Value) { let mut o = load(f).unwrap(); o[k] = v; write_json(f, &o).unwrap(); }
    /// Someone else puts this in the main version.
    fn main(&self, l: Files) { let o = self.d.join(if self.online { "other" } else { "site" }); put(&o, l); g(&o, &["add", "-A"]); g(&o, &["commit", "-q", "-m", "Another way"]); if self.online { g(&o, &["push", "-q", "origin", "main"]); } }
    /// The job's copy, index and branch, the project's own folder, and everything online.
    fn git(&self) -> Vec<String> {
        let (c, s) = (self.copy(), self.d.join("site")); let index = |d: &Path| format!("{:?}", fs::read(d.join(g(d, &["rev-parse", "--git-path", "index"]))).unwrap()); let mut l = vec![index(&c), index(&s), g(&c, &["rev-parse", "HEAD"]), g(&c, &["symbolic-ref", "HEAD"]), g(&s, &["for-each-ref", "refs/heads", "refs/tokenling"]), g(&s, &["stash", "list"])];
        let mut f: Vec<_> = fs::read_dir(&c).unwrap().flatten().filter(|e| e.path().is_file()).map(|e| format!("{:?} {:?}", e.file_name(), fs::read(e.path()).unwrap())).collect(); f.sort(); l.extend(f); let o = self.d.join("online.git"); if o.exists() { l.push(g(&o, &["for-each-ref"])); } l
    }
    fn closes(&self) {
        let was = self.git(); self.r.already(); let v = load(&self.task()).unwrap(); assert_eq!(v["stage"], "done"); assert_eq!(v["step"], "This is already in the main version"); assert!(!self.card().exists()); assert!(!self.d.join("root/approvals/answered/job1.json").exists());
        assert_eq!(self.over.load(SeqCst), 1); assert!(self.git() == was, "git changed"); self.r.already(); assert_eq!(self.over.load(SeqCst), 1);
    }
    fn stays(&self) { let all = || (self.git(), fs::read(self.task()).unwrap(), fs::read(self.card()).unwrap()); let was = all(); for _ in 0..2 { self.r.already(); assert!(all() == was, "something changed"); } assert_eq!(self.over.load(SeqCst), 0); }
}

#[test]
fn the_same_work() { let t = Try::new("same", true, &[], WORK); t.stays(); t.main(WORK); t.closes(); }
#[test]
fn with_more_on_top() { let t = Try::new("more", true, &[], WORK); t.main(WORK); t.main(&[("a.txt", Some("ONE\ntwo\nthree\nfour\nfive\nsix\nSEVEN\n")), ("b.txt", Some("more\n"))]); t.closes(); }
#[test]
fn without_a_remote() { let t = Try::new("local", false, &[], WORK); t.stays(); t.main(WORK); t.closes(); }
#[test]
fn the_agents_rules_are_not_work() { let t = Try::new("rules", true, &[], WORK); fs::create_dir_all(t.copy().join(".claude")).unwrap(); fs::write(t.copy().join(".claude/settings.local.json"), "{}").unwrap(); t.main(WORK); t.closes(); }

#[test]
fn half_of_it() { let t = Try::new("half", true, &[], WORK); t.main(&WORK[..1]); t.stays(); t.main(&WORK[1..]); t.closes(); }
#[test]
fn a_conflict() { let t = Try::new("conflict", true, &[], WORK); t.main(&[("a.txt", Some("1\ntwo\nthree\nfour\nfive\nsix\nseven\n")), WORK[1], WORK[2]]); t.stays(); }
#[test]
fn no_internet() { let t = Try::new("offline", true, &[], WORK); t.main(WORK); let (a, b) = (t.d.join("online.git"), t.d.join("away.git")); fs::rename(&a, &b).unwrap(); t.stays(); fs::rename(&b, &a).unwrap(); t.closes(); }
#[test]
fn no_changes() { let t = Try::new("none", true, &[], &[]); t.main(WORK); t.stays(); }
#[test]
fn other_files_than_on_the_card() { let t = Try::new("files", true, &[], WORK); t.main(WORK); fs::write(t.copy().join("late.txt"), "late\n").unwrap(); t.stays(); }
/// These ways of merging say all is well and leave the work out.
#[test]
fn a_merge_that_drops_work() {
    let t = Try::new("ours", true, &[(".gitattributes", Some("a.txt merge=keep\n"))], WORK); g(&t.d.join("site"), &["config", "merge.keep.driver", "true"]); t.main(&[("a.txt", Some("one\ntwo\nthree\nfour\nfive\nsix\nSEVEN\n")), WORK[1], WORK[2]]); t.stays();
    let t = Try::new("union", true, &[(".gitattributes", Some("a.txt merge=union\n"))], &[("a.txt", Some("two\nthree\nfour\nfive\nsix\nseven\n"))]); t.main(&[("a.txt", Some("ONE\ntwo\nthree\nfour\nfive\nsix\nseven\n"))]); t.stays();
}

#[test]
fn answered_or_moved_on() {
    let t = Try::new("moved", true, &[], WORK); t.main(WORK); let done = t.d.join("root/approvals/answered/job1.json"); write_json(&done, &json!({ "id": "job1", "answer": "approve" })).unwrap(); t.stays(); fs::remove_file(done).unwrap();
    for (k, v) in [("sent", json!("abc")), ("moving", json!("abc")), ("stage", json!("working")), ("runner", json!(false))] { let was = load(&t.task()).unwrap(); t.set(&t.task(), k, v); t.stays(); write_json(&t.task(), &was).unwrap(); } t.closes();
}
#[test]
fn closing_the_app() { let t = Try::new("closing", true, &[], WORK); t.main(WORK); t.r.stop_all(); t.stays(); }
#[test]
fn other_cards() {
    let t = Try::new("others", true, &[], WORK); t.main(WORK); let l: Vec<_> = [("undo-job1", "Live"), ("paper-1", "Document"), ("out-1", "Invite"), ("out-2", "Message"), ("idea-1", "Idea")].iter().map(|(id, kind)| { let f = t.card().with_file_name(format!("{id}.json")); write_json(&f, &json!({ "id": id, "kind": kind, "updated": "1" })).unwrap(); let b = fs::read(&f).unwrap(); (f, b) }).collect();
    t.set(&t.card(), "kind", json!("Idea")); t.stays(); t.set(&t.card(), "kind", json!("Code")); t.closes(); for (f, b) in l { assert_eq!(fs::read(f).unwrap(), b); }
}
