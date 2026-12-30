'use strict';
// Everything behind the cards, with no window attached: used by the desktop cards and by your phone.
const { EventEmitter } = require('events'), fs = require('fs'), path = require('path');
const store = require('./store'), P = require('./projects'), { Runner, LOOK } = require('./runner');

class Core extends EventEmitter {
  constructor(root, demoFrom) { super(); this.real = root; this.demoFrom = demoFrom; this.demo = false; this.infos = {}; this.orca = null; this.talks = new Map(); this.runner = new Runner(root, () => this.push()); this.last = ''; }
  start() { store.ensure(this.real); this.runner.recover(); this.runner.next(); this.list = P.load(this.real); this.look(); this.timers = [setInterval(() => this.push(), 1500), setInterval(() => this.look(), 45000)]; }
  stop() { (this.timers || []).forEach(clearInterval); this.runner.stopAll(); }
  root() { return this.demo ? this.demoDir : this.real; }
  setDemo(on, dir) { this.demo = !!on; this.demoDir = dir; this.push(true); }
  async look() { if (this.looking) return; this.looking = true; try { this.list = P.load(this.real); for (const p of this.list) this.infos[p.id] = await Promise.all(p.folders.map(P.info)); this.push(); } finally { this.looking = false; } }
  state() {
    const s = store.readAll(this.root()), chats = this.demo ? [] : P.chats().filter((c) => !P.inside(c.cwd, path.join(this.real, 'work')));
    const projects = (this.list || []).map((p) => ({ id: p.id, name: p.name, icon: p.icon, folders: (this.infos[p.id] || p.folders.map((d) => ({ dir: d, name: path.basename(d.replace(/\\/g, '/')) }))).map((f) => ({ ...f, chats: chats.filter((c) => P.inside(c.cwd, f.dir)).slice(0, 4) })), tasks: s.tasks.filter((t) => t.project === p.name || t.project === p.id).slice(0, 6) }));
    const owner = (c) => { const p = projects.find((x) => x.folders.some((f) => P.inside(c.cwd, f.dir))); return p ? p.name : path.basename(String(c.cwd || '').replace(/\\/g, '/')); };
    return { demo: this.demo, root: this.root(), at: Date.now(), ...s, chats: chats.slice(0, 12).map((c) => ({ ...c, project: owner(c) })), projects, orca: this.orca };
  }
  push(force) { const s = this.state(), k = JSON.stringify({ ...s, at: 0 }); if (force || k !== this.last) { this.last = k; this.emit('data', s); } }
  answer(id, choice, note) { try { store.answer(this.root(), id, choice, note); if (!this.demo) this.runner.answered(id); this.push(true); return { ok: true }; } catch (e) { return { ok: false, error: e.code === 'ENOENT' ? 'This was already answered' : e.message }; } }
  detail(id) { const a = store.readAll(this.root()).approvals.find((x) => x.id === id); return a ? a.more || a.detail || '' : ''; }
  folder(project, dir) { const p = this.list.find((x) => x.id === project); if (!p) throw new Error('No such project'); const d = dir ? p.folders.find((x) => x === dir) : p.folders.find(P.isDir); if (!d || !P.isDir(d)) throw new Error('That folder isn’t there'); return [p, d]; }
  task(project, dir, text) { try { if (this.demo) throw new Error('Leave the demo first'); const [p, d] = this.folder(project, dir); return { ok: true, id: this.runner.create({ project: p.name, folder: d, text }).id }; } catch (e) { return { ok: false, error: e.message }; } }
  stopTask(id) { return { ok: this.runner.stop(String(id)) }; }
  // Talking: Claude can read the project and suggest a task, but can't change anything. Starting it takes your tap.
  async talk(who, project, text) {
    text = String(text || '').trim().slice(0, 4000); if (!text) return { ok: false, error: 'I didn’t hear anything' };
    try {
      const [p, d] = this.folder(project), key = who + '/' + project, t = this.talks.get(key) || {}; if (t.busy) return { ok: false, error: 'Still answering the last one' }; t.busy = true; this.talks.set(key, t);
      const s = this.state(), brief = `Tasks now: ${s.tasks.slice(0, 8).map((x) => `${x.title} (${x.project}, ${x.stage})`).join('; ') || 'none'}. Waiting for a yes: ${s.approvals.map((x) => x.title).join('; ') || 'nothing'}.`;
      const rule = `You are on a voice call. The person hears your answer read aloud, so reply in their language in one to four short spoken sentences, with no lists, code or markdown. You are looking at the project ${p.name}; you can read it but not change it. If they ask for work to be done, say in one sentence what you would hand to an agent and end with a separate last line "TASK: " followed by a clear, complete task description. They then confirm with a tap. Never say the work has started.\n\n${brief}`;
      try { const r = await this.runner.claude(null, t, d, 'dontAsk', LOOK, 15, `${rule}\n\nThey said: ${text}`, t.session); t.session = r.session; const m = r.text.match(/^\s*TASK:\s*([\s\S]+)$/m); return { ok: true, text: r.text.replace(/^\s*TASK:[\s\S]*$/m, '').trim(), task: m ? m[1].trim() : '' }; } finally { t.busy = false; }
    } catch (e) { return { ok: false, error: e.message.slice(0, 200) }; }
  }
  endTalk(who) { for (const [k, t] of this.talks) if (k.startsWith(who + '/')) { if (t.child) t.child.kill(); this.talks.delete(k); } return { ok: true }; }
}
module.exports = { Core };
