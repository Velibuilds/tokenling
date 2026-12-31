'use strict';
// The board: your own to-do list, and what happens when a card is dropped in another column.
// It never approves anything. A drop that sends work out opens the card, and Approve stays a button there.
const fs = require('fs'), path = require('path'), { BUSY } = require('./board');
const text = (s, n = 4000) => String(s || '').trim().slice(0, n), DAY = 864e5;

class Todo {
  constructor(core) { this.core = core; }
  file() { return path.join(this.core.root(), 'todo.json'); }
  // A file that can't be read is never written over.
  read() { let s; try { s = fs.readFileSync(this.file(), 'utf8'); } catch (e) { if (e.code === 'ENOENT') return []; throw e; } let l; try { l = JSON.parse(s.replace(/^\uFEFF/, '')); } catch {} if (!Array.isArray(l)) throw new Error('todo.json can’t be read. Mend it or move it away'); return l.filter((x) => x && typeof x.id === 'string' && typeof x.text === 'string'); }
  save(l) { const f = this.file(); fs.writeFileSync(f + '.new', JSON.stringify(l, null, 2)); fs.renameSync(f + '.new', f); this.core.push(true); }
  view() { try { return { list: this.read().filter((x) => !x.done || Date.now() - Date.parse(x.done) < 14 * DAY) }; } catch (e) { return { list: [], error: e.message }; } }
  // Does one thing. Returns { ok } or { ok: false, error }.
  act(o) { try { const f = Object.hasOwn(DO, String(o && o.do)) && DO[o.do]; if (!f) throw new Error('The board can’t do that'); const r = f.call(this, o); if (typeof r === 'string' && r) throw new Error(r); return { ok: true, ...(r && typeof r === 'object' ? r : {}) }; } catch (e) { return { ok: false, error: String(e.message).slice(0, 200) }; } }
  one(l, id) { const x = l.find((y) => y.id === id); if (!x) throw new Error('That card is gone'); return x; }
  project(name) { if (!name) return ''; if (!(this.core.list || []).some((p) => p.name === name)) throw new Error('No such project'); return name; }
  flow() { if (this.core.demo) throw new Error('Leave the demo first'); if (!this.core.flow) throw new Error('There are no clients here'); return this.core.flow; }
}
const DO = {
  add(o) { const t = text(o.text); if (!t) return 'Say what to do'; const l = this.read(), x = { id: 'todo-' + Date.now().toString(36) + Math.random().toString(36).slice(2, 5), text: t, project: this.project(o.project), at: new Date().toISOString() }; this.save([x, ...l]); return { id: x.id }; },
  edit(o) { const l = this.read(), x = this.one(l, o.id), t = text(o.text); if (!t) return 'Say what to do'; x.text = t; x.project = this.project(o.project); this.save(l); },
  remove(o) { const l = this.read(); this.one(l, o.id); this.save(l.filter((x) => x.id !== o.id)); },
  // before: the card it lands above, or nothing for the end.
  move(o) { const l = this.read(), x = this.one(l, o.id), rest = l.filter((y) => y !== x), i = rest.findIndex((y) => y.id === o.before); delete x.done; rest.splice(i < 0 ? rest.length : i, 0, x); this.save(rest); },
  tick(o) { const l = this.read(), x = this.one(l, o.id); x.done = new Date().toISOString(); this.save(l); },
  // An agent takes it. The card leaves the list only once the job is there.
  start(o) {
    if (this.core.demo) return 'Leave the demo first'; const l = this.read(), x = this.one(l, o.id), p = (this.core.list || []).find((y) => y.name === (o.project || x.project)); if (!p) return 'Pick a project first'; if (p.kind && p.kind !== 'git') return `${p.name} is a plain folder without git, so agents can’t work on it yet`;
    const R = this.core.runner; if (x.was && R.live.has(x.was)) return 'The last try is still stopping. Try again in a moment'; const [, folder] = this.core.folder(p.id, ''), t = R.create({ project: p.name, folder, text: x.text, from: x.from }); if (x.was) try { R.save(R.read(x.was), { again: t.id }); } catch {}
    this.save(l.filter((y) => y !== x)); return { id: t.id };
  },
  // Out of an agent's hands and back on the list, with the same words.
  back(o) {
    if (this.core.demo) return 'Leave the demo first'; const R = this.core.runner, t = R.read(String(o.id)); if (!t.runner || !(BUSY.includes(t.stage) || (t.stage === 'stopped' && !t.again))) return 'It isn’t being worked on any more'; const l = this.read(); if (l.some((x) => x.was === t.id)) return 'It is on the list already';
    if (t.stage !== 'stopped' && !R.stop(t.id)) return 'It couldn’t be stopped. Try again in a moment'; if (t.stage === 'stopped' && t.cut) R.save(t, { cut: false }); this.save([{ id: 'todo-' + Date.now().toString(36), text: [t.ask, ...(t.notes || [])].join('\n').slice(0, 4000), project: t.project, at: new Date().toISOString(), was: t.id, ...(t.from ? { from: t.from } : {}) }, ...l]);
  },
  accepted(o) { return this.flow().accepted({ client: o.client, project: o.project, number: o.number }); },
  finished(o) { return this.flow().finished({ client: o.client, project: o.project }); },
  paid(o) { return this.flow().paid({ client: o.client, invoice: o.invoice, method: o.method }); },
};
module.exports = { Todo };
