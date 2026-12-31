'use strict';
// Everything behind the cards, with no window attached: used by the desktop cards and by your phone.
const { EventEmitter } = require('events'), fs = require('fs'), path = require('path');
const store = require('./store'), P = require('./projects'), { Runner } = require('./runner'), { norm } = require('./orca');

class Core extends EventEmitter {
  constructor(root, orca = null) { super(); this.orca = orca; this.real = root; this.demo = false; this.infos = {}; this.shown = []; this.runner = new Runner(root, () => this.push(), orca); this.last = ''; }
  start() { store.ensure(this.real); this.runner.recover(); this.runner.next(); this.list = this.orca ? [] : P.load(this.real); this.shown = this.list.slice(0, 4); if (this.orca) { this.orca.changed = () => { const was = this.shown.map((p) => p.id).join(); this.sort(); if (was !== this.shown.map((p) => p.id).join()) this.look(); this.push(); }; this.orca.start(); } this.look(); this.timers = [setInterval(() => this.push(), 1500), setInterval(() => this.look(), 45000)]; }
  stop() { (this.timers || []).forEach(clearInterval); if (this.orca) this.orca.stop(); this.runner.stopAll(); if (this.flow) this.flow.stop(); if (this.papers) this.papers.stopAll(); if (this.keepers) this.keepers.stopAll(); }
  root() { return this.demo ? this.demoDir : this.real; }
  setDemo(on, dir) { this.demo = !!on; this.demoDir = dir; this.push(true); }
  async look() { if (this.looking) return; this.looking = true; try { if (!this.orca) { this.list = P.load(this.real); this.shown = this.list.slice(0, 4); } for (const p of this.shown) this.infos[p.id] = await Promise.all(p.folders.map(P.info)); this.push(); } finally { this.looking = false; } }
  // Four cards for the projects used last. A project keeps its place while it stays among them, so cards don't jump around.
  sort() { if (this.orca.up) this.list = this.orca.projects(); const live = new Set(this.orca.agents.filter((a) => a.state !== 'done').map((a) => a.repoId)), top = [...this.list].sort((a, b) => live.has(b.id) - live.has(a.id) || b.at - a.at).slice(0, 4), out = this.shown.slice(0, 4).map((p) => top.find((x) => p && x.id === p.id) || null); for (const p of top) if (!out.includes(p)) { const i = out.indexOf(null); if (i >= 0) out[i] = p; else out.push(p); } this.shown = out.filter(Boolean); }
  state() {
    const s = store.readAll(this.root()), ours = new Set(s.tasks.map((t) => norm(t.dir)).filter(Boolean)), O = !this.demo && this.orca,
      chats = this.demo ? [] : O ? O.agents.filter((a) => !ours.has(norm(a.dir)) && (a.state !== 'done' || a.handle)).map((a) => ({ id: a.id, title: a.title, step: a.step, state: { working: 'working', needs: 'waiting', done: 'idle' }[a.state], at: a.at, repoId: a.repoId, project: a.project, orca: true })) : P.chats().filter((c) => !P.inside(c.cwd, path.join(this.real, 'work')));
    // Claude Code that is busy outside Orca shows up too. Tokenling's own short runs and agents that Orca already lists don't.
    if (O) chats.push(...P.chats().filter((c) => c.state === 'working' && !c.helper && c.cwd && !P.inside(c.cwd, this.real) && ![...ours].some((d) => P.inside(c.cwd, d)) && !O.agents.some((a) => a.state !== 'done' && P.inside(c.cwd, a.dir))));
    const projects = (this.shown || []).map((p) => ({ id: p.id, name: p.name, icon: p.icon, folders: (this.infos[p.id] || p.folders.map((d) => ({ dir: d, name: path.basename(d.replace(/\\/g, '/')) }))).map((f) => ({ ...f, chats: chats.filter((c) => (c.orca ? c.repoId === p.id : P.inside(c.cwd, f.dir))).slice(0, 4) })), tasks: s.tasks.filter((t) => t.project === p.name || t.project === p.id).slice(0, 6) }));
    const owner = (c) => { if (c.orca) return c.project; const p = (this.list || []).find((x) => x.folders.some((d) => P.inside(c.cwd, d))); return p ? p.name : path.basename(String(c.cwd || '').replace(/\\/g, '/')); };
    return { clients: this.demo || !this.flow ? null : this.flow.card(), hearing: this.demo ? [] : [this.meetings, this.papers, this.outbox, this.keepers].flatMap((x) => (x ? x.hearing() : [])), demo: this.demo, root: this.root(), at: Date.now(), ...s, chats: chats.slice(0, 12).map((c) => ({ ...c, project: owner(c) })), projects, needs: O ? O.needs(ours).slice(0, 9).map((a) => ({ id: a.id, title: a.title, project: a.project, text: a.last.slice(-1500), stuck: a.state === 'needs', asleep: a.asleep, at: a.at })) : [], orca: O ? { found: O.up !== null, running: !!O.up } : null, owners: this.demo || !this.channels ? {} : Object.fromEntries((this.list || []).map((p) => [p.name, (this.channels.owner(p) || {}).id]).filter((x) => x[1])) };
  }
  push(force) { const s = this.state(), k = JSON.stringify({ ...s, at: 0 }); if (force || k !== this.last) { this.last = k; this.emit('data', s); } }
  answer(id, choice, note) { try { store.answer(this.root(), id, choice, note); if (!this.demo) { this.runner.answered(id); if (this.meetings) this.meetings.answered(id); if (this.papers) this.papers.answered(id); if (this.outbox) this.outbox.answered(id); if (this.keepers) this.keepers.answered(id); } this.push(true); return { ok: true }; } catch (e) { return { ok: false, error: e.code === 'ENOENT' ? 'This was already answered' : e.message }; } }
  detail(id) { const a = store.readAll(this.root()).approvals.find((x) => x.id === id); return a ? a.more || a.detail || '' : ''; }
  folder(project, dir) { const p = this.list.find((x) => x.id === project); if (!p) throw new Error('No such project'); const d = dir ? p.folders.find((x) => x === dir) : p.folders.find(P.isDir); if (!d || !P.isDir(d)) throw new Error('That folder isn’t there'); return [p, d]; }
  task(project, dir, text) { try { if (this.demo) throw new Error('Leave the demo first'); const [p, d] = this.folder(project, dir); return { ok: true, id: this.runner.create({ project: p.name, folder: d, text }).id }; } catch (e) { return { ok: false, error: e.message }; } }
  // More words about a job that is already under way: a change while it waits for your yes, a message while it is being built.
  async amend(id, text) { if (this.papers && id.startsWith('paper-')) return this.papers.change(id, text); if (this.outbox && id.startsWith('out-')) return this.outbox.change(id, text); const t = this.runner.read(id); if (t.stage === 'waiting') { store.answer(this.real, id, 'change', text); this.runner.answered(id); return true; } const a = t.stage === 'working' && this.orca && t.builder && this.orca.find(t.dir, t.builder); if (!a) return false; await this.orca.say(a, text); this.runner.note(id, text); return true; }
  stopTask(id) { return { ok: this.runner.stop(String(id)) }; }
  carryOn(id) { return { ok: this.runner.carryOn(String(id)) }; }
}
module.exports = { Core };
