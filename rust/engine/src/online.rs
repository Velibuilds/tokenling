//! What GitHub knows about a project: where it is live, and whether its online build went well. It only reads, with your own GitHub sign-in (gh).
use crate::{agents::find, store::text, sys::{es, run, Res}};
use serde_json::{json, Value};
use std::{process::Command, sync::LazyLock, time::Duration};

pub trait Online: Send + Sync { fn site(&self, repo: &str) -> String; fn checks(&self, repo: &str, sha: &str) -> Res<Vec<Value>>; fn repo(&self, url: &str) -> String { repo(url) } }
pub struct Github;
pub fn repo(url: &str) -> String { static R: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"github\.com[:/]([^/]+/[^/]+?)(\.git)?/?$").unwrap()); R.captures(url).map(|m| m[1].to_string()).unwrap_or_default() }
fn api(at: &str, secs: u64) -> Res<Value> { let g = find("gh").ok_or("GitHub’s own program isn’t installed")?; let o = run(Command::new(&g[0]).args(&g[1..]).args(["api", at]), Duration::from_secs(secs)).map_err(es)?; if !o.ok { return Err(o.err); } serde_json::from_str(&o.out).map_err(es) }
impl Online for Github {
    fn site(&self, r: &str) -> String { let h = api(&format!("repos/{r}"), 8).map(|x| text(&x, "homepage").to_string()).unwrap_or_default(); let l = h.to_lowercase(); if l.starts_with("https://") || l.starts_with("http://") { h } else { String::new() } }
    /// Every check on one commit: {name, state: busy, good or bad, link}. Vercel and others report here too.
    fn checks(&self, r: &str, sha: &str) -> Res<Vec<Value>> {
        let (a, b) = std::thread::scope(|s| { let a = s.spawn(|| api(&format!("repos/{r}/commits/{sha}/check-runs?per_page=100"), 20)); (a.join().unwrap_or_else(|_| Err("stopped".into())), api(&format!("repos/{r}/commits/{sha}/status"), 20)) }); let (a, b) = (a?, b?); let l = |v: &Value| v.as_array().cloned().unwrap_or_default();
        Ok(l(&a["check_runs"]).iter().map(|c| json!({ "name": c["name"], "state": if c["status"] != "completed" { "busy" } else if ["failure", "timed_out", "startup_failure"].contains(&text(c, "conclusion")) { "bad" } else { "good" }, "link": text(c, "html_url") }))
            .chain(l(&b["statuses"]).iter().map(|c| json!({ "name": c["context"], "state": match text(c, "state") { "pending" => "busy", "success" => "good", _ => "bad" }, "link": text(c, "target_url") }))).collect())
    }
}
