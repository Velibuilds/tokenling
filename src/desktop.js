'use strict';
// What the Claude and Music cards need from the computer. Carried over from PixelWidgets.
const { spawn } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const FAKE = process.env.TOKENLING_HELPER; // tests replace the Windows scripts with this
const isDir = (p) => { try { return !!p && fs.statSync(p).isDirectory(); } catch { return false; } };

function run(script, args, onLine, onEnd) {
  if (!FAKE && process.platform !== 'win32') return null;
  const c = FAKE ? spawn('node', [FAKE, script, ...args]) : spawn('powershell.exe', ['-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'win', script + '.ps1'), ...args], { windowsHide: true });
  let buf = ''; c.stdout.setEncoding('utf8');
  c.stdout.on('data', (d) => { buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i).trim(); buf = buf.slice(i + 1); if (l) { let o; try { o = JSON.parse(l); } catch { continue; } onLine(o); } } });
  c.stderr.on('data', (d) => console.error(script + ':', String(d).trim())); c.stdin.on('error', () => {}); c.on('error', (e) => console.error(script + ':', e.message)); c.on('close', () => onEnd && onEnd());
  return c;
}
function oldSettings() { // the choices already made in PixelWidgets, read only
  try { const o = JSON.parse(fs.readFileSync(path.join(process.env.APPDATA || '', 'PixelWidgets', 'config.json'), 'utf8')); return { name: o.name, projectsRoot: o.projects_root, project: o.project }; } catch { return {}; }
}
const projectsRoot = (cfg) => [cfg.projectsRoot, path.join(os.homedir(), 'orca'), 'C:\\Projects\\Apps', 'C:\\Projects'].find(isDir) || '';
function listProjects(root) {
  const git = [], plain = [];
  for (const d of [root, path.join(root, 'workspaces'), path.join(root, 'projects')]) {
    let names = []; try { names = fs.readdirSync(d); } catch { continue; }
    for (const n of names) { const p = path.join(d, n); if (n.startsWith('.') || !isDir(p)) continue; (fs.existsSync(path.join(p, '.git')) ? git : plain).push(p); }
  }
  return (git.length ? git : plain).sort((a, b) => path.basename(a).localeCompare(path.basename(b), undefined, { sensitivity: 'base' })).slice(0, 45);
}
const codeLink = (folder) => 'claude://code/new' + (folder ? '?folder=' + encodeURIComponent(folder) : '');
module.exports = { run, isDir, oldSettings, projectsRoot, listProjects, codeLink };

// ---- Orca and Tailscale, through their own commands
const { execFile } = require('child_process');
const cmd = (exe, args, ms = 12000) => new Promise((ok) => execFile(exe, args, { timeout: ms, windowsHide: true, maxBuffer: 1 << 24 }, (e, out, err) => ok({ ok: !e, missing: !!e && (e.code === 'ENOENT' || /not recognized/i.test(String(err))), out: String(out || ''), err: String(err || '') })));
const first = (l) => l.find((p) => p && fs.existsSync(p)) || '';
const parse = (s) => { try { return JSON.parse(s); } catch { try { return JSON.parse(s.slice(s.indexOf('{'))); } catch { return null; } } };
// Orca's installer doesn't always put its command on the PATH, so look beside the app first. Otherwise it can be a .cmd file,
// which Windows only runs through cmd.exe. The words here are fixed, never typed text.
const orcaDirs = () => [path.join(process.env.LOCALAPPDATA || '', 'Programs', 'Orca'), 'C:\\Program Files\\Orca'];
const orcaCli = () => first(orcaDirs().map((d) => path.join(d, 'resources', 'bin', 'orca.exe')));
const orcaCmd = (args) => { if (process.env.TOKENLING_ORCA) return cmd(process.env.TOKENLING_ORCA, args); if (process.platform !== 'win32') return cmd('orca-ide', args); const e = orcaCli(); return e ? cmd(e, args) : cmd('cmd.exe', ['/d', '/c', 'orca', ...args]); };
async function orca() {
  const s = await orcaCmd(['status', '--json']); if (s.missing) return { found: false }; const j = parse(s.out), up = (j && j.result) || {};
  // Orca answers "ok" even when it is closed, so ask whether the app itself can be reached.
  if (!s.ok || !j || j.ok === false || (up.app && up.app.running === false) || (up.runtime && up.runtime.reachable === false)) return { found: true, running: false };
  // Listing tasks without a run only works inside an Orca terminal, so take the runs first, then the tasks of each.
  const l = parse((await orcaCmd(['orchestration', 'run-list', '--limit', '3', '--json'])).out), runs = l && l.result && l.result.runs;
  if (!Array.isArray(runs)) { const m = String((l && l.error && l.error.message) || ''); return { found: true, running: true, tasks: [], note: /experimental|disabled|not enabled|turn(ed)? o/i.test(m) ? 'Turn on Orchestration in Settings, Experimental' : 'Couldn’t read its jobs' }; }
  const all = await Promise.all(runs.filter((r) => /^[\w:-]+$/.test(r.id)).map(async (r) => { const t = parse((await orcaCmd(['orchestration', 'task-list', '--run', r.id, '--json'])).out); return (t && t.result && t.result.tasks) || []; }));
  return { found: true, running: true, tasks: all.flat().slice(0, 60).map((x) => ({ id: String(x.id || ''), title: String(x.title || 'Task').split('\n')[0].slice(0, 80), status: String(x.status || '') })) };
}
const orcaExe = () => first(orcaDirs().map((d) => path.join(d, 'Orca.exe')));

const tailExe = () => process.env.TOKENLING_TAILSCALE || first(['C:\\Program Files\\Tailscale\\tailscale.exe', 'C:\\Program Files (x86)\\Tailscale\\tailscale.exe']) || 'tailscale';
async function tail(port) {
  const s = await cmd(tailExe(), ['status', '--json']); if (s.missing) return { tail: 'missing' }; const j = parse(s.out); if (!j || j.BackendState !== 'Running' || !j.Self) return { tail: 'off' };
  const host = String(j.Self.DNSName || '').replace(/\.$/, ''), v = parse((await cmd(tailExe(), ['serve', 'status', '--json'])).out) || {};
  for (const [k, w] of Object.entries(v.Web || {})) if (Object.values(w.Handlers || {}).some((h) => new RegExp('(127\\.0\\.0\\.1|localhost):' + port + '/?$').test(h.Proxy || ''))) return { tail: 'on', url: 'https://' + k.replace(/:443$/, '') };
  return { tail: 'ready', host, taken: Object.keys(v.Web || {}).some((k) => k.endsWith(':443')) || !!(v.TCP && v.TCP['443']) };
}
// Private to your own devices. This never uses Funnel, which would open it to the internet.
async function tailOn(port, taken) {
  const args = ['serve', '--bg', ...(taken ? ['--https=8443'] : []), String(port)], r = await cmd(tailExe(), args, 20000), link = (r.out + r.err).match(/https:\/\/login\.tailscale\.com\/\S+/); if (r.ok) return {}; if (link) return { link: link[0] };
  if (process.platform === 'win32') { const q = (x) => "'" + x.replace(/'/g, "''") + "'"; const e = await cmd('powershell.exe', ['-NoProfile', '-Command', `Start-Process -FilePath ${q(tailExe())} -ArgumentList ${args.map(q).join(',')} -Verb RunAs -WindowStyle Hidden`], 60000); if (e.ok) return {}; }
  return { error: (r.err || r.out || 'Tailscale said no').trim().split('\n').pop().slice(0, 90) };
}
Object.assign(module.exports, { orca, orcaExe, tail, tailOn });
