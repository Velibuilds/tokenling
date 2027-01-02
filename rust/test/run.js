'use strict';
// The app's own runner tests, with the Rust runner doing the work. First: cargo build --bins (in rust/engine). Then: node rust/test/run.js live, or engine. Live takes long: live 1 and live 2 are its two halves, for side by side.
const fs = require('fs'), os = require('os'), path = require('path'), { spawnSync } = require('child_process');
const which = process.argv[2] || 'live', win = process.platform === 'win32', top = path.join(__dirname, '..', '..'), T = fs.mkdtempSync(path.join(os.tmpdir(), 'rust-run-')), at = (...p) => path.join(T, ...p);
fs.cpSync(path.join(top, 'src'), at('src'), { recursive: true }); fs.cpSync(path.join(top, 'test'), at('test'), { recursive: true });
if (which === 'many') fs.copyFileSync(path.join(__dirname, 'many.test.js'), at('test', 'many.test.js'));
fs.renameSync(at('src', 'runner.js'), at('src', 'runner-electron.js'));
for (const f of ['runner.js', 'stand-in-agent.js']) fs.copyFileSync(path.join(__dirname, f), at('src', f));
const env = { ...process.env, HALF: process.argv[3] || '', ...(which === 'many' ? {} : { TOKENLING_AT_ONCE: '4' }), RUST_RUNNER: path.join(top, 'rust', 'engine', 'target', 'debug', 'runner' + (win ? '.exe' : '')) };
// This one is written for a Mac or Linux and uses /tmp. On Windows it gets a folder of its own instead.
if (which === 'engine' && win) {
  const t = T.replace(/\\/g, '/') + '/t', home = at('t', 'home'); fs.mkdirSync(home, { recursive: true });
  for (const n of ['engine.test.js', 'stand-in-claude.js']) {
    let s = fs.readFileSync(at('test', n), 'utf8').split('/tmp/').join(t + '/').split("t/stand-in-claude'").join("t/stand-in-claude.js'");
    s = s.replace('cp.execSync(c,{cwd:d,', "cp.execSync(c,{shell:'C:/Program Files/Git/bin/bash.exe',cwd:d,");
    s = s.replace('r2.stop(l[0]);r2.stopAll();', 'r2.stopBoth(l[0]);'); // the app does both in the same instant, with no gap for the next job
    fs.writeFileSync(at('test', n), s);
  }
  fs.writeFileSync(at('t', 'gitcfg'), '[user]\n\tname = T\n\temail = a@b.c\n[core]\n\tautocrlf = false\n');
  Object.assign(env, { USERPROFILE: home, HOME: home, GIT_CONFIG_GLOBAL: at('t', 'gitcfg') });
}
// The app writes the Undo card and says the job is over in the same instant. Rust does it in the same order, a moment apart, so the test waits for the second one.
if (which === 'live') {
  const f = at('test', 'live.test.js'), old = 'assert.equal(calls, 1);'; let t = fs.readFileSync(f, 'utf8').replace(/\r\n/g, '\n'); if (t.split(old).length !== 2) throw new Error('live.test.js changed: look at this line again');
  // The wait for an online build ends after 100 looks' time. At 25 ms a look that is 2.5 seconds, and this bridge can hold everything up for that long.
  const look = 'every = 25'; if (t.split(look).length !== 2) throw new Error('live.test.js changed: look at the interval again');
  // Joined with a newer main version by an agent: here your one yes still counts, so that case is replaced by the ones in joined.js.
  const asks = '  async \'the same line changed elsewhere: an agent joins both, then you are asked again\'() {', from = t.indexOf(asks), to = t.indexOf('\n  },', from), end = t.indexOf('\n};\n(async', to); if (from < 0 || to < 0 || end < 0) throw new Error('live.test.js changed: look at the joined case again');
  fs.copyFileSync(path.join(__dirname, 'joined.js'), at('test', 'joined.js')); t = t.slice(0, from) + t.slice(to + 5, end) + "\n  ...require('./joined')({ setup, assert, git, wait })," + t.slice(end);
  fs.writeFileSync(f, t.replace(old, "await x.till(() => calls === 1, 'the signal that it is over');").replace(look, 'every = 150'));
}
const r = spawnSync(process.execPath, ['--no-warnings', at('test', which + '.test.js')], { cwd: T, env, stdio: 'inherit', timeout: 400000, windowsHide: true });
try { fs.rmSync(T, { recursive: true, force: true, maxRetries: 5 }); } catch {}
process.exit(r.status ?? 1);
