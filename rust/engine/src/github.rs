//! Which of your GitHub accounts belongs to a project. Out of the ones signed in to gh, each project gets the one that can push to it, for that one command only.
//! Git’s credential manager is left out of it: once gh is signed in, it is never asked and never opens a window.
//! The account the rest of your computer uses is never changed, and nothing about it is written to a file.
use crate::{agents::find, online::repo, sys::{es, run, Res}};
use serde_json::Value;
use std::{collections::HashMap, process::Command, sync::{LazyLock, Mutex}, time::Duration};

#[derive(Clone)]
pub struct Account { pub name: String, token: String }
static KNOWN: LazyLock<Mutex<HashMap<String, Account>>> = LazyLock::new(Default::default);
/// Git asks this for a name and a password. The token comes from the environment, so it never shows in the list of running programs.
const ANSWER: &str = r#"credential.https://github.com.helper=!f() { if test "$1" = get; then echo username=x-access-token; echo "password=$TOKENLING_GITHUB"; fi; }; f"#;

/// gh, with one of your accounts or with the one it uses by itself.
pub fn gh(args: &[&str], who: Option<&Account>, dir: Option<&str>, secs: u64) -> Res<String> {
    let g = find("gh").ok_or("GitHub’s own program isn’t installed")?; let mut c = Command::new(&g[0]); c.args(&g[1..]).args(args); if let Some(d) = dir { c.current_dir(d); } if let Some(a) = who { c.env("GH_TOKEN", &a.token); }
    let o = run(&mut c, Duration::from_secs(secs)).map_err(es)?; if o.ok { Ok(o.out) } else { Err(o.err) }
}
/// Every account signed in to gh, the active one first. It answers with an error when one of them needs a new sign-in, and still lists the others.
fn accounts() -> Vec<String> {
    let Some(g) = find("gh") else { return vec![] }; let Ok(o) = run(Command::new(&g[0]).args(&g[1..]).args(["auth", "status", "--hostname", "github.com"]), Duration::from_secs(20)) else { return vec![] }; names(&format!("{}\n{}", o.out, o.err))
}
fn names(said: &str) -> Vec<String> {
    static R: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"Logged in to github\.com (?:account|as) ([A-Za-z0-9_-]+)|Active account: (true)").unwrap()); let mut l: Vec<String> = vec![];
    for c in R.captures_iter(said) { if let Some(n) = c.get(1) { if !l.iter().any(|x| x == n.as_str()) { l.push(n.as_str().into()); } } else if let Some(n) = l.pop() { l.insert(0, n); } } l
}
/// The owner's own account is asked first, then the active one, then the rest.
fn order(mut l: Vec<String>, repo: &str) -> Vec<String> { let o = repo.split('/').next().unwrap_or("").to_lowercase(); l.sort_by_key(|n| n.to_lowercase() != o); l }
/// The account for a project on GitHub, or the one you chose yourself with GH_TOKEN. None: none of them can push there.
pub fn account(r: &str) -> Option<Account> {
    if r.is_empty() { return None; } if let Some(token) = ["GH_TOKEN", "GITHUB_TOKEN"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())) { return Some(Account { name: "GH_TOKEN".into(), token }); } if let Some(a) = KNOWN.lock().unwrap().get(r) { return Some(a.clone()); }
    for name in order(accounts(), r) {
        let Ok(t) = gh(&["auth", "token", "--hostname", "github.com", "--user", &name], None, None, 15) else { continue }; let a = Account { name, token: t.trim().into() }; if a.token.is_empty() { continue; }
        let can = gh(&["api", &format!("repos/{r}")], Some(&a), None, 20).ok().and_then(|o| serde_json::from_str::<Value>(&o).ok()).is_some_and(|v| v["permissions"]["push"] == true); if can { KNOWN.lock().unwrap().insert(r.into(), a.clone()); return Some(a); }
    } None
}
/// What git gets for one command that goes online: the first list goes before the command, the second in its environment.
pub fn for_git(url: &str) -> (Vec<String>, Vec<(&'static str, String)>) {
    let r = repo(url); if !url.starts_with("https://") || r.is_empty() { return Default::default(); } let alone = ["-c", "credential.https://github.com.helper="]; let still = ("GIT_TERMINAL_PROMPT", "0".to_string());
    match account(&r) { Some(a) => ([&alone[..], &["-c", ANSWER]].concat().into_iter().map(String::from).collect(), vec![("TOKENLING_GITHUB", a.token), still]), None if accounts().is_empty() => Default::default(), None => (alone.map(String::from).to_vec(), vec![still]) } // without gh, git does it the way it is set up
}
/// GitHub said no to an account that worked before. The next try looks again.
pub fn forget(url: &str) { KNOWN.lock().unwrap().remove(&repo(url)); }
/// GitHub hides a project from an account that may not see it, so "not found" means the same as "not allowed".
pub fn refused(said: &str) -> bool { static R: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)repository not found|repository '[^']*' not found|permission to \S+ denied|authentication failed|could not read username|error: 403").unwrap()); said.contains("github.com") && R.is_match(said) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_accounts() {
        let s = "github.com\n  ✓ Logged in to github.com account one-a (keyring)\n  - Active account: false\n\n  ✓ Logged in to github.com account Two (keyring)\n  - Active account: true\n  X Failed to log in to github.com account three (keyring)\n";
        assert_eq!(names(s), ["Two", "one-a"]); assert_eq!(names("✓ Logged in to github.com as old (oauth_token)"), ["old"]); assert!(names("You are not logged in").is_empty());
        assert_eq!(order(names(s), "ONE-A/thing"), ["one-a", "Two"]); assert_eq!(order(names(s), "team/thing"), ["Two", "one-a"]);
    }
    /// Git really gets the project's own account, whatever helper is set up on this computer.
    #[test]
    fn git_gets_the_right_one() {
        use std::{io::Write, process::Stdio}; KNOWN.lock().unwrap().insert("one-a/thing".into(), Account { name: "one-a".into(), token: "made-up".into() });
        let ask = |url: &str, host: &str| { let (first, env) = for_git(url); let mut p = Command::new("git").args(["-c", "credential.helper=!echo password=other; echo username=other; :"]).args(first).args(["credential", "fill"]).envs(env).envs([("GIT_CONFIG_NOSYSTEM", "1"), ("GIT_CONFIG_GLOBAL", "no-such-file"), ("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap(); p.stdin.take().unwrap().write_all(format!("protocol=https\nhost={host}\n\n").as_bytes()).unwrap(); String::from_utf8(p.wait_with_output().unwrap().stdout).unwrap() };
        let o = ask("https://github.com/one-a/thing.git", "github.com"); assert!(o.contains("username=x-access-token") && o.contains("password=made-up"), "{o}"); assert!(!ask("https://github.com/one-a/thing.git", "example.com").contains("made-up"));
        assert!(for_git("git@github.com:one-a/thing.git").0.is_empty()); forget("https://github.com/one-a/thing"); assert!(!KNOWN.lock().unwrap().contains_key("one-a/thing"));
    }
    /// With your real accounts, and nothing is sent: TOKENLING_TRY=<folder> cargo test -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reaches_a_real_project() {
        use crate::projects::{git, git_raw}; let d = std::env::var("TOKENLING_TRY").unwrap(); let url = git(&d, &["remote", "get-url", "origin"]).unwrap(); let at = std::time::Instant::now(); println!("account: {}", account(&repo(&url)).map_or("the usual one".into(), |a| a.name));
        println!("found in {:?}", at.elapsed()); let l = git_raw(&d, &["ls-remote", "origin", "HEAD"], 60, &[]).map_err(|e| e.all().to_string()).unwrap(); println!("read: {} letters", l.len()); println!("push, dry run: {:?}", git_raw(&d, &["push", "--dry-run", "origin", "HEAD:refs/heads/tokenling/dry-run"], 60, &[]).map_err(|e| e.all().to_string()));
    }
    #[test]
    fn knows_a_refusal() {
        for s in ["remote: Repository not found.\nfatal: repository 'https://github.com/a/b.git/' not found", "remote: Permission to a/b.git denied to c.\nfatal: unable to access 'https://github.com/a/b.git/': The requested URL returned error: 403"] { assert!(refused(s)); }
        for s in ["fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com", "! [rejected] main -> main (fetch first)\nerror: failed to push some refs to 'https://github.com/a/b.git'"] { assert!(!refused(s)); }
    }
}
