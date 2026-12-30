'use strict';
// WhatsApp messages, without touching WhatsApp: Windows keeps the notifications it shows, and only the chats you picked are read from there.
// Your own replies and chats that are open in front of you make no notification, so what comes in is a hint, never an agreement.
const fs = require('fs'), path = require('path'), crypto = require('crypto');
const STORE = () => process.env.TOKENLING_NOTIFICATIONS || path.join(process.env.LOCALAPPDATA || '', 'Microsoft', 'Windows', 'Notifications', 'wpndatabase.db');
const plain = (s) => s.replace(/<[^>]*>/g, '').replace(/&#x([0-9a-f]+);/gi, (_m, h) => String.fromCodePoint(parseInt(h, 16))).replace(/&#(\d+);/g, (_m, n) => String.fromCodePoint(+n)).replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, '&').replace(/\s+/g, ' ').trim();
const EMPTY = /^(\d+ (new )?messages?|checking for new messages|.{0,3}(incoming|missed|ongoing) (voice|video|group)? ?call.*)$/i, when = (t) => Number(BigInt(t) / 10000n) - 11644473600000;
const base = (n) => n.replace(/\s*\(\d+ (new )?messages?\)$/i, '').trim();
class WhatsApp {
  // chats(): the names you picked. root: where picked messages wait until they are read.
  constructor({ root, chats, store = STORE }) { Object.assign(this, { root, chats, store }); this.names = new Set(); this.from = Date.now(); this.had = new Set(); }
  dir(...a) { return path.join(this.root, 'meetings', 'whatsapp', ...a); }
  found() { return fs.existsSync(this.store()); }
  notes() {
    const { DatabaseSync } = require('node:sqlite'), db = new DatabaseSync(this.store(), { readOnly: true });
    try { const q = db.prepare("select n.Id id, n.Payload p, n.ArrivalTime a from Notification n join NotificationHandler h on h.RecordId = n.HandlerId where h.PrimaryId like '%.WhatsAppDesktop%' and n.Type = 'toast' order by n.ArrivalTime"); q.setReadBigInts(true);
      return q.all().map((r) => { const l = [...Buffer.from(r.p || []).toString('utf8').matchAll(/<text\b[^>]*>([\s\S]*?)<\/text>/g)].map((m) => plain(m[1])).filter(Boolean); return { key: r.id + '-' + r.a, at: when(r.a), chat: base(l[0] || ''), text: l.slice(1).join(' ') }; }).filter((n) => n.chat && n.text && !EMPTY.test(n.text)); } finally { db.close(); }
  }
  // Called every few seconds. From chats you didn't pick only the name is remembered, until Tokenling closes, so you can pick it.
  look(names = false) {
    const want = this.chats(); if ((!want.length && !names) || !this.found()) return; let l; try { l = this.notes(); this.error = ''; } catch (e) { this.error = e.message; return; }
    for (const n of l) { this.names.add(n.chat); if (this.had.has(n.key)) continue; this.had.add(n.key); if (n.at < this.from || !want.includes(n.chat)) continue; const o = this.open(n.chat); if (o.lines.some((x) => x.key === n.key)) continue; o.lines.push(n); o.last = Date.now(); this.keep(o); }
  }
  file(chat) { return this.dir('now-' + crypto.createHash('sha1').update(chat).digest('hex').slice(0, 12) + '.json'); }
  open(chat) { try { return JSON.parse(fs.readFileSync(this.file(chat), 'utf8')); } catch { return { chat, first: Date.now(), last: Date.now(), lines: [] }; } }
  keep(o) { fs.mkdirSync(this.dir(), { recursive: true }); fs.writeFileSync(this.file(o.chat), JSON.stringify(o)); }
  // A chat that has been quiet for five minutes, or going for an hour, is read in one go.
  finished(now = Date.now()) {
    let l = []; try { l = fs.readdirSync(this.dir()); } catch { return []; }
    for (const n of l) if (n.startsWith('now-')) try { const o = JSON.parse(fs.readFileSync(this.dir(n), 'utf8')); if (now - o.last > 5 * 6e4 || now - o.first > 36e5) fs.renameSync(this.dir(n), this.dir('read-' + o.lines[0].key.replace(/\W/g, '') + '.json')); } catch {}
    try { l = fs.readdirSync(this.dir()); } catch {} return l.filter((n) => n.startsWith('read-')).map((n) => { try { const o = JSON.parse(fs.readFileSync(this.dir(n), 'utf8')); return { id: 'whatsapp-' + n.slice(5, -5), title: 'WhatsApp ' + o.chat, at: o.lines[0].at, exact: true, chat: true, text: o.lines.map((x) => `[${new Date(x.at).toTimeString().slice(0, 5)}] ${o.chat}: ${x.text}`).join('\n') }; } catch { return null; } }).filter(Boolean);
  }
  drop(id) { if (/^whatsapp-\w+$/.test(id)) fs.rmSync(this.dir('read-' + id.slice(9) + '.json'), { force: true }); }
}
// Opens the chat with the words typed in. Sending is your press, in WhatsApp.
const digits = (s) => String(s || '').replace(/[٠-٩]/g, (c) => c.charCodeAt(0) - 0x660).replace(/[۰-۹]/g, (c) => c.charCodeAt(0) - 0x6f0);
const phone = (s) => { const d = digits(s).trim().replace(/^00/, '+'), n = d.replace(/\D/g, ''); return d.startsWith('+') && n.length >= 8 && n.length <= 15 ? n : ''; };
const link = (to, text) => `whatsapp://send?phone=${to}&text=${encodeURIComponent([...String(text)].slice(0, 3000).join('').toWellFormed())}`;
module.exports = { WhatsApp, phone, digits, link };
