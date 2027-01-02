'use strict';
// Your phone and tablet reach the cards through this. It listens on this computer only; Tailscale carries it to your own
// devices over a private, encrypted connection. A device must be paired once with the code shown on the Phone card.
const http = require('http'), fs = require('fs'), path = require('path'), crypto = require('crypto');
const { mark } = require('./looks');
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.ttf': 'font/ttf', '.png': 'image/png', '.webmanifest': 'application/manifest+json' };
const FILES = { '/index.html': 'index.html', '/place.js': 'place.js', '/app.js': 'app.js', '/home.js': 'home.js', '/more.js': 'more.js', '/chan.js': 'chan.js', '/sprites.js': 'sprites.js', '/style.css': 'style.css', '/looks.css': 'looks.css', '/tint.css': 'tint.css', '/look.js': 'look.js', '/web/web.js': 'web/web.js', '/web/qrcode.js': 'web/qrcode.js', '/web/phone.css': 'web/phone.css', '/web/phone.js': 'web/phone.js', '/web/pair.js': 'web/pair.js', '/web/manifest.webmanifest': 'web/manifest.webmanifest', '/web/icon.png': 'web/icon.png', '/fonts/pixel.ttf': '../fonts/pixel.ttf', '/fonts/mono.ttf': '../fonts/mono.ttf', '/fonts/monob.ttf': '../fonts/monob.ttf' };
const OPEN = new Set(['/style.css', '/looks.css', '/web/phone.css', '/web/pair.js', '/web/manifest.webmanifest', '/web/icon.png', '/fonts/pixel.ttf', '/fonts/mono.ttf', '/fonts/monob.ttf']);
const hash = (s) => crypto.createHash('sha256').update(s).digest('hex');
const CSP = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src 'self'; img-src 'self' data:; connect-src 'self'; manifest-src 'self'; frame-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'";

class Phone {
  constructor({ core, devices, saveDevices, api, port = 4713 }) { Object.assign(this, { core, devices, saveDevices, api, port }); this.streams = new Set(); this.newCode(); }
  newCode() { this.code = String(crypto.randomInt(0, 1e6)).padStart(6, '0'); this.until = Date.now() + 10 * 6e4; this.tries = 0; return this.code; }
  current() { if (Date.now() > this.until) this.newCode(); return { code: this.code, until: this.until, port: this.port, devices: this.devices.map((d) => ({ id: d.id, name: d.name, seen: d.seen })) }; }
  remove(id) { this.devices = this.devices.filter((d) => d.id !== id); this.saveDevices(this.devices); for (const s of this.streams) if (s.device === id) s.end(); }
  send(ch, d) { const m = `event: ${ch}\ndata: ${JSON.stringify(d)}\n\n`; for (const s of this.streams) s.write(m); }
  who(req) { const m = /(?:^|;\s*)lb=([a-f0-9]{64})/.exec(req.headers.cookie || ''); if (!m) return null; const h = hash(m[1]), d = this.devices.find((x) => x.hash === h); if (d && Date.now() - (d.seen || 0) > 36e5) { d.seen = Date.now(); this.saveDevices(this.devices); } return d || null; }
  hostOk(req) { const h = String(req.headers.host || '').toLowerCase().replace(/:\d+$/, ''); return h === 'localhost' || h === '127.0.0.1' || h.endsWith('.ts.net'); }
  listen() { this.http = http.createServer((q, r) => this.handle(q, r).catch((e) => { console.error('phone:', e.message); if (!r.headersSent) r.writeHead(500); r.end(); })); return new Promise((ok) => { this.http.on('error', (e) => { console.error('phone:', e.message); ok(false); }); this.http.listen(this.port, '127.0.0.1', () => { this.port = this.http.address().port; ok(true); }); }); }
  close() { for (const s of this.streams) s.end(); if (this.http) this.http.close(); }
  async handle(req, res) {
    const u = new URL(req.url, 'http://x'), p = u.pathname, json = (o, c = 200, h = {}) => { res.writeHead(c, { 'content-type': 'application/json', 'cache-control': 'no-store', ...h }); res.end(JSON.stringify(o)); };
    res.setHeader('x-content-type-options', 'nosniff'); res.setHeader('referrer-policy', 'no-referrer'); if (!this.hostOk(req)) return json({ error: 'Not here' }, 403);
    const me = this.who(req), file = (f, keep = 'no-cache') => { res.writeHead(200, { 'content-type': TYPES[path.extname(f)], 'content-security-policy': CSP, 'cache-control': keep }); if (f.endsWith('.html')) return void res.end(mark(fs.readFileSync(path.join(__dirname, f), 'utf8'), this.look ? this.look() : 'pixel')); fs.createReadStream(path.join(__dirname, f)).pipe(res); };
    if (req.method === 'GET') {
      if (p === '/') return file(me ? 'web/phone.html' : 'web/pair.html', 'no-store');
      if (Object.hasOwn(FILES, p)) return me || OPEN.has(p) ? file(FILES[p]) : json({ error: 'Pair first' }, 401);
      if (p === '/events') { if (!me) return json({ error: 'Pair first' }, 401); res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store', 'x-accel-buffering': 'no' }); res.device = me.id; this.streams.add(res); const beat = setInterval(() => res.write(': \n\n'), 25000); res.on('close', () => { clearInterval(beat); this.streams.delete(res); }); return void res.write(': \n\n'); }
      return json({ error: 'Not here' }, 404);
    }
    if (req.method !== 'POST' || !p.startsWith('/api/')) return json({ error: 'Not here' }, 404);
    const o = req.headers.origin; if (!o || new URL(o).host !== req.headers.host || !/^application\/json/.test(req.headers['content-type'] || '')) return json({ error: 'Not here' }, 403);
    let raw = ''; for await (const c of req) { raw += c; if (raw.length > 65536) return json({ error: 'Too long' }, 413); } let a; try { a = JSON.parse(raw || '{}'); } catch { return json({ error: 'Not here' }, 400); }
    if (p === '/api/pair') {
      if (Date.now() > this.until) this.newCode(); const given = String(a.code || ''), right = given.length === 6 && crypto.timingSafeEqual(Buffer.from(hash(given)), Buffer.from(hash(this.code)));
      if (!right) { if (++this.tries >= 5) this.newCode(); return json({ error: 'That code isn’t right. Check the Phone card on your computer.' }, 403); }
      this.newCode(); const token = crypto.randomBytes(32).toString('hex'), id = crypto.randomBytes(4).toString('hex'); this.devices = [...this.devices, { id, name: String(a.name || 'Phone').slice(0, 40), hash: hash(token), seen: Date.now() }]; this.saveDevices(this.devices); if (this.onPaired) this.onPaired();
      return json({ ok: true }, 200, { 'set-cookie': `lb=${token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=31536000${req.headers['x-forwarded-proto'] === 'https' ? '; Secure' : ''}` });
    }
    if (!me) return json({ error: 'Pair first' }, 401); const f = this.api[p.slice(5)]; if (!f || !Object.hasOwn(this.api, p.slice(5))) return json({ error: 'Not here' }, 404);
    const r = await f(a, me); json(r === undefined ? { ok: true } : r);
  }
}
module.exports = { Phone };
