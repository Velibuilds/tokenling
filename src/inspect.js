'use strict';
// What can be known about a project without an opinion. It reads your folder and never writes in it: building and opening the project
// happens in a throwaway copy, without your .env files, so nothing there can reach your real accounts or data.
const fs = require('fs'), os = require('os'), path = require('path'), { spawn, execFile } = require('child_process'), { git } = require('./projects'), { find } = require('./agents');
const lines = (s) => String(s || '').split('\n').filter(Boolean), plain = (s) => String(s || '').replace(/\x1b\[[0-9;?]*[A-Za-z]/g, ''), readJson = (f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return null; } };
const KEEP = /^(path|pathext|systemroot|systemdrive|windir|comspec|temp|tmp|userprofile|homedrive|homepath|home|appdata|localappdata|programfiles.*|programdata|number_of_processors|processor_.*|os|lang|shell)$/i;
const env = (o) => ({ ...Object.fromEntries(Object.entries(process.env).filter(([k]) => KEEP.test(k))), CI: '1', BROWSER: 'none', NEXT_TELEMETRY_DISABLED: '1', npm_config_update_notifier: 'false', ...o });
const kill = (c) => new Promise((ok) => { if (!c || c.exitCode !== null) return ok(); if (process.platform === 'win32') execFile('taskkill', ['/pid', String(c.pid), '/T', '/F'], { windowsHide: true }, () => ok()); else { try { process.kill(-c.pid, 'SIGKILL'); } catch { c.kill('SIGKILL'); } ok(); } });
// npm is a script. It is started with node directly, so no shell is involved.
function npm() { const n = find('node'), d = n && path.dirname(fs.realpathSync(n[0])), l = d ? [path.join(d, 'node_modules', 'npm', 'bin', 'npm-cli.js'), path.join(d, '..', 'lib', 'node_modules', 'npm', 'bin', 'npm-cli.js')] : [], f = l.find((x) => fs.existsSync(x)); return f ? [n[0], f] : null; }
function step(cmd, args, cwd, ms, job, o) { return new Promise((ok) => { const c = spawn(cmd[0], [...cmd.slice(1), ...args], { cwd, env: env(o), windowsHide: true, detached: process.platform !== 'win32', stdio: ['ignore', 'pipe', 'pipe'] }); let out = '', late = false; job.child = { kill: () => kill(c) }; const t = setTimeout(() => { late = true; kill(c); }, ms), add = (d) => { out = (out + d).slice(-6000); }; c.stdout.on('data', add); c.stderr.on('data', add); c.on('error', (e) => { clearTimeout(t); ok({ ok: false, out: e.message }); }); c.on('close', (code) => { clearTimeout(t); job.child = null; ok({ ok: code === 0, late, out: plain(out) }); }); }); }

