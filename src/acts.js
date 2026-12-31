'use strict';
// What Claude may do when you talk to it: start, change or stop a job, and open or close a widget.
// There is no way to approve anything from here. That takes your press on the widget.
const path = require('path'), { BUSY } = require('./board');
const WHAT = { board: 'wall', pipeline: 'pipe', yes: 'yes', channels: 'chan', clients: 'clients', usage: 'stats', music: 'music', decisions: 'notes', phone: 'phone' };
const flat = (s, n) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, n), same = (a, b) => String(a).trim().toLowerCase() === String(b).trim().toLowerCase();

class Acts {
  // show(key) and close(key) open and close a widget.
  constructor({ core, show, close, open = () => [], channels = () => null, folder = () => {} }) { Object.assign(this, { core, show, close, open, channels, folder }); }
  jobs(s) { return s.tasks.filter((t) => t.runner && (BUSY.includes(t.stage) || t.stage === 'waiting' || Date.now() - Date.parse(t.updated) < 432e5)).slice(0, 10); }
  // What Claude is told about right now, with every message. A channel hears about its own part only.
  about(ch) {
    const C = this.channels(), part = ch && C && ch !== C.main ? ch : null, all = this.core.list || [], l = part ? all.filter((p) => C.owner(p) === part) : all, ours = new Set(l.map((p) => p.name)), mine = (x) => !part || ours.has(x.project), s = this.core.state(), or = (a, none) => (a.length ? a.join('\n') : none);
    const now = new Date(), O = this.core.outbox;
    return `Now: ${now.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' })}, ${now.toTimeString().slice(0, 5)}
${part ? `Your folder: ${path.dirname(part.ask.file('x'))}\n` : ''}Projects (name | folder):\n${or(l.map((x) => `${x.name} | ${x.folders[0]}${x.kind && x.kind !== 'git' ? ' | plain folder, agents can’t work here' : ''}`), this.core.orca ? 'none, Orca is closed' : 'none yet, you can make one, or they can add a folder in the right-click menu')}
${this.core.old ? this.core.old() + '\n' : ''}Jobs (id | project | state | asked for | result):\n${or(this.jobs(s).filter(mine).map((t) => `${t.id} | ${t.project} | ${t.stage === 'waiting' ? 'finished, waiting for Approve on Your yes' : t.stage + ', ' + flat(t.step, 120)} | ${flat(t.ask, 200)} | ${flat(t.summary, 300)}`), 'none')}
Documents: ${this.core.papers && this.core.papers.kinds().join(', ') || 'none, there is no documents folder'}
Documents waiting on Your yes (id | what | still needs):\n${or(this.core.papers ? this.core.papers.waiting().slice(0, 8).map((p) => `${p.id} | ${p.kind}: ${flat(p.name, 90)} | ${(p.needs || []).join(', ') || 'nothing'}`) : [], 'none')}
Invites and messages waiting on Your yes (id | what | still needs):\n${or(O ? O.waiting().slice(0, 8).map((p) => `${p.id} | ${O.label(p)} | ${(p.needs || []).join(', ') || 'nothing'}`) : [], 'none')}
${this.core.flow ? `Clients (client | from | project | stage | next | open):\n${or(this.core.flow.lines((x) => !part || (part.brands || []).includes(x.business) || ours.has(x.code)), 'none yet')}\n` : ''}People: ${O && Object.values(O.people()).slice(0, 60).map((p) => `${p.name} (${[p.email && 'email', p.phone && 'WhatsApp'].filter(Boolean).join(', ')})`).join(', ') || 'none saved yet'}
${this.core.keepers ? `Project health, from the Caretaker (project | state | when | note):\n${or(this.core.keepers.notes().filter(mine).slice(0, 12).map((h) => `${h.project} | ${h.health} | ${new Date(h.at).toLocaleDateString('en-GB')} | ${flat(h.note, 200)}`), 'nothing checked yet')}
Ideas waiting on Your yes:\n${or(s.approvals.filter((a) => a.idea && mine(a)).map((a) => `${a.project}: ${a.title}`), 'none')}\n` : ''}Calendars: ${O && Object.keys(O.calendars()).join(', ') || 'none connected, an invite opens in their own calendar app'}
Other agents waiting for the person:\n${or((s.needs || []).filter(mine).map((n) => `${n.project}: ${n.title}: ${flat(n.text.slice(-300), 300)}`), 'none')}
Other busy agents:\n${or((s.chats || []).filter((c) => c.state === 'working' && mine(c)).map((c) => `${c.project}: ${c.title}: ${flat(c.step, 100)}`), 'none')}
Open widgets: ${this.open().join(', ') || 'none'}`;
  }
  project(name) { const l = this.core.list || [], n = l.filter((p) => same(p.name, name)), f = n.length ? n : l.filter((p) => same(path.basename(p.folders[0].replace(/\\/g, '/')), name) || same(p.folders[0], name)); return f; }
  // Does one thing. Returns '' when it worked, or a sentence that says why not.
  async act(o, said = '', ch = null) {
    try {
      const C = this.channels(); if (o.do === 'tell') return !C ? 'I can’t do that here.' : ch && ch !== C.main ? 'Only the main Claude can pass things on.' : C.tell(o.channel, o.text);
      if (o.do === 'project') { const r = await this.core.create(o.name, String(o.in || '').trim()); return r.ok ? '' : r.error + '.'; }
      if (o.do === 'channel') { if (!C) return 'I can’t do that here.'; C.make(o.name); return ''; }
      if (o.do === 'paper') { if (!this.core.papers) return 'I can’t make documents here.'; if (!String(o.about || '').trim()) return 'Say what it is about.'; this.core.papers.create({ kind: String(o.kind), about: o.about + (said ? '\n\nIn their own words: ' + said : ''), brand: ch && (ch.brands || []).length === 1 ? ch.brands[0] : '' }); return ''; }
      const F = this.core.flow; if (['accepted', 'paid', 'finished', 'client', 'folder'].includes(o.do)) { if (!F) return 'I can’t do that here.'; if (o.do === 'folder') { this.folder(F.where(o)); return ''; } if (!flat(o.client, 80)) return 'Say which client.'; return o.do === 'client' ? F.about(o, said) : F[o.do](o, said); }
      if (o.do === 'check' || o.do === 'improve') { const K = this.core.keepers; if (!K) return 'I can’t do that here.'; let n = ''; if (o.do === 'check' && o.project) { const f = this.project(o.project); if (f.length !== 1) return f.length ? `There is more than one ${f[0].name}.` : `I couldn’t find a project called ${flat(o.project, 60)}.`; n = f[0].name; } K.run(o.do === 'check' ? 'caretaker' : 'improver', n); return ''; }
      if (o.do === 'invite' || o.do === 'message') { if (!this.core.outbox) return 'I can’t do that here.'; this.core.outbox.create(o.do, o, said); return ''; }
      if (o.do === 'change' && String(o.job).startsWith('out-')) { if (!String(o.text || '').trim()) return 'Say what to change.'; return (await this.core.amend(String(o.job), said ? `${said} (${String(o.text).trim()})` : String(o.text).trim())) ? '' : 'That isn’t waiting any more.'; }
      if (o.do === 'change' && String(o.job).startsWith('paper-')) { if (!String(o.text || '').trim()) return 'Say what to change.'; return (await this.core.amend(String(o.job), String(o.text).trim())) ? '' : 'That document isn’t waiting any more.'; }
      if (o.do === 'work') {
        const f = this.project(o.project || ''); if (!f.length) return `I couldn’t find a project called ${flat(o.project, 60) || 'that'}.`; if (f.length > 1) return `There is more than one ${f[0].name}. Say the folder name.`;
        if (f[0].kind && f[0].kind !== 'git') return `${f[0].name} is a plain folder without git, so agents can’t work on it yet.`; const r = this.core.task(f[0].id, '', String(o.task || '')); return r.ok ? '' : r.error + '.';
      }
      if (o.do === 'change' || o.do === 'stop') {
        const t = this.core.state().tasks.find((x) => x.runner && x.id === o.job); if (!t) return 'I couldn’t find that job.';
        if (o.do === 'stop') return BUSY.includes(t.stage) ? (this.core.stopTask(t.id).ok ? '' : 'I couldn’t stop it.') : t.stage === 'waiting' ? 'It’s already built. Press No on Your yes to drop it.' : 'It’s already over.';
        if (!String(o.text || '').trim()) return 'Say what to change.'; if (['done', 'stopped'].includes(t.stage)) return 'That job is over. Ask for it as new work.';
        return (await this.core.amend(t.id, String(o.text).trim())) ? '' : 'It’s not at a point where it can take changes. Say it again in a moment.';
      }
      if (o.do === 'show') { if (!Object.hasOwn(WHAT, o.what)) return 'I don’t have that widget.'; this.show(WHAT[o.what]); return ''; }
      if (o.do === 'close') { if (o.what === 'all') this.close('all'); else if (Object.hasOwn(WHAT, o.what)) this.close(WHAT[o.what]); else return 'I don’t have that widget.'; return ''; }
      return 'I can’t do that from here.';
    } catch (e) { return flat(e.message, 160); }
  }
}
module.exports = { Acts, WHAT };
