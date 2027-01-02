'use strict';
// Many agents at the same time: every job gets going at once, in a copy of its own, and a number in settings.json holds the rest back. Run it with: node rust/test/run.js many
const assert = require('assert'), cp = require('child_process'), fs = require('fs'), os = require('os'), path = require('path'), { Runner } = require('../src/runner'), store = require('../src/store');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'many-')), repo = path.join(tmp, 'repo'), root = path.join(tmp, 'root'), git = (...a) => cp.execFileSync('git', ['-C', repo, ...a], { encoding: 'utf8' }).trim(), wait = (n) => new Promise((r) => setTimeout(r, n));
const till = async (f, what) => { for (let i = 0; i < 1600; i++) { let v; try { v = f(); } catch {} if (v) return v; await wait(25); } throw new Error('stuck: ' + what); };
(async () => {
  fs.mkdirSync(repo); store.ensure(root); const atOnce = (n) => fs.writeFileSync(path.join(root, 'settings.json'), JSON.stringify({ agent: 'claude', atOnce: n })); atOnce(0);
  cp.execFileSync('git', ['init', '-q', '-b', 'main', repo]); git('config', 'user.email', 'a@b.c'); git('config', 'user.name', 'T'); git('config', 'core.autocrlf', 'false'); fs.writeFileSync(path.join(repo, 'page.txt'), 'one\n'); git('add', '-A'); git('commit', '-qm', 'first');
  const r = new Runner(root); let now = 0, most = 0, open = false; r.every = 25; r.online = { repo: () => '', site: async () => '', checks: async () => [] };
  r.claude = async (t, j, wd, mode, allow, n, p) => { now++; most = Math.max(most, now); while (!open) await wait(20); now--; if (mode === 'acceptEdits') { fs.writeFileSync(path.join(wd, path.basename(wd) + '.txt'), 'mine'); return { text: 'Done.' }; } return { text: /You are QA/.test(p) ? 'VERDICT: PASS' : '# Plan' }; };
  const add = (n) => Array.from({ length: n }, (_, i) => r.create({ project: 'P', folder: repo, text: 'Part ' + i }).id), l = add(12); await till(() => now === 12, 'twelve at once, ' + now); open = true;
  for (const id of l) { await till(() => r.read(id).stage === 'waiting', id + ' ' + JSON.stringify(r.read(id))); const c = JSON.parse(fs.readFileSync(path.join(root, 'approvals', 'waiting', id + '.json'), 'utf8')); assert.deepEqual(c.files, [id + '.txt']); } console.log('ok   twelve agents at the same time, each in its own copy with only its own work');
  atOnce(3); open = false; most = 0; const m = add(7); await till(() => now === 3, 'three'); await wait(500); assert.equal(most, 3); assert.equal(m.filter((id) => r.read(id).stage === 'heard').length, 4); open = true; for (const id of m) await till(() => r.read(id).stage === 'waiting', id); assert(most <= 3); console.log('ok   with a number in settings.json the rest wait their turn');
  r.stopAll(); await wait(300); fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5 }); process.exit(0);
})().catch((e) => { console.error('FAIL', e); process.exit(1); });
