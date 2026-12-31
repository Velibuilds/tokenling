'use strict';
// What GitHub knows about a project: where it is live, and whether its online build went well. It only reads, with your own GitHub sign-in (gh).
const cp = require('child_process'), agents = require('./agents');
const repo = (url) => { const m = /github\.com[:/]([^/]+\/[^/]+?)(\.git)?\/?$/.exec(String(url || '')); return m ? m[1] : ''; };
const api = (at) => new Promise((ok, no) => { const g = agents.find('gh'); if (!g) return no(new Error('GitHub’s own program isn’t installed')); cp.execFile(g[0], [...g.slice(1), 'api', at], { timeout: 20000, windowsHide: true, maxBuffer: 1 << 24 }, (e, out) => { try { return e ? no(e) : ok(JSON.parse(out)); } catch (x) { return no(x); } }); });
const site = (r) => api('repos/' + r).then((x) => (/^https?:\/\/[\w.-]+/i.test(x.homepage || '') ? x.homepage : ''), () => '');
// Every check on one commit: {name, state: 'busy' | 'good' | 'bad', link}. Vercel and others report here too.
async function checks(r, sha) {
  const [a, b] = await Promise.all([api(`repos/${r}/commits/${sha}/check-runs?per_page=100`), api(`repos/${r}/commits/${sha}/status`)]), BAD = ['failure', 'timed_out', 'startup_failure'];
  return [...(a.check_runs || []).map((c) => ({ name: c.name, state: c.status !== 'completed' ? 'busy' : BAD.includes(c.conclusion) ? 'bad' : 'good', link: c.html_url || '' })), ...(b.statuses || []).map((c) => ({ name: c.context, state: c.state === 'pending' ? 'busy' : c.state === 'success' ? 'good' : 'bad', link: c.target_url || '' }))];
}
module.exports = { repo, site, checks };
