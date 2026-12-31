'use strict';
// Orca runs the agents. This reads what they are doing and starts work, through Orca's own command.
const { execFile } = require('child_process'), fs = require('fs'), path = require('path');
const zz = (ms) => new Promise((r) => setTimeout(r, ms)), norm = (p) => String(p || '').replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase();
const first = (l) => l.find((p) => p && fs.existsSync(p)) || '', flat = (s) => String(s || '').replace(/\s+/g, ' ').trim();
const DIRS = [path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Orca'), 'C:\\Program Files\\Orca'], MAC = process.platform === 'darwin', APPS = ['/Applications/Orca.app', path.join(require('os').homedir(), 'Applications', 'Orca.app')];
// What an agent may never do, even with permission prompts off: commit, push, publish, or use connectors such as email.
const { NEVER } = require('./runner'), RULES = '.claude/settings.local.json';
const DENY = [...new Set([...NEVER, 'mcp__*', ...['git commit', 'git push', 'git * commit', 'git * push', 'gh', 'vercel', 'npx vercel', 'npm publish'].flatMap((c) => ['Bash', 'PowerShell'].flatMap((t) => [`${t}(${c})`, `${t}(${c} *)`]))])];

class Orca {
  constructor(changed = () => {}, run) { this.changed = changed; if (run) this.run = run; this.up = null; this.repos = []; this.trees = []; this.agents = []; this.away = new Map(); }
  exe() { return first(MAC ? APPS : DIRS.map((d) => path.join(d, 'Orca.exe'))); }
  front() { const e = this.exe(); if (e) execFile(MAC ? 'open' : e, MAC ? [e] : [], () => {}); return e; }
  cli() { return process.env.TOKENLING_ORCA || first(MAC ? APPS.map((a) => path.join(a, 'Contents', 'Resources', 'bin', 'orca')) : DIRS.map((d) => path.join(d, 'resources', 'bin', 'orca.exe'))); }
  // Arguments go straight to the program, never through a shell, so typed text can't be run as a command.
  run(args, ms = 60000) { const e = this.cli(); if (!e) return Promise.reject(new Error('Orca isn’t installed')); return new Promise((ok, no) => execFile(e, [...args, '--json'], { timeout: ms, windowsHide: true, maxBuffer: 1 << 26 }, (err, out) => { let j; try { j = JSON.parse(String(out).slice(String(out).indexOf('{'))); } catch {} if (j && j.ok) ok(j.result || {}); else no(new Error((j && j.error && j.error.message) || (err && err.message) || 'Orca didn’t answer')); })); }
  start() { this.look(); this.timer = setInterval(() => this.look(), 2500); }
  stop() { clearInterval(this.timer); }
  async look() {
    if (this.looking) return this.looking; this.looking = this.read().finally(() => { this.looking = null; }); return this.looking;
  }
  async read() {
    try { const w = await this.run(['worktree', 'ps'], 15000); if (!this.repos.length || Date.now() - (this.reposAt || 0) > 30000) { this.repos = (await this.run(['repo', 'list'], 15000)).repos || []; this.reposAt = Date.now(); }
      this.trees = w.worktrees || []; this.agents = this.trees.flatMap((t) => (t.agents || []).filter((a) => !a.parentPaneKey).map((a) => this.agent(t, a))).sort((a, b) => b.at - a.at); this.up = true;
    } catch { this.up = this.cli() ? false : null; this.agents = []; } this.changed();
  }
  agent(t, a) {
    const act = a.activity || {}, last = String(a.lastAssistantMessage || ''), asleep = !a.address && !a.hasLivePty, state = (!asleep && { working: 'working', blocked: 'needs', waiting: 'needs' }[a.state]) || 'done'; // Orca can keep calling an agent busy long after its tab closed
    return { id: a.orcaSessionId || a.paneKey, handle: /^term_/.test(a.address || '') ? a.address : '', chat: /^orca_session_id:/.test(a.address || '') ? a.address : '', tree: t.worktreeId, dir: t.path, project: t.repo || t.displayName, repoId: t.repoId, state, asleep, changedAt: a.stateStartedAt || 0, at: a.updatedAt || 0, unread: !!act.unread, last,
      title: flat(act.title || a.conversationName || a.prompt || a.agentType).slice(0, 90), step: state === 'working' ? flat(a.toolName ? `${a.toolName} ${a.toolInput || ''}` : last || 'Thinking').slice(0, 140) : flat(last).slice(0, 140) };
  }
  // Newest work first. Orca hides some projects from its own list; they stay hidden here too.
  projects() { const at = new Map(); for (const t of this.trees) at.set(t.repoId, Math.max(at.get(t.repoId) || 0, t.lastActivityAt || 0)); return this.repos.filter((r) => !r.hidden && !r.isHidden).map((r) => ({ id: r.id, name: r.displayName, icon: '', kind: r.kind, folders: [path.normalize(r.path)], at: at.get(r.id) || 0 })).sort((a, b) => b.at - a.at); }
  repo(dir) { return this.repos.find((r) => norm(r.path) === norm(dir)); }
  // Agents that need a person: stopped at a question, or finished with one in the last three days and not opened yet.
  needs(ours = new Set()) { return this.agents.filter((a) => !ours.has(norm(a.dir)) && this.away.get(a.id) !== a.changedAt && (a.state === 'needs' || (a.state === 'done' && a.unread && Date.now() - a.at < 3 * 864e5 && /\?\s*$/.test(a.last.trim())))); }
  later(id) { const a = this.agents.find((x) => x.id === id); if (a) this.away.set(id, a.changedAt); this.changed(); }
  async ready() { await this.look(); if (this.up) return; if (!this.front()) throw new Error('Orca isn’t installed'); for (let i = 0; i < 40 && !this.up; i++) { await zz(1000); await this.look(); } if (!this.up) throw new Error('Orca didn’t open'); await zz(1500); }
  async open(id) { const a = this.agents.find((x) => x.id === id); if (a) await this.run(['worktree', 'activate', '--worktree', 'id:' + a.tree]).catch(() => {}); this.front(); }

  // Each job gets its own copy and branch. The rule file is there before the agent starts, and Claude keeps to it even when Orca skips permissions.
  async copy(folder, name) {
    const r = this.repo(folder); if (!r) throw new Error('That project isn’t in Orca'); if (r.kind !== 'git') throw new Error('Orca has this as a plain folder, not a git project');
    const w = (await this.run(['worktree', 'create', '--repo', 'id:' + r.id, '--name', name, '--no-parent'], 180000)).worktree; const dir = path.normalize(w.path), f = path.join(dir, RULES);
    let had = {}; try { had = JSON.parse(fs.readFileSync(f, 'utf8')); } catch {} const p = had.permissions || {}; fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, JSON.stringify({ ...had, permissions: { ...p, deny: [...new Set([...(p.deny || []), ...DENY])] } }, null, 2));
    return { dir, branch: String(w.branch).replace(/^refs\/heads\//, ''), tree: w.id };
  }
  async launch(dir, prompt) { const r = await this.run(['agent', 'launch', '--agent', 'claude', '--worktree', 'path:' + dir.replace(/\\/g, '/'), '--prompt', prompt], 90000), o = r.outcome || {}; return { pane: o.paneKey || '', handle: o.handle || '', session: o.orcaSessionId || o.sessionId || '', since: Date.now() - 1500 }; }
  find(dir, who) { const t = this.trees.find((x) => norm(x.path) === norm(dir)); if (!t) return null; const l = (t.agents || []).filter((a) => !a.parentPaneKey), a = l.find((x) => (who.handle && x.address === who.handle) || (who.pane && x.paneKey === who.pane) || (who.session && x.orcaSessionId === who.session)); return a ? this.agent(t, a) : null; }
  async say(a, text) { if (a.chat) await this.run(['agent', 'send', a.chat, text]); else if (a.handle) await this.run(['terminal', 'send', '--terminal', a.handle, '--text', text, '--enter']); else throw new Error('That agent is asleep. Open it in Orca'); }
  async reply(id, text) { const a = this.agents.find((x) => x.id === id); if (!a) throw new Error('That agent is gone'); text = String(text || '').trim().slice(0, 4000); if (!text) throw new Error('Type an answer first'); if (a.state === 'needs' && a.handle) throw new Error('It shows a choice. Open it in Orca'); await this.say(a, text); this.later(id); }
  // Follows one turn to its end. A turn counts as finished only if it ended after we asked.
  async follow(dir, who, job, on) {
    let gone = 0; const till = Date.now() + 90 * 6e4;
    for (;;) {
      if (job.stop) { await this.halt(dir, who); throw new Error('stopped'); } if (Date.now() > till) throw new Error('It took too long. It is still open in Orca');
      await this.look(); const a = this.find(dir, who);
      if (!a) { if (++gone > 25) throw new Error(this.up ? 'Its tab was closed in Orca' : 'Orca was closed'); } else { gone = 0; if (a.state === 'done' && a.last && a.changedAt > who.since) return a.last; on(a.state === 'needs' ? 'Needs you in Orca' : a.step || 'Starting'); }
      await zz(1200);
    }
  }
  async halt(dir, who) { const a = this.find(dir, who); if (a && a.handle) await this.run(['terminal', 'close', '--terminal', a.handle]).catch(() => {}); }
  remove(dir) { return this.run(['worktree', 'rm', '--worktree', 'path:' + dir.replace(/\\/g, '/')], 60000).catch(() => {}); }
}
module.exports = { Orca, DENY, norm };
