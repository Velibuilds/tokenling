'use strict';
// Things that go to other people: a calendar invite, a WhatsApp message. Each one waits on Your yes with exactly who gets it and what it says.
const fs = require('fs'), path = require('path'), settings = require('./settings'), { once, okTo } = require('./mail'), { phone, digits, link } = require('./whatsapp');
const flat = (s, n = 1e9) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, n), bare = (s) => String(s || '').toLowerCase().normalize('NFKC').replace(/[^\p{L}\p{N}]+/gu, ' ').trim(), readJson = (f, none) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return none; } };
const zone = () => Intl.DateTimeFormat().resolvedOptions().timeZone, clock = (t) => { const m = /^([01]?\d|2[0-3]):([0-5]\d)$/.exec(String(t || '').trim()); return m ? m[1].padStart(2, '0') + ':' + m[2] : ''; }, two = (n) => String(n).padStart(2, '0');
const day = (d) => { const m = /^(\d{4})-(\d\d)-(\d\d)$/.exec(String(d || '')), t = m && new Date(+m[1], m[2] - 1, +m[3]); return t && t.getMonth() === m[2] - 1 && t.getDate() === +m[3] ? d : ''; }, stamp = (t) => `${t.getFullYear()}-${two(t.getMonth() + 1)}-${two(t.getDate())}`;
const later = (date, time, min) => { const t = new Date(`${date}T${time}:00`); t.setMinutes(t.getMinutes() + min); return `${stamp(t)}T${two(t.getHours())}:${two(t.getMinutes())}:00`; };
// The invite as Google Calendar wants it, and as a file any calendar opens.
const event = (o) => ({ summary: o.title, startTime: `${o.date}T${o.start}:00`, endTime: o.end > o.start ? `${o.date}T${o.end}:00` : later(o.date, o.start, 60), timeZone: o.zone, notificationLevel: 'ALL', ...(o.guests.length ? { attendees: o.guests.map((g) => ({ email: g.email })) } : {}), ...(o.place ? { location: o.place } : {}), ...(o.notes ? { description: o.notes } : {}), ...(o.online ? { addGoogleMeetUrl: true } : {}) });
function ics(o, id) { const e = event(o), u = (t) => new Date(t).toISOString().replace(/[-:]|\.\d+/g, ''), x = (s) => String(s).replace(/([\\;,])/g, '\\$1').replace(/\r?\n/g, '\\n'), fold = (l) => { const out = []; let s = ''; for (const c of l) { if (Buffer.byteLength(s + c) > 73) { out.push(s); s = ' '; } s += c; } return [...out, s].join('\r\n'); }; return ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//Tokenling//EN', 'METHOD:PUBLISH', 'BEGIN:VEVENT', `UID:${id}@tokenling`, 'DTSTAMP:' + u(Date.now()), 'DTSTART:' + u(e.startTime), 'DTEND:' + u(e.endTime), 'SUMMARY:' + x(o.title), o.place && 'LOCATION:' + x(o.place), o.notes && 'DESCRIPTION:' + x(o.notes), ...o.guests.map((g) => `ATTENDEE;RSVP=TRUE:mailto:${g.email}`), 'END:VEVENT', 'END:VCALENDAR'].filter(Boolean).map(fold).join('\r\n') + '\r\n'; }

class Outbox {
  // open(what): shows a link or a file on this computer. send(event): puts it in the calendar and gives back its link.
  constructor({ root, runner, changed = () => {}, open = () => {}, send }) { Object.assign(this, { root, runner, changed, open }); this.send = send || ((connector, want) => once({ connector, action: 'create_event', want, cwd: root, link: /https:\/\/(?:www|calendar)\.google\.com\/calendar\/[^\s"\\]+/, never: ['update_event', 'delete_event', 'respond_to_event'], place: 'calendar' })); this.busy = new Map(); }
  file(id) { if (!/^out-[a-z0-9-]{1,60}$/.test(id)) throw new Error('No such thing'); return path.join(this.root, 'outbox', id + '.json'); }
  read(id) { return readJson(this.file(id)); }
  save(p, o = {}) { Object.assign(p, o, { updated: new Date().toISOString() }); fs.mkdirSync(path.join(this.root, 'outbox'), { recursive: true }); fs.writeFileSync(this.file(p.id), JSON.stringify(p, null, 2)); return p; }
  all() { let l = []; try { l = fs.readdirSync(path.join(this.root, 'outbox')); } catch {} return l.filter((n) => /^out-[a-z0-9-]+\.json$/.test(n)).map((n) => this.read(n.slice(0, -5))).filter(Boolean); }
  waiting() { return this.all().filter((p) => p.state === 'waiting'); }
  // People you approved something for before, so their name is enough next time.
  people() { return readJson(path.join(this.root, 'people.json'), {}) || {}; }
  know(name, o) { const k = bare(name); if (!k) return; const l = this.people(); l[k] = { ...l[k], name: flat(name, 60), ...o }; fs.writeFileSync(path.join(this.root, 'people.json'), JSON.stringify(l, null, 2)); }

  // words: what the person said. Addresses and numbers count only if they are in there, or were approved before.
  create(kind, o, words, { from = '', key = '' } = {}) {
    if (!['invite', 'message'].includes(kind)) throw new Error('I can’t send that'); const id = 'out-' + kind + '-' + (key || Date.now().toString(36) + Math.random().toString(36).slice(2, 5)); if (key && this.read(id)) return null;
    const p = { id, kind, from: flat(from, 80), words: String(words || '').slice(0, 20000), notes: [], state: 'waiting' }; this.check(p, o); this.ask(p); return p;
  }
  check(p, o) {
    const words = digits([p.words, ...p.notes].join('\n')).toLowerCase(), all = words + '\n' + words.replace(/\s+(?:at|et)\s+/g, '@').replace(/\s+(?:dot|nokta)\s+/g, '.'), // an address said out loud
      figures = words.replace(/\D/g, ''), known = this.people(), of = (name) => known[bare(name)] || {}; p.needs = [];
    if (p.kind === 'message') {
      const name = flat(o.to, 60), said = phone(o.phone), num = said && figures.includes(said) ? said : of(name).phone || ''; p.o = { to: name, phone: num, text: String(o.text || '').trim().slice(0, 3000) };
      if (!p.o.text) p.needs.push('what to say'); if (!num) p.needs.push(`${name ? name + '’s' : 'the'} number, with the country code`); return;
    }
    const guests = (Array.isArray(o.guests) ? o.guests : []).slice(0, 25).map((g) => (typeof g === 'string' ? { name: '', email: g } : g || {})).map((g) => { const e = flat(g.email, 120).toLowerCase(), ok = okTo(e) && new RegExp(`(^|[^\\w.+-])${e.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\w-]|\\.\\w)`).test(all); return { name: flat(g.name, 60), email: ok ? e : of(g.name).email || '' }; }).filter((g) => g.name || g.email);
    p.o = { title: flat(o.title, 120), date: day(o.date), start: clock(o.start), end: clock(o.end), zone: zone(), guests, place: flat(o.place, 200), notes: String(o.notes || '').trim().slice(0, 2000), online: o.online === true, calendar: flat(o.calendar, 60) };
    if (!p.o.title) p.needs.push('what it’s about'); if (!p.o.date) p.needs.push('the day'); if (!p.o.start) p.needs.push('the time'); for (const g of guests) if (!g.email) p.needs.push(`${g.name}’s email`); if (p.o.date && p.o.start && new Date(`${p.o.date}T${p.o.start}`) < Date.now()) p.needs.push('a time that isn’t over');
  }
  // {"the name you call it": "the name of the app connected to your Claude"}. The first one is used unless you say another.
  calendars() { const c = settings.read(this.root).calendars; return c && typeof c === 'object' && !Array.isArray(c) ? Object.fromEntries(Object.entries(c).filter(([, v]) => typeof v === 'string' && v)) : {}; }
  calendar(o) { const l = Object.entries(this.calendars()), hit = l.find(([n]) => bare(n) === bare(o.calendar)) || l[0]; return hit ? { name: hit[0], app: hit[1] } : null; }
  label(p) { return p.kind === 'message' ? `WhatsApp to ${p.o.to || (p.o.phone ? '+' + p.o.phone : 'someone')}` : `Invite: ${p.o.title || 'a meeting'}`; }
  when(o) { return [o.date ? new Date(o.date + 'T12:00').toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }) : '', o.start && (o.end > o.start ? `${o.start} to ${o.end}` : `${o.start}, one hour`)].filter(Boolean).join(', '); }
  ask(p, title, why) {
    const o = p.o, needs = p.needs.length ? 'Still needs: ' + p.needs.join(', ') + '. Press Change it and say them.' : '', m = p.kind === 'message', who = m ? (o.to ? `${o.to}${o.phone ? ' (+' + o.phone + ')' : ''}` : o.phone ? '+' + o.phone : 'someone') : o.guests.map((g) => (g.email ? (g.name ? `${g.name} <${g.email}>` : g.email) : g.name)).join(', '), cal = !m && this.calendar(o);
    const does = m ? 'Open WhatsApp types this in the chat on your computer. You press Send there.' : cal ? (o.guests.length ? `Approve puts it in your calendar (${cal.name}) and sends the invite to these guests.` : `Approve puts it in your calendar (${cal.name}).`) : 'Approve opens it in your own calendar app, where you save or send it.';
    this.put(p, { title: title || this.label(p), detail: why || needs || (m ? flat(o.text, 260) : [this.when(o), who && 'with ' + who].filter(Boolean).join(', ')), yes: m ? 'Open WhatsApp' : 'Approve', more: [needs, m ? `To: ${who}\n\n${o.text}` : [this.when(o) && `When: ${this.when(o)} (${o.zone})`, who && 'Guests: ' + who, o.place && 'Where: ' + o.place, o.online && cal && 'With a Google Meet link', o.notes && '\n' + o.notes].filter(Boolean).join('\n'), p.from && 'From: ' + p.from, does].filter(Boolean).join('\n\n') });
  }
  put(p, o) { this.save(p, { state: 'waiting' }); const d = path.join(this.root, 'approvals'); fs.mkdirSync(path.join(d, 'waiting'), { recursive: true }); fs.rmSync(path.join(d, 'answered', p.id + '.json'), { force: true }); fs.writeFileSync(path.join(d, 'waiting', p.id + '.json'), JSON.stringify({ id: p.id, kind: p.kind === 'message' ? 'WhatsApp' : 'Calendar', project: '', out: true, needs: p.needs, updated: p.updated, ...o }, null, 2)); this.changed(); }
  answered(id) {
    const a = readJson(path.join(this.root, 'approvals', 'answered', id + '.json')); if (!a || !a.out) return; const p = this.read(id); if (!p || p.state !== 'waiting') return;
    if (a.answer === 'no') return void this.save(p, { state: 'dropped' }); if (a.answer === 'change') { this.save(p, { state: 'changing', notes: [...p.notes, a.note] }); return this.go(p, this.rewrite(p)); }
    this.check(p, { ...p.o, phone: p.o.phone && '+' + p.o.phone }); if (p.needs.length) return this.ask(p); this.save(p, { state: 'sending' }); this.go(p, this.finish(p));
  }
  go(p, w) { this.busy.set(p.id, p); this.changed(); this.last = w.catch((e) => this.ask(p, 'That didn’t work', flat(e.message, 200) + '. Try again, or press Change it.')).finally(() => { this.busy.delete(p.id); this.changed(); }); return this.last; }
  async rewrite(p) {
    const now = new Date(), r = await this.runner.claude(null, {}, this.root, 'dontAsk', [], 3, `Below is a ${p.kind === 'message' ? 'WhatsApp message' : 'calendar invite'} as JSON, and what the person wants changed. Answer with the whole JSON again and nothing else. Keep every field they didn’t mention. Never make up an address, a number, a day or a time. Dates are YYYY-MM-DD, times HH:MM. Now it is ${now.toLocaleDateString('en-GB', { weekday: 'long' })} ${stamp(now)}, ${two(now.getHours())}:${two(now.getMinutes())}.\n\n${JSON.stringify(p.o)}\n\nChanges, the last one counts most:\n${p.notes.map((n) => '- ' + n).join('\n')}`);
    const o = JSON.parse(r.text.slice(r.text.indexOf('{'), r.text.lastIndexOf('}') + 1)); if (p.kind === 'message' && o.phone && !/^\s*(\+|00)/.test(digits(o.phone))) o.phone = '+' + o.phone; this.check(p, o); this.ask(p);
  }
  async finish(p) {
    const o = p.o; if (p.kind === 'message') { await this.open({ link: link(o.phone, o.text) }); if (o.to) this.know(o.to, { phone: o.phone }); return void this.save(p, { state: 'done' }); }
    const cal = this.calendar(o); if (cal) { try { p.link = await this.send(cal.app, event(o)); } catch (e) { return this.ask(p, `Check your calendar: ${o.title}`, `${flat(e.message, 160)}. It may be there already, so look before you press Approve again.`); } }
    else { const f = path.join(this.root, 'outbox', `${o.date} ${o.title.replace(/[^\p{L}\p{M}\p{N} -]/gu, ' ').replace(/\s+/g, ' ').trim().slice(0, 60) || 'invite'} ${p.id.slice(-4)}.ics`); fs.writeFileSync(f, ics(o, p.id)); await this.open({ file: f }); }
    for (const g of o.guests) if (g.name) this.know(g.name, { email: g.email }); this.save(p, { state: 'done' });
  }
  // Cut off when the app closed: nothing is sent twice by itself.
  recover() { for (const p of this.all()) if (p.state === 'changing') this.go(p, this.rewrite(p)); else if (p.state === 'sending') this.ask(p, `Cut off: ${p.o.title || p.o.to || 'something you approved'}`, 'Tokenling closed while it was doing this. Look whether it is there already before you approve it again.'); }
  hearing() { return [...this.busy.values()].map((p) => ({ id: p.id, title: p.o.title || (p.o.to ? 'WhatsApp to ' + p.o.to : 'WhatsApp'), lane: 'working', step: p.state === 'changing' ? 'Changing it' : p.kind === 'message' ? 'Opening WhatsApp' : 'Putting it in the calendar' })); }
  change(id, text) { const p = this.read(id); if (!p || p.state !== 'waiting') return false; require('./store').answer(this.root, id, 'change', text); this.answered(id); return true; }
}
module.exports = { Outbox, event, ics };
