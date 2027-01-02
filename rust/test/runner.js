'use strict';
// Stands in for src/runner.js while the app's own tests run, and hands everything to the Rust runner. Nothing in the app uses it.
const fs = require('fs'), os = require('os'), path = require('path'), { spawn } = require('child_process'), real = require('./runner-electron.js');
const nap = new Int32Array(new SharedArrayBuffer(4)), kids = new Set();
const put = (f, v) => { fs.writeFileSync(f + '.tmp', JSON.stringify(v ?? null)); fs.renameSync(f + '.tmp', f); };
process.on('exit', () => { for (const k of kids) k.kill(); });

class Runner {
  constructor(root) { this.root = root; this.every = 15000; this.n = 0; }
  // Started at the first call, so a test can still swap parts of it.
  up() {
    if (this.kid) return;
    const d = this.rpc = fs.mkdtempSync(path.join(os.tmpdir(), 'rpc-')), own = (k) => Object.hasOwn(this, k);
    for (const x of ['in', 'out', 'ask', 'reply']) fs.mkdirSync(path.join(d, x));
    const env = { ...process.env, TOKENLING_RPC: d }; if (own('claude')) env.TOKENLING_CLAUDE = path.join(__dirname, 'stand-in-agent.js');
    this.kid = spawn(process.env.RUST_RUNNER, [this.root, d, String(this.every), own('online') ? 'js' : 'gh'], { windowsHide: true, stdio: ['ignore', 'ignore', 'inherit'], env });
    kids.add(this.kid); this.kid.on('exit', (c) => { if (c) console.error('the Rust runner ended', c); });
    const seen = new Set();
    setInterval(() => {
      for (const f of fs.readdirSync(path.join(d, 'ask'))) {
        if (!f.endsWith('.json') || seen.has(f)) continue;
        seen.add(f); const q = JSON.parse(fs.readFileSync(path.join(d, 'ask', f), 'utf8'));
        this.reply(q.what, q.a).then((v) => put(path.join(d, 'reply', f), v), (e) => { if (e.message !== 'died') console.error('stand-in', e); });
      }
    }, 4);
  }
  async reply(what, a) {
    if (what === 'checks') { try { return await this.online.checks(...a); } catch { return null; } } // GitHub said nothing
    if (['repo', 'site'].includes(what)) return this.online[what](...a);
    if (what === 'over') return this.over && void this.over(a[0]);
    if (what === 'claude') return this.claude(null, null, ...a);
    const [n, t] = a, wd = this.copy(t.id);
    if (n === 'newest' && Object.hasOwn(this, n)) await this.newest(wd);
    if (['commit', 'landed'].includes(n) && Object.hasOwn(this, n)) await this[n](t, wd);
    if (n === 'moving' && Object.hasOwn(this, 'save')) this.save(t, { moving: true });
    return null;
  }
  async newest() { return []; }
  save(t) { return t; }
  send(o) { this.up(); const f = String(++this.n).padStart(6, '0') + '.json'; put(path.join(this.rpc, 'in', f), o); return path.join(this.rpc, 'out', f); }
  now(o) {
    const f = this.send(o);
    for (let i = 0; i < 8000; i++) { if (fs.existsSync(f)) { const r = JSON.parse(fs.readFileSync(f, 'utf8')); if (r.e) throw new Error(r.e); return r.v; } Atomics.wait(nap, 0, 0, 3); }
    throw new Error('no answer from the Rust runner: ' + JSON.stringify(o));
  }
  read(id) { return JSON.parse(fs.readFileSync(path.join(this.root, 'tasks', id + '.json'), 'utf8')); }
  copy(id) { const t = this.read(id); return t.dir || path.join(this.root, 'work', id); }
  create(o) { return this.now({ do: 'create', ...o }); }
  stop(id) { return this.now({ do: 'stop', id }); }
  stopBoth(id) { this.now({ do: 'stopBoth', id }); }
  stopAll() { if (this.kid) this.now({ do: 'stopAll' }); }
  recover() { this.now({ do: 'recover' }); }
  next() { this.now({ do: 'next' }); }
  carryOn(id) { return this.now({ do: 'carryOn', id }); }
  reopen(id) { return this.now({ do: 'reopen', id }); }
  undo(id) { return this.now({ do: 'undo', id }); }
  already() { this.now({ do: 'already' }); }
  add(id, text) { return this.now({ do: 'add', id, text }); }
  note() {}
  async answered(id) { const f = this.send({ do: 'answered', id }); for (let i = 0; i < 4000 && !fs.existsSync(f.replace(/json$/, 'begun')); i++) Atomics.wait(nap, 0, 0, 3);
    for (let i = 0; i < 12000 && !fs.existsSync(f); i++) await new Promise((r) => setTimeout(r, 4)); }
  get live() { const r = this; return { get size() { return r.now({ do: 'live' }); }, has: (id) => ['heard', 'planned', 'working', 'qa'].includes(r.read(id).stage) }; }
}
module.exports = { ...real, Runner };
