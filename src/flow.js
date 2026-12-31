'use strict';
// What comes after what. Plain rules, no AI decides here: they accepted, so an agreement; it is live, so a handover and the final invoice.
// Everything it prepares waits on Your yes. look() can run as often as you like: each step is made once and never again.
const fs = require('fs'), path = require('path'), crypto = require('crypto'), { bare, flat, pick, today } = require('./clients'), { cents, plain, money, sums } = require('./numbers');
const h = (...a) => crypto.createHash('sha1').update(a.join('|')).digest('hex').slice(0, 12), arr = (x) => (Array.isArray(x) ? x : x ? [x] : []), readJson = (f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return null; } };
const W = {
  en: { hi: 'Hi {who},', bill: 'Invoice {number}: {project}', dep: 'Deposit, {p}%', fin: 'Final payment', of: '{project}, {offer}', dep1: 'Thank you for saying yes. The invoice for the first payment is attached. Once it’s paid, we start.', fin1: 'Your project is live. The final invoice for {project} is attached.', fin2: 'It was good working with you.', rec: 'Receipt {number}', rec1: 'Your payment for invoice {invoice} arrived, thank you. The receipt is attached.', late: 'Reminder: invoice {invoice}', late1: 'We haven’t received the payment for invoice {invoice} yet. It was due on {due}. Could you take a look?', late2: 'If you’ve already sent it, thank you, and please ignore this. If something is holding it up, just reply and we’ll sort it out.' },
  ar: { hi: 'مرحبًا {who}،', bill: 'الفاتورة {number}: {project}', dep: 'الدفعة الأولى، {p}%', fin: 'الدفعة الأخيرة', of: '{project}، {offer}', dep1: 'شكرًا على موافقتكم. تجدون فاتورة الدفعة الأولى في المرفق، ونبدأ العمل بعد السداد.', fin1: 'مشروعكم منشور الآن. تجدون الفاتورة الأخيرة لمشروع {project} في المرفق.', fin2: 'سعدنا بالعمل معكم.', rec: 'الإيصال {number}', rec1: 'وصلتنا دفعة الفاتورة {invoice}، شكرًا لكم. تجدون الإيصال في المرفق.', late: 'تذكير: الفاتورة {invoice}', late1: 'لم تصلنا بعد دفعة الفاتورة {invoice}، وكان موعدها {due}. هل يمكنكم مراجعتها؟', late2: 'إذا أرسلتم المبلغ فشكرًا لكم، ولا داعي للرد. وإذا كان هناك ما يؤخره فراسلونا لنجد حلًا معًا.' },
  tr: { hi: 'Merhaba {who},', bill: '{number} numaralı fatura: {project}', dep: 'Ön ödeme, %{p}', fin: 'Son ödeme', of: '{project}, {offer}', dep1: 'Onayınız için teşekkür ederiz. İlk ödemenin faturası ekte. Ödeme gelince başlıyoruz.', fin1: 'Projeniz yayında. {project} için son fatura ekte.', fin2: 'Sizinle çalışmak güzeldi.', rec: '{number} numaralı makbuz', rec1: '{invoice} numaralı faturanın ödemesi bize ulaştı, teşekkür ederiz. Makbuz ekte.', late: 'Hatırlatma: {invoice} numaralı fatura', late1: '{invoice} numaralı faturanın ödemesi henüz bize ulaşmadı. Son ödeme tarihi {due} idi. Kontrol edebilir misiniz?', late2: 'Ödemeyi yaptıysanız teşekkürler, bu mesajı dikkate almayın. Bir sorun varsa bize yazın, birlikte çözelim.' },
};
const PAID = { banktransfer: { ar: 'تحويل بنكي', tr: 'Banka havalesi' }, cash: { ar: 'نقدًا', tr: 'Nakit' }, card: { ar: 'بطاقة', tr: 'Kart' } }; // the ones the board offers
const put = (s, o) => s.replace(/\{(\w+)\}/g, (m, k) => (k in o ? o[k] : m)), day = (d, lang) => new Intl.DateTimeFormat({ en: 'en-GB', ar: 'ar-u-nu-latn', tr: 'tr-TR' }[lang], { day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC' }).format(new Date(d + 'T00:00:00Z'));
// How much is due before the start, from the agreed payment terms: "50% before we start". No such line, no deposit invoice.
const deposit = (terms) => { const l = arr(terms).map(String).find((x) => /\d/.test(x) && /%|٪/.test(x) && /before|start|deposit|up ?front|sign|once|önce|baş|peşin|ön ?ödeme|قبل|البدء|مقدم|بداية/i.test(x)), m = l && /(\d+(?:[.,]\d+)?)\s*[%٪]|[%٪]\s*(\d+(?:[.,]\d+)?)/.exec(l), n = m ? Number((m[1] || m[2]).replace(',', '.')) : 0; return n > 0 && n <= 100 ? n : 0; };

class Flow {
  // tasks(): every job. ask(card): a question on Your yes. codes(): projects that agents can work in.
  constructor({ root, clients, papers, tasks = () => [], ask = () => {}, codes = () => [], changed = () => {}, now = () => Date.now() }) { Object.assign(this, { root, clients, papers, tasks, ask, codes, changed, now }); }
  today() { return today(this.now()); }
  start() { this.safely(); this.timer = setInterval(() => this.safely(), 30 * 6e4); }
  stop() { clearInterval(this.timer); }
  safely() { try { this.look(); this.error = ''; } catch (e) { this.error = e.message; console.error('flow:', e.message); } this.seen = null; this.changed(); }

  // ---- what you tell Claude
  offerOf(o) { const c = this.clients.find(o.client), l = c.docs.filter((d) => ['proposal', 'quote', 'change'].includes(d.kind)), open = l.filter((d) => !d.accepted), hit = o.number ? l.filter((d) => bare(d.number) === bare(o.number)) : o.project ? open.filter((d) => pick([{ name: d.project }], o.project).one || bare(d.title) === bare(o.project)) : open; return { c, l, hit: hit.length ? hit : o.number ? [] : open }; }
  accepted(o) {
    const { c, l, hit } = this.offerOf(o); if (!hit.length) return l.some((d) => d.accepted) ? `Everything for ${c.name} is already accepted.` : `There is no approved proposal, quote or change for ${c.name} yet.`; if (hit.length > 1) return `${c.name} has more than one open: ${hit.map((d) => `${d.number} (${d.title || d.kind})`).join(', ')}. Say which one.`;
    const d = hit[0]; if (d.accepted) return `${d.number} was already accepted on ${d.accepted}.`; d.accepted = this.today(); if (!d.project) d.project = d.title || d.number; const p = this.clients.project(c, d.project); d.project = p.name; delete p.finished; this.clients.save(c); this.safely(); return '';
  }
  finished(o) { const c = this.clients.find(o.client), l = c.projects.filter((p) => c.docs.some((d) => d.accepted && d.project === p.name) && !p.finished), m = o.project ? pick(l, o.project) : { one: l.length === 1 ? l[0] : null, like: l }; if (!m.one) return m.like.length ? `Which one: ${m.like.map((p) => p.name).join(' or ')}?` : `${c.name} has no accepted project that is still open.`; m.one.finished = this.today(); this.clients.save(c); this.safely(); return ''; }
  // They paid. Without an amount it is all that is left. said: your own words, an amount counts only if it is in there.
  paid(o, said = '') {
    const c = this.clients.find(o.client), l = this.clients.invoices(c, this.today()).filter((i) => i.left > 0), hit = o.invoice ? l.filter((i) => bare(i.number) === bare(o.invoice)) : l; if (!hit.length) return `${c.name} has no open invoice${o.invoice ? ' ' + flat(o.invoice, 30) : ''}.`; if (hit.length > 1) return `Which invoice: ${hit.map((i) => `${i.number} (${money(i.left, i.currency)})`).join(' or ')}?`;
    const i = hit[0], n = o.amount ? cents(o.amount, i.currency) : i.left; if (o.amount && !(n > 0 && require('./papers').amounts(said).has(Number(o.amount)))) return 'Say the amount once more.'; if (n > i.left) return `That is more than what is left on ${i.number}, which is ${money(i.left, i.currency)}.`;
    c.payments.push({ id: 'pay-' + this.now().toString(36) + Math.random().toString(36).slice(2, 6), invoice: i.number, amount: n, currency: i.currency, date: /^\d{4}-\d\d-\d\d$/.test(o.date || '') && o.date <= this.today() ? o.date : this.today(), method: flat(o.method, 60) }); this.clients.save(c); if (n === i.left) this.papers.withdraw('paper-reminder-' + h('late', i.id)); this.safely(); return '';
  }

  // How to reach them. Only what you said yourself goes on record.
  about(o, said = '') { const c = this.clients.find(o.client), s = String(said).toLowerCase(); let n = 0; for (const k of ['contact', 'email', 'address', 'currency', 'law']) { const v = flat(o[k], 200); if (v && (k === 'currency' || s.includes(v.toLowerCase()))) { c[k] = k === 'currency' ? v.toUpperCase().slice(0, 3) : v; n++; } } if (!n) return 'Say it once more, with the exact words.'; this.clients.save(c); this.safely(); return ''; }
  // The folder you mean: a client, one of its projects, or one kind of document in it. The closest one that exists.
  where(o) { const { FOLDER } = require('./clients'), C = this.clients; if (!flat(o.client)) return C.dir(); const c = C.find(o.client), p = o.project ? pick(c.projects, o.project).one : c.projects.length === 1 ? c.projects[0] : null, kind = Object.keys(FOLDER).find((k) => bare(k) === bare(o.what) || bare(FOLDER[k]) === bare(o.what)), l = kind ? C.place({ business: c.business, client: c.name, project: p ? p.name : '' }, kind) : p ? path.dirname(C.place({ business: c.business, client: c.name, project: p.name }, 'letter')) : c.at; for (let d = l; d.length >= c.at.length; d = path.dirname(d)) if (fs.existsSync(d)) return d; return c.at; }

  // ---- what follows by itself
  doc(id) { return this.papers.doc(id); }
  can(kind) { return this.papers.kinds().includes(kind); } // your documents folder decides which ones there are
  // Every invoice, receipt and reminder is worked out here, so no amount passes through a writer.
  make(kind, key, c, project, lang, doc, mail, link) { if (!this.can(kind)) return null; const b = this.papers.brand({ brand: c.business }), w = W[lang], who = c.contact || c.name, o = { who, project, ...link }, us = b.name || ''; return this.papers.create({ kind, key, title: c.name, where: { business: c.business, client: c.name, project }, link, about: this.clients.known(c), given: { lang, brand: c.business, client: { name: c.name, contact: c.contact, email: c.email, address: c.address }, project, date: this.today(), ...doc, email: { subject: put(mail[0], o), body: [put(w.hi, o), ...mail.slice(1).map((x) => put(x, o)), us].join('\n\n') } } }); }
  look() {
    const jobs = this.tasks();
    for (const c of this.clients.all()) {
      let dirty = false; const L = (d) => (W[d.lang] ? d.lang : W[c.lang] ? c.lang : 'en');
      for (const d of c.docs.filter((x) => x.accepted)) {
        const full = this.doc(d.id); if (!full) continue; const lang = L(full), where = { business: c.business, client: c.name, project: d.project };
        if (d.kind !== 'change') {
          if (this.can('agreement')) this.papers.create({ kind: 'agreement', key: h('agree', d.id), title: c.name, where, about: `The client accepted ${d.kind} ${d.number} on ${d.accepted}. Write the agreement for it, in the same language (${lang}), from ${c.business}.\n\n${this.clients.known(c)}\n\nThe accepted ${d.kind}:\n${JSON.stringify(full)}` });
          const p = deposit(full.payment || this.papers.terms(lang)), n = Math.round((d.net * p) / 100); if (n > 0) this.make('invoice', h('dep', d.id), c, d.project, lang, { currency: d.currency, tax: full.tax, items: [{ name: put(W[lang].dep, { p }), note: put(W[lang].of, { project: d.project, offer: d.number }), rate: plain(n, d.currency) }] }, [W[lang].bill, W[lang].dep1]);
        }
        if (!d.asked) { this.jobs(c, d, full); d.asked = true; dirty = true; }
      }
      for (const p of c.projects) {
        const mine = jobs.filter((t) => !t.again && t.from && t.from.link && t.from.link.client === c.name && t.from.link.business === c.business && t.from.link.project === p.name), code = mine.length && mine[0].project; if (code && p.code !== code) { p.code = code; dirty = true; }
        const cards = this.cards(c, p); if (p.code) for (const a of cards) if (!a.project) this.ask({ ...a.ask, id: a.id, title: 'Start this?', project: p.code });
        if (!p.finished && mine.length && !cards.length && mine.every((t) => t.stage === 'done' && !t.check && t.live !== false) && c.docs.some((d) => d.accepted && d.project === p.name)) { p.finished = this.today(); dirty = true; }
        if (p.finished) this.close(c, p, L(c), mine);
      }
      if (dirty) this.clients.save(c);
      for (const i of this.clients.invoices(c, this.today())) if (i.state === 'overdue') { const full = this.doc(i.id) || {}, lang = L(full), o = { invoice: i.number, due: day(i.due, lang) }; this.make('reminder', h('late', i.id), c, i.project, lang, { invoice: i.number, due: i.due, currency: i.currency, owed: plain(i.left, i.currency), body: [put(W[lang].hi, { who: c.contact || c.name }), put(W[lang].late1, o), W[lang].late2, this.papers.brand({ brand: c.business }).name || ''] }, [W[lang].late, W[lang].late1, W[lang].late2], o); }
      for (const p of c.payments) { const i = this.clients.invoices(c).find((x) => x.number === p.invoice); if (!i) continue; const lang = L(this.doc(i.id) || {}), upto = c.payments.slice(0, c.payments.indexOf(p) + 1).filter((x) => x.invoice === p.invoice).reduce((a, x) => a + x.amount, 0); this.make('receipt', h('paid', p.id), c, i.project, lang, { invoice: p.invoice, date: p.date, ...(p.method ? { method: (PAID[bare(p.method)] || {})[lang] || p.method } : {}), currency: p.currency, received: plain(p.amount, p.currency), left: plain(Math.max(0, i.total - upto), p.currency) }, [W[lang].rec, W[lang].rec1], { invoice: p.invoice, payment: p.id }); }
    }
  }
  // The agreed work, one question per part. You say which ones agents build, and where.
  jobs(c, d, full) { const l = d.kind === 'change' ? [{ name: full.title, list: arr(full.change) }] : arr(full.scope).length ? arr(full.scope) : arr(full.items).map((i) => ({ name: i.name, list: arr(i.note) })), p = c.projects.find((x) => x.name === d.project) || {}, code = p.code || (this.codes().find((x) => bare(x.name) === bare(d.project)) || {}).name || ''; l.slice(0, 8).forEach((g, i) => this.ask({ id: `ask-job-${h(d.id)}-${i}`, title: code ? 'Start this?' : 'Which project should this go to?', project: code, task: `${flat(g.name, 200)}${arr(g.list).length ? ':\n' + arr(g.list).map((x) => '- ' + flat(x, 300)).join('\n') : ''}\n\nAgreed with ${c.name} in ${d.kind} ${d.number}.`, quote: '', kind: 'Agreed work', link: { business: c.business, client: c.name, project: d.project } })); }
  cards(c, p) { const at = path.join(this.root, 'approvals', 'waiting'); let l = []; try { l = fs.readdirSync(at); } catch {} return l.filter((n) => n.startsWith('ask-job-')).map((n) => readJson(path.join(at, n))).filter((a) => a && a.ask && a.ask.link && a.ask.link.client === c.name && a.ask.link.business === c.business && a.ask.link.project === p.name); }
  // The project is live: the handover, and an invoice for what is agreed but not billed yet.
  close(c, p, lang, jobs) {
    const offers = c.docs.filter((d) => d.accepted && d.project === p.name), key = offers.map((d) => d.id).sort().join(), where = { business: c.business, client: c.name, project: p.name }; if (!offers.length) return;
    if (this.can('handover')) this.papers.create({ kind: 'handover', key: h('hand', c.business, c.name, p.name, key), title: c.name, where, about: `The project ${p.name} for ${c.name} is live since ${p.finished}. Write the handover, in ${lang}, from ${c.business}.\n\n${this.clients.known(c)}\n\nWhat was agreed:\n${offers.map((d) => JSON.stringify(this.doc(d.id))).join('\n')}\n\nWhat was built:\n${jobs.map((t) => `- ${flat(t.ask, 300)}\n  Result: ${flat(t.summary, 600)}${t.site ? '\n  Live at ' + t.site : ''}`).join('\n') || 'no details'}` });
    if (this.papers.pending(where, 'invoice').length) return; // the deposit is still waiting for you, so what is left isn't known yet
    for (const [cur, net] of Object.entries(this.clients.agreed(c, p.name))) { const left = net - c.docs.filter((d) => d.kind === 'invoice' && d.project === p.name && d.currency === cur).reduce((a, d) => a + d.net, 0), first = offers.find((d) => d.currency === cur && d.kind !== 'change') || offers[0], full = this.doc(first.id) || {}; if (left > 0) this.make('invoice', h('fin', c.business, c.name, p.name, key, cur), c, p.name, lang, { currency: cur, ...(typeof full.tax === 'number' ? { tax: full.tax } : {}), items: [{ name: W[lang].fin, note: put(W[lang].of, { project: p.name, offer: offers.filter((d) => d.currency === cur).map((d) => d.number).join(', ') }), rate: plain(left, cur) }] }, [W[lang].bill, W[lang].fin1, W[lang].fin2]); }
  }
  // ---- answers on Your yes
  ready(p, d) { this.clients.record(p, d); this.safely(); }
  dropped(p) { if (p.link && p.link.payment) for (const c of this.clients.all()) if (c.payments.some((x) => x.id === p.link.payment)) { c.payments = c.payments.filter((x) => x.id !== p.link.payment); this.clients.save(c); } this.safely(); }

  // ---- the Clients card
  view() {
    let all; try { all = this.clients.all(); } catch (e) { return { error: e.message, list: [] }; } const jobs = this.tasks(), wait = this.papers.waiting(), names = Object.fromEntries(this.clients.brands().map((b) => [b.id, b.name]));
    const list = all.flatMap((c) => { const rows = c.projects.length ? c.projects : [{ name: '' }]; return rows.map((p) => ({ client: c.name, business: c.business, from: names[c.business] || c.business, project: p.name, code: p.code || '', ...this.stage(c, p, jobs, wait), open: this.clients.open(c, p.name), bills: this.clients.invoices(c, this.today()).filter((i) => i.left > 0 && (i.project || '') === p.name).map((i) => ({ number: i.number, left: money(i.left, i.currency), due: i.due || '' })), at: c.updated || '' })); }); return { error: this.error || '', list: list.sort((a, b) => b.need - a.need || String(b.at).localeCompare(String(a.at))) };
  }
  // The card asks every moment, the files are read every few seconds.
  card() { if (!this.seen || Date.now() - this.seenAt > 4000) { this.seen = this.view(); this.seenAt = Date.now(); } return this.seen; }
  // For Claude: one line per client and project.
  lines(mine = () => true) { return this.view().list.filter(mine).slice(0, 40).map((x) => `${x.client} | ${x.from} | ${x.project || 'no project yet'} | ${x.stage} | next: ${x.next} | open: ${x.bills.map((b) => `invoice ${b.number}, ${b.left}, due ${b.due}`).join('; ') || 'nothing'}`); }
  stage(c, p, jobs, wait) {
    const docs = c.docs.filter((d) => d.project === p.name), offers = docs.filter((d) => ['proposal', 'quote'].includes(d.kind)), yes = offers.filter((d) => d.accepted), inv = this.clients.invoices(c, this.today()).filter((i) => i.project === p.name), late = inv.find((i) => i.state === 'overdue'), due = inv.find((i) => i.left > 0), mine = jobs.filter((t) => t.from && t.from.link && t.from.link.client === c.name && t.from.link.project === p.name && !['done', 'stopped'].includes(t.stage)), w = wait.filter((x) => x.where && x.where.client === c.name && x.where.business === c.business && (x.where.project || '') === p.name), q = this.cards(c, p).length;
    const stage = late ? 'Payment overdue' : p.finished ? (due || w.some((x) => x.kind === 'invoice') ? 'Live, not paid yet' : 'Done') : yes.length ? (mine.length ? 'Building' : 'Accepted') : offers.length ? 'Waiting for their answer' : 'New', n = w.length + q + mine.filter((t) => t.stage === 'waiting').length;
    return { stage, need: n, next: n ? (w.length ? `Your yes on the ${w[0].kind}${n > 1 ? ` and ${n - 1} more` : ''}` : q ? 'Say where the agreed work goes' : 'Your yes on finished work') : late ? `${late.number} was due ${day(late.due, 'en')}` : mine.length ? `${mine.length} ${mine.length === 1 ? 'job' : 'jobs'} in the pipeline` : p.finished ? (due ? `${due.number} is due ${day(due.due, 'en')}` : 'Nothing left to do') : yes.length ? 'Tell Claude when it’s finished' : offers.length ? 'Tell Claude when they accept' : 'Ask Claude for a proposal' };
  }
}
module.exports = { Flow, deposit };
