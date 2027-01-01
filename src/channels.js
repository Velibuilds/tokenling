'use strict';
// One Claude you talk to, and channels behind it: a Claude for each part of your work, with its own chat, notes and projects.
// Everything is kept in your own folder: channels\<id>\channel.json, memory.md, chat.json and said.jsonl.
const fs = require('fs'), path = require('path'), { Ask, MAIN, PART } = require('./ask');
const bare = (s) => String(s || '').toLowerCase().normalize('NFKC').replace(/[^\p{L}\p{N}]+/gu, ''), readJson = (f, none) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return none; } };
const at = (p) => path.resolve(String(p)).replace(/\\/g, '/').toLowerCase(), inside = (d, f) => at(d) === at(f) || at(d).startsWith(at(f) + '/');
const MAINID = 'claude', flat = (s) => String(s || '').replace(/\*\*([^*\n]+)\*\*/g, '$1').replace(/`([^`\n]+)`/g, '$1'); // the small cards show plain words

class Channels {
  // about(channel) and act(o, said, channel) come from Acts. news(channel, text): a channel answered something that was passed on to it.
  constructor({ root, runner, about, act, changed = () => {}, news = () => {} }) { Object.assign(this, { root, runner, about, act, changed, onNews: news }); this.all = new Map(); this.fresh = new Set(); this.main = this.open({ id: MAINID, name: 'Everything' }, MAIN); this.look(); }
  dir(...a) { return path.join(this.root, 'channels', ...a); }
  open(c, who) { const ch = { ...c, ask: new Ask({ runner: this.runner, home: this.dir(c.id), who, changed: this.changed, about: () => this.words(ch), act: (o, said) => this.act(o, said, ch) }) }; this.all.set(c.id, ch); return ch; }
  look() { let l = []; try { l = fs.readdirSync(this.dir()); } catch {} for (const id of l) { const c = id !== MAINID && /^[a-z0-9][a-z0-9-]{0,40}$/.test(id) && readJson(this.dir(id, 'channel.json')); if (c && c.name && !this.all.has(id)) this.open({ order: 99, folders: [], ...c, id, name: String(c.name).slice(0, 40) }, PART(c.name)); } }
  parts() { return [...this.all.values()].filter((c) => c !== this.main).sort((a, b) => a.order - b.order || a.name.localeCompare(b.name)); }
  find(name) { const n = bare(name); return n ? this.parts().find((c) => c.id === name || bare(c.name) === n) : null; }
  // Which part of the work a project belongs to: by its folder, or by the same name.
  owner(p) { return this.parts().find((c) => (c.folders || []).some((f) => (p.folders || []).some((d) => inside(d, f)))) || this.parts().find((c) => bare(c.name) === bare(p.name)) || null; }
  make(name) { name = String(name || '').replace(/\s+/g, ' ').trim().slice(0, 40); const id = name.toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '') || 'channel-' + Date.now().toString(36); if (!bare(name)) throw new Error('A channel needs a name'); if (this.find(name) || this.all.has(id)) throw new Error('There is already a channel with that name'); fs.mkdirSync(this.dir(id), { recursive: true }); fs.writeFileSync(this.dir(id, 'channel.json'), JSON.stringify({ name, order: this.parts().length + 1, folders: [] }, null, 2)); this.look(); this.changed(); return this.all.get(id); }
  // News waits on disk until the main Claude has heard it.
  news() { return readJson(this.dir(MAINID, 'news.json'), []); }
  setNews(l) { fs.writeFileSync(this.dir(MAINID, 'news.json'), JSON.stringify(l.slice(-12))); }
  words(ch) {
    const base = this.about(ch); if (ch !== this.main) return base; const l = this.news(), p = this.parts();
    return `Channels:\n${p.map((c) => `${c.name}${c.ask.busy ? ', busy with: ' + c.ask.now.q.slice(0, 120) : ''}`).join('\n') || 'none yet. They can ask you for one'}\nNews:\n${l.map((x) => `${x.name} answered “${x.q.slice(0, 160)}”: ${x.text.slice(0, 900)}`).join('\n') || 'none'}\n${base}`;
  }
  // Something you typed or said, to the main Claude or straight to a channel.
  async ask(q, { spoken = false, to = MAINID, files } = {}) { const c = this.all.get(to); if (!c) return false; this.fresh.delete(to); const had = c === this.main ? this.news().length : 0, n = await c.ask.ask(q, { spoken, files }); if (had && n && !n.error) this.setNews(this.news().slice(had)); this.changed(); return n; }
  // The main Claude passes something on. The answer comes back as news, and is never a reason to start work by itself.
  tell(name, text) { const c = this.find(name); if (!c) return `There is no channel called ${String(name || '').slice(0, 40) || 'that'}.`; if (!String(text || '').trim()) return 'Say what to ask.'; c.ask.ask(text, { from: 'Everything' }).then((n) => { if (!n || n.error === 'You stopped it') return; const said = n.error ? 'It went wrong: ' + n.error : n.text; this.setNews([...this.news(), { name: c.name, q: n.q, text: said, at: Date.now() }]); this.fresh.add(c.id); this.changed(); this.onNews(c, said); }); return ''; }
  // You looked at it, or wrote there yourself.
  seen(id) { if (this.fresh.delete(id)) this.changed(); }
  stopAll() { for (const c of this.all.values()) c.ask.stop(true); }
  get busy() { return [...this.all.values()].some((c) => c.ask.busy); }
  // Without what was said before New chat.
  latest(c, n) { const { since } = c.ask.kept(); return c.ask.said(n).filter((x) => !(x.at <= since)); }
  // The end of a chat in the shape of a Claude Code chat, to suggest what to write next. Calls and answers that broke off suggest nothing.
  turns(id) { const c = this.all.get(id); return c && { turns: this.latest(c, 4).map((x) => ({ at: x.at, text: x.q, parts: x.talk || x.error ? [] : [{ say: x.text }] })) }; }
  // For the cards: who is there, who is busy, and the last of what was said.
  view(yes = () => 0) { return [...[this.main], ...this.parts()].map((c) => { const v = c.ask.view(), w = yes(c); return { id: c.id, name: c.name, busy: c.ask.busy, yes: w, fresh: this.fresh.has(c.id), q: v ? v.q : '', steps: v && v.busy ? v.steps : [], next: v ? v.next : 0, line: v ? v.line : [], more: v ? v.more : [], files: v ? v.files : [], live: v ? v.live : '', tip: v ? v.tip : '', error: v && v.state === 'Stopped' ? v.text : '', said: this.latest(c, 6).map((x) => ({ at: x.at, from: x.from || '', q: [x.q, ...(x.more || [])].join('\n').slice(0, 600), text: flat(x.text).slice(0, 1500) })) }; }); }
}
module.exports = { Channels, MAINID };
