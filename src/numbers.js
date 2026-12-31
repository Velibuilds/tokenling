'use strict';
// Document numbers, counted here on this computer: INV-2027-001, one row per business, kind and year. And sums, in whole cents (or fils).
const fs = require('fs'), path = require('path');
const PRE = { proposal: 'PRO', quote: 'QUO', agreement: 'AGR', change: 'CHG', invoice: 'INV', receipt: 'REC' };
const PLACES = { KWD: 3, BHD: 3, OMR: 3, JPY: 0 }, unit = (c) => 10 ** (PLACES[c] ?? 2), cents = (n, c) => { const v = Number(n || 0); if (!Number.isFinite(v)) throw new Error('Not a number: ' + n); return Math.round(v * unit(c) + (v < 0 ? -1e-7 : 1e-7)); };
const plain = (n, c) => n / unit(c), money = (n, c) => `${new Intl.NumberFormat('en-US', { minimumFractionDigits: n % unit(c) ? PLACES[c] ?? 2 : 0, maximumFractionDigits: PLACES[c] ?? 2 }).format(plain(n, c))} ${c}`;
// net is before tax, total is what they pay.
function sums(d) { const c = d.currency, net = (Array.isArray(d.items) ? d.items : []).reduce((a, i) => a + cents((i.qty ?? 1) * i.rate, c), 0) - cents(d.discount, c), tax = Math.round((net * (d.tax || 0)) / 100); return { net, tax, total: net + tax - cents(d.paid, c) }; }

class Numbers {
  // dir(business): the folder of that business. used(business): numbers that its documents already have.
  constructor({ dir, used = () => [] }) { Object.assign(this, { dir, used }); }
  file(b) { return path.join(this.dir(b), 'numbers.json'); }
  // A list that can't be read stops here. Starting again at 1 would give a number out twice.
  read(b) { let s; try { s = fs.readFileSync(this.file(b), 'utf8'); } catch (e) { if (e.code === 'ENOENT') return {}; throw e; } try { return JSON.parse(s); } catch { throw new Error('The list of numbers can’t be read: ' + this.file(b)); } }
  put(b, l) { fs.mkdirSync(this.dir(b), { recursive: true }); fs.writeFileSync(this.file(b) + '.new', JSON.stringify(l, null, 2)); fs.renameSync(this.file(b) + '.new', this.file(b)); }
  // The next one, for this document. Asked again for the same document, it gives the same number.
  take(b, kind, date, id) { const pre = PRE[kind] + '-' + String(date).slice(0, 4) + '-', l = this.read(b), had = Object.keys(l).find((n) => n.startsWith(pre) && l[n] === id); if (had) return had; let n = 0; for (const x of [...Object.keys(l), ...this.used(b)]) if (x.startsWith(pre) && /^\d+$/.test(x.slice(pre.length))) n = Math.max(n, +x.slice(pre.length)); const no = pre + String(n + 1).padStart(3, '0'); this.put(b, { ...l, [no]: id }); return no; }
  // One that you gave yourself.
  claim(b, no, id) { const l = this.read(b); if (l[no] && l[no] !== id) throw new Error(`${no} is already used for another document`); if (!l[no]) this.put(b, { ...l, [no]: id }); }
}
module.exports = { Numbers, PRE, unit, cents, plain, money, sums };
