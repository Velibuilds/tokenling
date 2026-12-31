'use strict';
// Who you work for. clients\<business>\<client>\client.json holds what is known, and every approved document is filed next to it:
// clients\<business>\<client>\<project or General>\Invoices and so on. Plain folders, nothing is ever overwritten.
const fs = require('fs'), path = require('path'), { Numbers, sums, cents, money, plain } = require('./numbers');
const bare = (s) => String(s || '').toLowerCase().normalize('NFKC').replace(/[^\p{L}\p{N}]+/gu, ' ').trim(), flat = (s, n = 1e9) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, n), readJson = (f, none) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return none; } };
const FOLDER = { minutes: 'Minutes', proposal: 'Proposals', quote: 'Quotes', agreement: 'Agreements', change: 'Changes', invoice: 'Invoices', receipt: 'Receipts', reminder: 'Reminders', report: 'Reports', handover: 'Handover', letter: 'Letters' };
const today = (t = Date.now()) => { const d = new Date(t); return [d.getFullYear(), d.getMonth() + 1, d.getDate()].map((n) => String(n).padStart(2, '0')).join('-'); };
const safe = (s, n) => { const x = String(s || '').replace(/[^\p{L}\p{M}\p{N} &-]/gu, ' ').replace(/\s+/g, ' ').trim().slice(0, n).trim(); return /^(con|prn|aux|nul|com\d|lpt\d)$/i.test(x) ? x + ' client' : x; };
// Close enough to be the same one, not close enough to decide it alone.
const near = (a, b) => { a = bare(a); b = bare(b); if (!a || !b) return false; const x = a.split(' '), y = b.split(' '), all = (p, q) => p.every((w) => q.includes(w)); if (all(x, y) || all(y, x)) return true; const p = a.replace(/ /g, ''), q = b.replace(/ /g, ''); if (Math.min(p.length, q.length) < 5 || Math.abs(p.length - q.length) > 1) return false; let i = 0; while (i < p.length && p[i] === q[i]) i++; let j = 0; while (j < Math.min(p.length, q.length) - i && p[p.length - 1 - j] === q[q.length - 1 - j]) j++; return Math.max(p.length, q.length) - i - j <= 1; };
const pick = (l, name, of = (x) => x.name) => { const one = l.filter((x) => bare(of(x)) === bare(name)); return one.length === 1 ? { one: one[0], like: [] } : { one: null, like: one.length ? one : l.filter((x) => near(of(x), name)) }; };