// Git, the README, the last online build, and packages that fell behind.
async function facts(dir, tools = {}) {
  const run = tools.run || ((c, a, ms = 20000) => new Promise((ok) => execFile(c, a, { cwd: dir, timeout: ms, windowsHide: true, maxBuffer: 1 << 24 }, (_e, out) => ok(String(out || ''))))), g = (...a) => git(dir, ['--no-optional-locks', ...a]).catch(() => ''), pkg = readJson(path.join(dir, 'package.json')) || {}, deps = { ...pkg.dependencies, ...pkg.devDependencies };
  const [st, remote, branches, ahead, when] = await Promise.all([g('status', '--porcelain'), g('remote'), g('for-each-ref', 'refs/heads', '--format=%(refname:short)|%(committerdate:unix)|%(HEAD)'), g('log', '--branches', '--not', '--remotes', '--oneline', '-n', '200'), g('log', '-1', '--format=%cI')]);
  const url = remote ? await g('remote', 'get-url', lines(remote)[0]) : '', o = { unsaved: lines(st).length, online: !!remote, unpushed: remote ? lines(ahead).length : null, lastSave: when, oldBranches: lines(branches).map((l) => l.split('|')).filter(([, t, h]) => h !== '*' && Date.now() / 1000 - t > 45 * 86400).map((x) => x[0]).slice(0, 20), readme: fs.readdirSync(dir).some((n) => /^readme/i.test(n)), scripts: Object.keys(pkg.scripts || {}), uses: Object.keys(deps).filter((k) => /^(next|react|vue|svelte|astro|vite|expo|electron|tailwindcss|@angular\/core)$/.test(k)) };
  if (/github\.com/.test(url)) { try { const l = JSON.parse(await run('gh', ['run', 'list', '-L', '1', '--json', 'conclusion,status,workflowName,createdAt'])); if (l[0]) o.onlineBuild = `${l[0].conclusion || l[0].status}, ${l[0].workflowName}, ${l[0].createdAt.slice(0, 10)}`; } catch {} try { const h = JSON.parse(await run('gh', ['repo', 'view', '--json', 'homepageUrl'])).homepageUrl; if (/^https:\/\//.test(h)) o.site = h; } catch {} }
  return o;
}

// Builds and opens the last saved version in a copy. view(url) takes the pictures. Resolves with what happened, in words.
async function open(dir, { copy, view, job = {}, site = '', on = () => {} }) {
  const pkg = readJson(path.join(dir, 'package.json')), s = (pkg && pkg.scripts) || {}, deps = pkg ? { ...pkg.dependencies, ...pkg.devDependencies } : {}, o = {}, look = async (u) => { on('Opening it'); try { o.pages = await view(u); o.opened = u.startsWith('file:') ? 'the page in the folder' : u; } catch (e) { o.notOpened = String(e.message).slice(0, 200); } };
  if (!s.dev && !s.build && !s.start) { const f = ['index.html', 'public/index.html'].map((x) => path.join(dir, x)).find((x) => fs.existsSync(x)); if (site) await look(site); else if (f) await look(require('url').pathToFileURL(f).href); else o.notOpened = 'there is no web page in it that starts by itself'; return o; }
  const n = npm(); if (!n || deps.electron || deps.expo) { if (site) await look(site); else o.notOpened = !n ? 'npm wasn’t found' : `it is ${deps.expo ? 'a phone' : 'a desktop'} app, not a web page`; return o; }
  let server = null; try {
    fs.rmSync(copy, { recursive: true, force: true, maxRetries: 3 }); fs.mkdirSync(path.dirname(copy), { recursive: true }); on('Making a copy to try'); await git(dir, ['clone', '-q', '--no-hardlinks', '--depth', '1', require('url').pathToFileURL(dir).href, copy], 120000);
    for (const f of await git(copy, ['ls-files']).then(lines, () => [])) if (/(^|\/)\.env(\.|$)/.test(f) && !/example|sample|template/i.test(f)) fs.rmSync(path.join(copy, f), { force: true });
    on('Installing its packages'); const lock = fs.existsSync(path.join(copy, 'package-lock.json')), i = await step(n, [lock ? 'ci' : 'install', '--ignore-scripts', '--no-audit', '--no-fund', ...(lock ? [] : ['--no-package-lock'])], copy, 3e5, job); if (job.stop) return o;
    if (!i.ok) { o.install = 'failed: ' + i.out.slice(-600); if (site) await look(site); return o; }
    if (s.build) { on('Building it'); const b = await step(n, ['run', 'build'], copy, 3e5, job); o.build = b.ok ? 'works' : (b.late ? 'took longer than five minutes. ' : 'failed without the .env files: ') + b.out.slice(-900); if (job.stop) return o; }
    const how = s.dev ? 'dev' : 'start'; if (!s[how]) { if (site) await look(site); return o; } on('Starting it'); const port = 4300 + Math.floor(Math.random() * 600);
    server = spawn(n[0], [...n.slice(1), 'run', how], { cwd: copy, env: env({ PORT: String(port) }), windowsHide: true, detached: process.platform !== 'win32', stdio: ['ignore', 'pipe', 'pipe'] }); job.child = { kill: () => kill(server) };
    const u = await new Promise((ok) => { let out = ''; const t = setTimeout(() => ok(''), 60000), add = (d) => { out = plain(out + d).slice(-8000); const m = /https?:\/\/(?:localhost|127\.0\.0\.1|\[::1\]):\d+[^\s"')]*/.exec(out); if (m) { clearTimeout(t); setTimeout(ok, 2500, m[0]); } }; server.stdout.on('data', add); server.stderr.on('data', add); server.on('error', () => ok('')); server.on('close', () => { clearTimeout(t); if (!/https?:\/\/(localhost|127|\[)/.test(out)) o.start = 'stopped by itself: ' + out.slice(-500); ok(''); }); });
    if (u) await look(u); else if (site) await look(site); else o.notOpened = o.start || 'it didn’t start within a minute';
  } catch (e) { o.notOpened = String(e.message).slice(0, 200); } finally { await kill(server); job.child = null; await new Promise((r) => setTimeout(r, 400)); try { fs.rmSync(copy, { recursive: true, force: true, maxRetries: 8, retryDelay: 300 }); } catch {} }
  return o;
}
module.exports = { facts, open, env };
