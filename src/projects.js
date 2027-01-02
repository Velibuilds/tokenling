'use strict';
// The project cards: which folders belong to each, what git says, and what Claude is doing in them right now.
const fs = require('fs'), os = require('os'), path = require('path'), { execFile } = require('child_process');
const isDir = (p) => { try { return fs.statSync(p).isDirectory(); } catch { return false; } };
const CHATS = path.join(os.homedir(), '.claude', 'projects');
const file = (root) => path.join(root, 'projects', 'projects.json');
// First start: the four git projects you used Claude Code in most recently. After that the file is yours to edit.
function guess() {
  const seen = new Map(); let dirs = []; try { dirs = fs.readdirSync(CHATS, { withFileTypes: true }); } catch { return []; }
  for (const d of dirs) if (d.isDirectory()) { let best = null; try { for (const n of fs.readdirSync(path.join(CHATS, d.name))) if (n.endsWith('.jsonl')) { const f = path.join(CHATS, d.name, n), t = fs.statSync(f); if (!best || t.mtimeMs > best.at) best = { f, at: t.mtimeMs, size: t.size }; } } catch { continue; }
    const m = best && tail(best.f, best.size, 262144).match(/"cwd":\s*"((?:[^"\\]|\\.)*)"/); if (!m) continue; let c; try { c = JSON.parse('"' + m[1] + '"'); } catch { continue; } if (isDir(path.join(c, '.git')) && (seen.get(c) || 0) < best.at) seen.set(c, best.at); }
  const used = new Set(); return [...seen].sort((a, b) => b[1] - a[1]).slice(0, 4).map(([c]) => { let id = path.basename(c).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'project'; while (used.has(id)) id += '-2'; used.add(id); return { id, name: path.basename(c), folders: [c] }; });
}
const read = (root) => JSON.parse(fs.readFileSync(file(root), 'utf8').replace(/^\uFEFF/, ''));
function load(root) {
  let l = null; try { l = read(root); } catch (e) { if (e.code !== 'ENOENT') return []; }
  if (!Array.isArray(l)) { l = guess(); if (l.length) try { fs.mkdirSync(path.dirname(file(root)), { recursive: true }); fs.writeFileSync(file(root), JSON.stringify(l, null, 2), { flag: 'wx' }); } catch {} }
  return l.filter((p) => p && /^[a-z0-9-]+$/.test(p.id) && Array.isArray(p.folders)).map((p) => ({ ...p, name: p.name || p.id, kind: p.folders.some((d) => fs.existsSync(path.join(d, '.git'))) ? 'git' : 'folder' }));
}
// Orca is switched off: its projects become your own list, with the names you know. Your entries stay when they have a folder Orca didn't know, and the old file is kept.
function adopt(root, theirs) {
  if (!theirs.length) return 0; const f = file(root), mine = fs.existsSync(f) ? load(root) : [], known = new Set(theirs.flatMap((p) => p.folders.map(norm))), used = new Set(), out = [];
  for (const p of [...theirs, ...mine.filter((x) => x.folders.some((d) => !known.has(norm(d))))]) { const base = String(p.name).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'project'; let id = base; for (let i = 2; used.has(id); i++) id = base + '-' + i; used.add(id); out.push({ id, name: p.name, ...(p.icon ? { icon: p.icon } : {}), folders: p.folders }); }
  fs.mkdirSync(path.dirname(f), { recursive: true }); if (fs.existsSync(f)) fs.copyFileSync(f, path.join(path.dirname(f), 'projects-before-' + Date.now() + '.json')); fs.writeFileSync(f + '.new', JSON.stringify(out, null, 2)); fs.renameSync(f + '.new', f); return out.length;
}
// Your list, to add to. One with a typo in it is not written over.
function toAdd(root) { try { read(root); } catch (e) { if (e.code !== 'ENOENT') throw new Error('There is a typo in projects.json. Fix it first, so your list isn’t lost'); } return load(root); }
// A folder you picked yourself, for when Orca isn't there to list your projects.
const nameOf = (root, dir) => (load(root).find((p) => p.folders.some((f) => norm(f) === norm(dir))) || {}).name || path.basename(dir);
function add(root, dir) { const l = toAdd(root); if (l.some((p) => p.folders.some((f) => norm(f) === norm(dir)))) return; let id = path.basename(dir).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'project'; while (l.some((p) => p.id === id)) id += '-2'; fs.mkdirSync(path.dirname(file(root)), { recursive: true }); fs.writeFileSync(file(root), JSON.stringify([...l, { id, name: path.basename(dir), folders: [...(fs.existsSync(path.join(dir, '.git')) ? [] : inner(dir).slice(0, 1)), dir] }], null, 2)); }
const SKIP = /^(node_modules|dist|build|out|\.next|\.expo|\.venv|venv|__pycache__|target|Pods|\.git)$/;
// Git folders inside a plain one, one or two levels down. A project is often kept in a folder of its own.
function inner(dir, deep = 2) { const out = []; let l = []; try { l = fs.readdirSync(dir, { withFileTypes: true }); } catch {} for (const e of l) if (e.isDirectory() && !SKIP.test(e.name)) { const d = path.join(dir, e.name); if (fs.existsSync(path.join(d, '.git'))) out.push(d); else if (deep > 1) out.push(...inner(d, deep - 1)); } return out; }
// Git for a plain folder: a first version, kept on this computer. What to leave out goes in git's own list, so none of your files change.
async function ready(dir) {
  if (fs.existsSync(path.join(dir, '.git'))) return; if (inner(dir).length) throw new Error('There is a git project inside this folder. Add that one'); let made = false;
  try {
    await git(dir, ['init', '-q', '-b', 'main']); made = true; fs.mkdirSync(path.join(dir, '.git', 'info'), { recursive: true }); fs.appendFileSync(path.join(dir, '.git', 'info', 'exclude'), '\nnode_modules/\ndist/\nbuild/\n.next/\n.expo/\nvenv/\n.venv/\n__pycache__/\n.env*\n*.pem\n*.key\n*.p12\n*.keystore\n*credential*\n*password*\n*secret*\n.DS_Store\n');
    const l = (await git(dir, ['ls-files', '-o', '--exclude-standard', '-z'], 60000)).split('\0').filter(Boolean); if (!l.length) throw new Error('There are no files in it to work on'); let size = 0; for (const f of l) try { size += fs.statSync(path.join(dir, f)).size; } catch {}
    if (size > 1e9 || l.length > 30000) throw new Error(`It is too big to copy for every job (${Math.round(size / 1e6)} MB). Add the folder with the code in it instead`);
    await git(dir, ['add', '-A'], 300000); const who = await git(dir, ['config', 'user.email']).catch(() => ''); await git(dir, [...(who ? [] : ['-c', 'user.name=Tokenling', '-c', 'user.email=tokenling@localhost']), 'commit', '-q', '-m', 'First version'], 300000);
  } catch (e) { if (made) fs.rmSync(path.join(dir, '.git'), { recursive: true, force: true, maxRetries: 3 }); throw e; } // only the one made just now
}
// Only this one folder is marked as safe for this one command; the restored files can carry the old Windows owner.
const git = (dir, args, ms = 15000, env) => new Promise((ok, no) => execFile('git', ['-c', 'safe.directory=' + dir.replace(/\\/g, '/'), '-C', dir, ...args], { timeout: ms, maxBuffer: 1 << 26, windowsHide: true, ...(env ? { env: { ...process.env, ...env } } : {}) }, (e, out, err) => (e ? no(Object.assign(new Error(String(err || e.message).trim().split('\n').pop()), { full: String(err || e.message).trim() })) : ok(String(out).trimEnd()))));
// A new project: a folder with a first version in it, next to your other projects unless you name a place.
async function create(root, name, place) {
  name = String(name || '').replace(/[<>:"/\\|?*\x00-\x1f]+/g, ' ').replace(/\s+/g, ' ').trim().replace(/^[. ]+|[. ]+$/g, '').slice(0, 60); if (!name) throw new Error('A project needs a name'); const l = toAdd(root); if (l.some((p) => p.name.toLowerCase() === name.toLowerCase())) throw new Error('There is already a project called ' + name);
  const count = {}; for (const p of l) if (p.kind === 'git') { const d = path.dirname(p.folders.find((x) => fs.existsSync(path.join(x, '.git')))); count[d] = (count[d] || 0) + 1; } const usual = Object.entries(count).sort((a, b) => b[1] - a[1]).map(([d]) => d).find(isDir);
  if (place && (!path.isAbsolute(place) || !isDir(place))) throw new Error('That place isn’t there: ' + place); const dir = path.join(place || usual || path.join(root, 'code'), name); if (fs.existsSync(dir)) throw new Error('There is already a folder ' + dir);
  fs.mkdirSync(dir, { recursive: true }); try { fs.writeFileSync(path.join(dir, 'README.md'), `# ${name}\n`); await ready(dir); } catch (e) { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 3 }); throw e; } add(root, dir); return dir;
}
// ---- work that was started before Tokenling, in your own folder or in another copy of the project
async function mainOf(dir) { for (const r of ['refs/remotes/origin/HEAD', 'refs/remotes/origin/main', 'refs/remotes/origin/master', 'refs/heads/main', 'refs/heads/master', 'HEAD']) { const c = await git(dir, ['rev-parse', '--verify', '-q', r + '^{commit}']).catch(() => ''); if (c) return c; } return ''; }
async function left(dir, ours = () => false) {
  const main = await mainOf(dir), out = []; if (!main) return out; const l = (await git(dir, ['worktree', 'list', '--porcelain'])).split(/\r?\n\r?\n/).map((b) => ({ dir: (/^worktree (.*)$/m.exec(b) || [])[1], branch: (/^branch refs\/heads\/(.*)$/m.exec(b) || [])[1] || '' }));
  for (const [i, w] of l.entries()) { if (!w.dir || !isDir(w.dir) || (i && (ours(w.dir) || inside(w.dir, os.tmpdir()) || /[\\/]Temp[\\/]/i.test(w.dir)))) continue; try { const files = (await git(w.dir, ['status', '--porcelain'])).split('\n').filter(Boolean).length, commits = (await git(w.dir, ['cherry', main, 'HEAD'], 30000)).split('\n').filter((x) => x.startsWith('+')).length; if (files || commits) { const [when, last] = (await git(w.dir, ['log', '-1', '--format=%cI%n%s'])).split('\n'); out.push({ dir: path.normalize(w.dir), branch: w.branch, own: !i, files, commits, when, last }); } } catch {} }
  return out;
}
// Everything in a folder as it is now, saved and unsaved, without touching the folder.
async function snapshot(dir, not) { const f = path.join(os.tmpdir(), 'tokenling-' + process.pid + '-' + Date.now() + '.index'), env = { GIT_INDEX_FILE: f }; try { await git(dir, ['read-tree', 'HEAD'], 60000, env); await git(dir, ['add', '-A'], 300000, env); if (not) await git(dir, ['reset', '-q', '--', not], 60000, env); return await git(dir, ['write-tree'], 60000, env); } finally { fs.rmSync(f, { force: true }); fs.rmSync(f + '.lock', { force: true }); } }
async function info(dir) {
  if (!isDir(dir)) return { dir, name: path.basename(dir.replace(/\\/g, '/')), missing: true };
  const o = { dir, name: path.basename(dir) };
  if (!fs.existsSync(path.join(dir, '.git'))) return { ...o, nogit: true };
  try {
    const [st, log] = [await git(dir, ['status', '--porcelain', '--branch']), await git(dir, ['log', '-1', '--format=%cI%n%s']).catch(() => '')], l = st.split('\n');
    o.branch = l[0].replace(/^## (No commits yet on )?/, '').split('...')[0]; o.changes = l.length - 1; [o.when, o.last] = log.split('\n');
  } catch (e) { o.error = e.message; }
  return o;
}

// ---- Claude Code chats of the last day, read from the end of each chat file
const seen = new Map();
const words = (s) => String(s || '').replace(/<[^>]+>[\s\S]*?<\/[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
const TOOL = { Read: 'Reading', Edit: 'Editing', MultiEdit: 'Editing', Write: 'Writing', Grep: 'Searching', Glob: 'Looking for files', Bash: 'Running', PowerShell: 'Running', WebSearch: 'Searching the web', WebFetch: 'Reading a page', Task: 'Asking a helper', Agent: 'Asking a helper', TodoWrite: 'Planning' };
function toolText(t) { const i = t.input || {}; if (t.name === 'Retry') return i.busy ? 'Claude is busy. Trying again' : 'Can’t reach Claude. Check your internet. Trying again'; const f = i.file_path || i.path; return ((TOOL[t.name] || 'Using ' + String(t.name).replace(/^mcp__/, '').replace(/__/g, ' ')) + ' ' + (f ? path.basename(String(f).replace(/\\/g, '/')) : i.description || i.pattern || '')).trim().slice(0, 90); }
function tail(f, size, n) { const fd = fs.openSync(f, 'r'); try { const b = Buffer.alloc(Math.min(n, size)); fs.readSync(fd, b, 0, b.length, size - b.length); return b.toString('utf8'); } finally { fs.closeSync(fd); } }
const CUT = /^\[Request interrupted/; // you stopped it, so it isn't working any more
function readChat(f, st) {
  const l = tail(f, st.size, 2097152).split('\n'), o = { id: path.basename(f, '.jsonl'), at: 0, title: '', step: '', state: 'working' }; let done = false;
  for (let i = l.length - 1; i >= 0; i--) {
    let e; try { e = JSON.parse(l[i]); } catch { continue; } if (e.isSidechain) return null; if (e.entrypoint === 'sdk-cli' || (e.entrypointInherited && e.turnOrigin === 'sdk' && e.entrypoint !== 'tokenling')) o.helper = true; if (e.cwd && !o.cwd) o.cwd = e.cwd;
    // Opening the Claude app writes in old chats too, so its last message says how old a chat is, not its file.
    if (!o.at && !e.isCompactSummary && (e.type === 'user' || e.type === 'assistant' || (e.attachment && e.attachment.type === 'queued_command'))) o.at = Date.parse(e.timestamp) || 0;
    if (!o.title && (e.aiTitle || e.customTitle)) o.title = words(e.customTitle || e.aiTitle);
    const m = e.message, c = m && (Array.isArray(m.content) ? m.content : [{ type: 'text', text: m.content }]); if (!c) continue;
    if (!done && (e.type === 'assistant' || e.type === 'user')) { done = true; const t = c.find((x) => x.type === 'tool_use'), x = c.find((y) => y.type === 'text'); if (e.type === 'assistant') { if (t) o.step = toolText(t); else if (x) { o.step = words(x.text).slice(0, 140); if (m.stop_reason !== 'tool_use') o.state = 'waiting'; } } else if (x && CUT.test(x.text)) o.state = 'waiting'; }
    if (!o.step && e.type === 'assistant') { const t = c.find((x) => x.type === 'tool_use'); if (t) o.step = toolText(t); }
    if (!o.ask && e.type === 'user' && !e.isMeta) { const x = c.find((y) => y.type === 'text' && words(y.text) && !CUT.test(y.text)); if (x) o.ask = words(x.text).slice(0, 90); }
    if (o.title && o.ask && o.step && o.cwd) break;
  }
  if (!o.title && !o.ask) return null; if (!o.at) o.at = st.mtimeMs; o.title = (o.title || o.ask).slice(0, 90); return o; // opened, but nothing was said in it
}
// Claude Code writes down which chats are open, and whether each is busy. Null when it doesn't, as older versions.
function open() {
  const d = path.join(os.homedir(), '.claude', 'sessions'), out = new Map(); let l; try { l = fs.readdirSync(d); } catch { return null; }
  for (const n of l) if (n.endsWith('.json')) try { const e = JSON.parse(fs.readFileSync(path.join(d, n), 'utf8')); process.kill(e.pid, 0); out.set(e.sessionId, e); } catch {}
  return out;
}
function chats(now = Date.now()) {
  const on = open(), out = []; let dirs = []; try { dirs = fs.readdirSync(CHATS, { withFileTypes: true }); } catch { return out; }
  for (const d of dirs) if (d.isDirectory()) { let fsx = []; try { fsx = fs.readdirSync(path.join(CHATS, d.name)); } catch { continue; }
    for (const n of fsx) if (n.endsWith('.jsonl') && !n.startsWith('agent-')) { const f = path.join(CHATS, d.name, n); let st; try { st = fs.statSync(f); } catch { continue; } if (now - st.mtimeMs > 24 * 36e5) { seen.delete(f); continue; }
      let c = seen.get(f); if (!c || c.size !== st.size) { try { c = { size: st.size, o: readChat(f, st) }; } catch { continue; } seen.set(f, c); }
      if (!c.o || now - c.o.at > 24 * 36e5) continue; const o = { ...c.o }, s = on && (on.get(o.id) || {}).status; if (s === 'busy') o.state = 'working'; else if (s === 'idle') o.state = 'waiting'; else if (o.state === 'working' && now - o.at > (on ? 1 : 6) * 6e4) o.state = 'quiet'; out.push(o); } }
  return out.sort((a, b) => b.at - a.at);
}
const fileOf = (id) => [...seen.keys()].find((f) => path.basename(f, '.jsonl') === id); // only a chat that is on the list
const norm = (p) => String(p || '').replace(/\\/g, '/').toLowerCase().replace(/\/+$/, '');
const real = new Map(), place = (p) => { if (!real.has(p)) { let r = p; try { r = fs.realpathSync.native(p); } catch {} real.set(p, r); } return real.get(p); };
const inside = (cwd, dir) => { if (!cwd || !dir) return false; cwd = place(cwd); dir = place(dir); const a = norm(cwd), b = norm(dir); return a === b || a.startsWith(b + '/'); };
module.exports = { load, add, nameOf, adopt, inner, ready, create, mainOf, left, snapshot, info, git, chats, open, fileOf, inside, isDir, words, toolText };