class Clients {
  // brands(): [{id, name, legal}], the businesses you send documents from.
  constructor({ root, brands = () => [] }) { Object.assign(this, { root, brands }); this.numbers = new Numbers({ dir: (b) => this.home(b), used: (b) => this.all().filter((c) => c.business === b).flatMap((c) => c.docs.map((d) => d.number).filter(Boolean)) }); }
  dir(...a) { return path.join(this.root, 'clients', ...a); }
  sub(at, name) { let l = []; try { l = fs.readdirSync(at); } catch {} return path.join(at, l.find((x) => bare(x) === bare(name)) || name); } // the folder that is there, however its name is written
  home(b) { const x = this.brands().find((y) => y.id === b) || {}; return this.sub(this.dir(), safe(x.legal || x.name || b, 40) || 'Documents'); }
  all() { const out = []; for (const b of this.brands()) { const h = this.home(b.id); let l = []; try { l = fs.readdirSync(h); } catch {} for (const n of l) { const f = path.join(h, n, 'client.json'); if (!fs.existsSync(f)) continue; const c = readJson(f, null); if (!c || !c.name) throw new Error('This can’t be read: ' + f); out.push({ projects: [], docs: [], payments: [], ...c, business: b.id, at: path.join(h, n) }); } } return out; }
  save(c) { const { at, ...o } = c, f = path.join(at, 'client.json'); fs.mkdirSync(at, { recursive: true }); fs.writeFileSync(f + '.new', JSON.stringify({ ...o, updated: new Date().toISOString() }, null, 2)); fs.renameSync(f + '.new', f); return c; }
  match(name, business) { return pick(this.all().filter((c) => !business || c.business === business), name); }
  // By its name, or by the person there.
  find(name) { const l = this.all(), m = pick(l, name); if (m.one) return m.one; const p = l.filter((c) => bare(c.contact) && near(c.contact, name)), s = new Set([...m.like, ...p]); if (s.size === 1) return [...s][0]; throw new Error(s.size ? `Which one: ${[...s].map((c) => c.name).join(' or ')}?` : `There is no client called ${flat(name, 60) || 'that'} yet`); }
  ensure(business, name) { const m = this.all().find((c) => c.business === business && bare(c.name) === bare(name)); if (m) return m; let f = safe(name, 60) || 'Client'; if (bare(f) === 'general') f += ' client'; const h = this.home(business); let at = path.join(h, f); for (let i = 2; fs.existsSync(path.join(at, 'client.json')); i++) at = path.join(h, `${f} ${i}`); return this.save({ name: flat(name, 80), business, contact: '', email: '', address: '', lang: '', currency: '', projects: [], docs: [], payments: [], at }); }
  project(c, name) { const p = c.projects.find((x) => bare(x.name) === bare(name)); if (p || !bare(name)) return p || null; const n = { name: flat(name, 80), since: today() }; c.projects.push(n); return n; }
  // The folder for one kind of document. No client: General of that business.
  place({ business, client, project }, kind) { const c = client && this.all().find((x) => x.business === business && bare(x.name) === bare(client)), at = client ? (c ? c.at : this.sub(this.home(business), safe(client, 60) || 'Client')) : this.sub(this.home(business), 'General'); return path.join(client ? this.sub(at, safe(project, 60) || 'General') : at, FOLDER[kind] || 'Other'); }
  // An approved document goes on the client's record, and what it says about them is kept for the next one.
  record(p, d) {
    if (!p.where || !p.where.client) return null; const c = this.ensure(p.where.business, p.where.client), x = d.client || {}; if (p.where.project) this.project(c, p.where.project); for (const k of ['contact', 'email', 'address']) if (flat(x[k])) c[k] = flat(x[k], 200); for (const k of ['lang', 'currency', 'law']) if (d[k]) c[k] = d[k]; if (typeof d.tax === 'number') c.tax = d.tax;
    const s = Array.isArray(d.items) && d.currency ? sums(d) : null, old = c.docs.find((y) => y.id === p.id) || {}, r = { ...old, id: p.id, kind: p.kind, number: d.number || '', title: flat(d.title || d.project, 90), project: p.where.project || '', date: d.date, file: path.relative(c.at, p.file), ...(d.currency ? { currency: d.currency } : {}), ...(s ? { net: s.net, total: s.total } : {}), ...(p.kind === 'invoice' ? { due: d.due || p.due || '' } : {}), ...(p.kind === 'change' ? { net: cents(d.adds, d.currency) } : {}), ...(d.invoice ? { invoice: d.invoice } : {}) };
    c.docs = [...c.docs.filter((y) => y.id !== p.id), r]; return this.save(c);
  }
  forget(id) { for (const c of this.all()) if (c.docs.some((d) => d.id === id)) { c.docs = c.docs.filter((d) => d.id !== id); this.save(c); } }
  // Every invoice with what came in for it. The state is worked out from the payments and the day, never typed in.
  invoices(c, day = today()) { return c.docs.filter((d) => d.kind === 'invoice').map((d) => { const got = c.payments.filter((p) => p.invoice === d.number).reduce((a, p) => a + p.amount, 0), left = d.total - got; return { ...d, got, left, state: left <= 0 ? 'paid' : d.due && d.due < day ? 'overdue' : got ? 'part paid' : 'open' }; }); }
  // One amount per currency. They are never added together.
  open(c, project) { const m = {}; for (const i of this.invoices(c)) if (i.left > 0 && (project === undefined || i.project === project)) m[i.currency] = (m[i.currency] || 0) + i.left; return Object.entries(m).map(([k, v]) => money(v, k)); }
  agreed(c, project) { const m = {}; for (const d of c.docs) if (d.accepted && d.project === project && d.net) m[d.currency] = (m[d.currency] || 0) + d.net; return m; }
  // What a writer may use as fact, in words.
  known(c) {
    const day = today(), inv = this.invoices(c, day), row = (d) => `${d.kind} ${d.number || d.title}, ${d.date}${d.net !== undefined && d.currency ? `, ${plain(d.net, d.currency)} ${d.currency} before tax` : ''}${d.accepted ? ', accepted on ' + d.accepted : ''}`;
    return `On record about the client ${c.name}: ${[c.contact && 'contact ' + c.contact, c.email && 'email ' + c.email, c.address && 'address ' + c.address, c.currency && 'currency ' + c.currency, typeof c.tax === 'number' && `tax rate ${c.tax}`, c.law && 'law of ' + c.law].filter(Boolean).join('; ') || 'nothing yet'}.${c.projects.map((p) => `\nProject ${p.name}: ${[...c.docs.filter((d) => d.project === p.name && ['proposal', 'quote', 'agreement', 'change'].includes(d.kind)).map(row), ...Object.entries(this.agreed(c, p.name)).map(([k, v]) => `agreed price so far ${plain(v, k)} ${k} before tax`), ...inv.filter((i) => i.project === p.name).map((i) => `invoice ${i.number}, ${plain(i.total, i.currency)} ${i.currency} with tax, due ${i.due}, ${i.state}`)].join('; ') || 'nothing yet'}`).join('')}`;
  }
}
module.exports = { Clients, FOLDER, bare, flat, near, pick, today, safe };
