'use strict';
// Official numbers from your studio panel, through the connection Claude Code already has to it (an MCP server with a web address).
// Which server is said in the brand's file ("panel": "name"). The key stays in Claude Code's own settings: it is read when needed, never copied or logged.
const fs = require('fs'), os = require('os'), path = require('path');
const bare = (s) => String(s || '').toLowerCase().normalize('NFKC').replace(/[^\p{L}\p{N}]+/gu, ' ').trim(), day = 864e5;
const TOOL = { proposal: ['create_proposal', 'PRO', 'valid', 'valid_days', 30], quote: ['create_quote', 'QUO', 'valid', 'valid_days', 30], invoice: ['create_invoice', 'INV', 'due', 'due_days', 14] };

class Panel {
  constructor(server, { config = path.join(os.homedir(), '.claude.json'), fetch: get = fetch } = {}) { Object.assign(this, { server, config, get }); }
  where() { let c; try { c = JSON.parse(fs.readFileSync(this.config, 'utf8')).mcpServers[this.server]; } catch {} if (!c || !/^https:\/\//.test(c.url || '')) throw new Error('Claude Code isn’t connected to the panel'); return c; }
  async call(name, args) {
    const c = this.where(); let r; try { r = await this.get(c.url, { method: 'POST', redirect: 'error', signal: AbortSignal.timeout(30000), headers: { ...c.headers, 'content-type': 'application/json', accept: 'application/json, text/event-stream' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name, arguments: args } }) }); } catch { throw new Error('The panel can’t be reached'); }
    if (r.status === 401) throw new Error('The panel didn’t accept the key'); if (!r.ok) throw new Error(`The panel isn’t working right now (error ${r.status})`);
    const o = await r.json(), t = o.result && (o.result.content || []).map((x) => x.text || '').join('\n'); if (!t || o.result.isError) throw new Error('The panel said: ' + String(t || (o.error && o.error.message) || 'nothing').split('\n')[0].slice(0, 200)); return t;
  }
  items(d) { return (Array.isArray(d.items) ? d.items : []).filter((i) => Number(i.rate) > 0).map((i) => ({ description: [i.name, i.note].filter(Boolean).join(': ').slice(0, 300), qty: Number(i.qty ?? 1), rate: Number(i.rate) })); }
  args(d, id) { const [, , field, days, usual] = TOOL[d.kind], n = d[field] ? Math.round((Date.parse(d[field]) - Date.parse(d.date)) / day) : usual; return { client_id: id, items: this.items(d), tax_rate: d.tax, [days]: n > 0 ? n : usual }; }
  // Asks the panel what it would do. Changes nothing there.
  async preview(d, id) {
    const t = await this.call(TOOL[d.kind][0], this.args(d, id)); if (!/Nothing has been changed/.test(t)) throw new Error('The panel said: ' + t.split('\n')[0].slice(0, 200));
    const m = /^Total:? ([A-Z]{3}) (-?[\d.]+)$/m.exec(t), sub = this.items(d).reduce((a, i) => a + i.qty * i.rate, 0), total = sub * (1 + (d.tax || 0) / 100);
    if (!m || Math.abs(Number(m[2]) - total) > 0.011) throw new Error('The panel gets a different total' + (m ? `: ${m[1]} ${m[2]}` : '')); if (m[1] !== d.currency) throw new Error(`This client pays in ${m[1]} in the panel, and this says ${d.currency}`); if (/internal venture/.test(t)) throw new Error('The panel has this client as one of your own ventures, which are never invoiced');
  }
  // Is everything there to take a number? Gives the client's id, or says it is new.
  async check(d) {
    if (!TOOL[d.kind]) throw new Error('The panel has no numbers for this'); if (d.discount || d.paid) throw new Error('The panel can’t hold a discount or an earlier payment. Make this one there and say its number'); if (!this.items(d).length) throw new Error('There is no amount in it');
    const name = String(d.client.name).trim(), rows = (await this.call('list_clients', { q: name })).split('\n').map((l) => /^(.+?)(?: \((.+)\))? · \S+ · (?:external|internal) · .*id=([0-9a-f-]{36})$/.exec(l.trim())).filter(Boolean), same = rows.filter((r) => [r[1], r[2]].some((x) => x && bare(x) === bare(name)));
    if (same.length > 1 || (!same.length && rows.length)) throw new Error('Not sure which client this is in the panel: ' + rows.slice(0, 4).map((r) => r[1]).join(', ') + '. Say the exact name');
    if (!same.length) return { id: '', fresh: true, email: '' }; const id = same[0][3]; await this.preview(d, id); const e = /^(?:email|contact)\b.*?([\w.+-]+@[\w-]+(?:\.[\w-]+)+)/im.exec(await this.call('get_client', { client_id: id })); return { id, fresh: false, email: e ? e[1] : '' };
  }
  // Takes the next number. It is used up for good, so this only runs after your yes. sure() is called just before the one step that can't be undone.
  async take(d, sure = () => {}) {
    let { id, fresh } = await this.check(d); if (fresh) { const t = await this.call('create_client', { name: String(d.client.name).trim(), currency: d.currency, ...(d.client.email ? { email: d.client.email } : {}) }), m = /id=([0-9a-f-]{36})/.exec(t); if (!m) throw new Error('The panel said: ' + t.split('\n')[0].slice(0, 200)); id = m[1]; await this.preview(d, id); }
    sure(); const t = await this.call(TOOL[d.kind][0], { ...this.args(d, id), confirm: true }), m = new RegExp(`\\b${TOOL[d.kind][1]}-\\d+\\b`).exec(t); if (!m) throw new Error('The panel said: ' + t.split('\n')[0].slice(0, 200)); return m[0];
  }
}
module.exports = { Panel };
