'use strict';
// Your old chats and memories, in one place. Claude Code's own chat files are only read, never changed or moved.
// What was said (not the tool output) is kept as small files in the history folder, so it can be searched and agents can read it.
// The reading runs in a thread of its own, because years of chats are a lot of gigabytes.
const fs = require('fs'), os = require('os'), path = require('path'), { Worker, isMainThread, parentPort, workerData } = require('worker_threads');
const CHATS = path.join(process.env.CLAUDE_CONFIG_DIR || path.join(os.homedir(), '.claude'), 'projects'), SRC = { code: 'Claude Code', claude: 'Claude app', design: 'Claude Design', channel: 'Channel', work: 'Channel work' };
const readJson = (f, d) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch { return d; } }, arr = (x) => (Array.isArray(x) ? x : []), flat = (s, n) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, n);
// Keys and passwords that were pasted into a chat are not copied along.
const hide = (s) => s.replace(/\b(sk-[\w-]{16,}|gh[pousr]_\w{20,}|github_pat_\w{20,}|xox[abprs]-[\w-]{10,}|AKIA[A-Z0-9]{16}|AIza[\w-]{30,}|sb[ps]_\w{20,}|sb_secret_\w{10,}|vc[pk]_\w{16,}|npm_\w{30,}|[rs]k_(?:live|test)_\w{10,}|eyJ[\w-]{10,}\.[\w-]{10,}\.[\w-]+)/g, '[hidden key]').replace(/-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?(-----END [A-Z ]*PRIVATE KEY-----|$)/g, '[hidden key]').replace(/(\w+:\/\/[^\s:/@]+:)[^\s@/]{4,}@/g, '$1[hidden]@').replace(/\b((?:password|passwd|secret|api[_-]?key|token|şifre)["']?\s*[:=]\s*["']?)[^\s"',;]{8,}/gi, '$1[hidden]');
const clean = (s) => hide(String(s || '').replace(/<(system-reminder|command-[a-z]+|local-command-[a-z]+|task-notification|ide_[a-z_]+)[^>]*>[\s\S]*?<\/\1>/g, '')).trim();
const texts = (c) => (typeof c === 'string' ? c : arr(c).filter((x) => x && x.type === 'text').map((x) => x.text).join('\n\n'));
const safe = (s) => String(s || '').replace(/[^\p{L}\p{N}._ -]+/gu, '-').replace(/^[. -]+|[. ]+$/g, '').slice(0, 80) || 'file';
// Tokenling's own agents, and anything that ran in a throwaway folder, aren't chats of yours. Calls are.
const AGENT = /^(Plan this task for this project\.|Do this task in this project\.|You are QA\.|They (typed|said):|Someone else did this work)/;
const ours = (e, root) => { const n = (s) => String(s || '').replace(/\\/g, '/').toLowerCase(), c = n(e.cwd), r = n(root); return AGENT.test(e.first || '') || /\/appdata\/local\/temp\/|^(\/private)?\/(tmp|var\/folders)\//.test(c + '/') || (!!c && (c + '/').startsWith(r + '/') && !/\/call$/.test(c)); };
class Shelf {
  constructor(root, chats = CHATS) { this.dir = path.join(root, 'history'); this.chats = chats; this.index = null; }
  f(...p) { return path.join(this.dir, ...p); }
  load() { if (!this.index) this.index = readJson(this.f('index.json'), {}); return this.index; }
  save() { fs.mkdirSync(this.f('chats'), { recursive: true }); const f = this.f('index.json'); fs.writeFileSync(f + '.new', JSON.stringify(this.index)); fs.renameSync(f + '.new', f); fs.writeFileSync(this.f('list.md'), this.list().map((c) => `- ${c.at ? new Date(c.at).toISOString().slice(0, 10) : ''} | ${c.src}${c.of ? ' ' + c.of : ''} | ${c.title} | ${c.cwd} | chats/${safe(c.id)}.jsonl`).join('\n') + '\n'); }
  line(m) { return JSON.stringify({ at: m.at || 0, who: m.who, text: m.text }) + '\n'; }
  // Only what is new in each chat file is read. "out" is how much of our own copy is sure, so a crash halfway never doubles a line.
  sync(tell = () => {}) {
    const ix = this.load(); fs.mkdirSync(this.f('chats'), { recursive: true }); let dirs = [], n = 0, saved = Date.now(); try { dirs = fs.readdirSync(this.chats, { withFileTypes: true }).filter((d) => d.isDirectory() && !d.isSymbolicLink()); } catch {}
    for (const d of dirs) { let l = []; try { l = fs.readdirSync(path.join(this.chats, d.name)).filter((x) => /^[\w-]+\.jsonl$/.test(x)); } catch { continue; } for (const x of l) { try { if (this.read(d.name, x)) n++; } catch (e) { console.error('history:', x, e.message); } if (n && Date.now() - saved > 3000) { this.save(); saved = Date.now(); tell(); } } } if (n) this.save(); return n;
  }
  read(dir, name) {
    const id = name.slice(0, -6), src = path.join(this.chats, dir, name), size = fs.statSync(src).size, ix = this.index; let e = ix[id]; if (e && (e.off >= size || e.skip) && e.dir === dir) return false; if (!e || e.off > size) e = { src: 'code', dir, title: '', at: 0, start: 0, n: 0, off: 0, out: 0 };
    const mine = this.f('chats', id + '.jsonl'), fd = fs.openSync(src, 'r'), buf = Buffer.alloc(4 << 20); let rest = Buffer.alloc(0), out = [], pos = e.off;
    try { for (let got; (got = fs.readSync(fd, buf, 0, buf.length, pos)) > 0;) { pos += got; const all = Buffer.concat([rest, buf.subarray(0, got)]); let from = 0, to; while ((to = all.indexOf(10, from)) >= 0) { this.take(e, all, from, to, out); from = to + 1; } rest = Buffer.from(all.subarray(from)); e.off = pos - rest.length; if (e.skip) break; } } finally { fs.closeSync(fd); }
    if (!e.skip && out.length) { if (fs.existsSync(mine)) fs.truncateSync(mine, e.out); fs.appendFileSync(mine, out.map(this.line).join('')); e.out = fs.statSync(mine).size; e.n += out.length; } ix[id] = e; return true;
  }
  take(e, b, from, to, out) {
    const head = b.toString('latin1', from, Math.min(to, from + 600)), big = to - from > 2e6; if (big || !/"(user|assistant|ai-title|custom-title|summary|last-prompt)"/.test(head) && to - from > 20000) return; let j; try { j = JSON.parse(b.toString('utf8', from, to)); } catch { return; }
    if (j.customTitle) e.named = flat(j.customTitle, 120); if (j.aiTitle) e.title = flat(j.aiTitle, 120); if (!e.cwd && j.cwd) e.cwd = j.cwd; if (j.entrypoint === 'sdk-cli' && !e.n && !out.length) { e.skip = true; return; } // a helper that a program started, not a chat of yours
    if (!j.message || j.isSidechain || j.isMeta || j.isCompactSummary || j.isApiErrorMessage || !['user', 'assistant'].includes(j.type)) return; const text = clean(texts(j.message.content)); if (!text || text === 'No response requested.') return;
    const at = Date.parse(j.timestamp) || e.at; e.start = e.start || at; e.at = Math.max(e.at, at); if (!e.first && j.type === 'user') e.first = flat(text, 120); out.push({ at, who: j.type === 'user' ? 'you' : 'claude', text });
  }
  put(id, o, l) { l = l.map((m) => ({ ...m, text: clean(m.text) })).filter((m) => m.text); if (!l.length) return 0; id = safe(id); fs.mkdirSync(this.f('chats'), { recursive: true }); fs.writeFileSync(this.f('chats', id + '.jsonl'), l.map(this.line).join('')); this.load()[id] = { ...o, title: flat(o.title, 120), first: flat((l.find((m) => m.who === 'you') || l[0]).text, 120), start: l[0].at, at: Math.max(...l.map((m) => m.at || 0)), n: l.length }; return 1; }
  // The export from the Claude app (Settings, Privacy, Export data): the zip files, or one of them.
  bring(files) {
    const r = { chats: 0, notes: 0, files: 0 }; this.load();
    for (const z of files) {
      const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'tokenling-export-')), win = process.platform === 'win32';
      try { require('child_process').execFileSync(win ? path.join(process.env.SystemRoot || 'C:\\Windows', 'System32', 'tar.exe') : 'unzip', win ? ['-xf', z, '-C', tmp] : ['-q', z, '-d', tmp], { windowsHide: true, stdio: 'ignore' }); for (const f of walk(tmp)) this.one(f, path.relative(tmp, f).replace(/\\/g, '/'), r, safe(path.basename(z, '.zip'))); } finally { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 3 }); }
    }
    this.save(); return r;
  }
  one(f, rel, r, from) {
    const t = (x) => Date.parse(x) || 0, name = rel.split('/').pop(), note = (p, text) => { if (!String(text || '').trim()) return; const to = this.f('memories', ...p.split('/').filter(Boolean).map(safe)); fs.mkdirSync(path.dirname(to), { recursive: true }); fs.writeFileSync(to, hide(String(text))); r.notes++; };
    if (/\.md$/i.test(name)) return note(from + '/' + rel.split('/').slice(1).join('/'), fs.readFileSync(f, 'utf8')); if (!/\.json$/i.test(name) || /billing|payments|login_history|users/.test(name)) return; const o = readJson(f, null); if (!o) return;
    if (name === 'conversations.json') for (const c of arr(o)) r.chats += this.put(c.uuid, { src: 'claude', title: c.name }, arr(c.chat_messages).map((m) => ({ at: t(m.created_at), who: m.sender === 'human' ? 'you' : 'claude', text: [texts(m.content) || m.text, ...[...arr(m.files), ...arr(m.attachments)].map((x) => x.file_name && `[File: ${x.file_name}]`)].filter(Boolean).join('\n') })));
    else if (/design_chats\//.test(rel)) r.chats += this.put(o.uuid, { src: 'design', title: o.title, of: (o.project || {}).name }, arr(o.messages).map((m) => ({ at: t(m.created_at), who: m.role === 'user' ? 'you' : 'claude', text: texts((m.content || {}).content) })));
    else if (name === 'messages.json') {
      const names = Object.fromEntries(arr((readJson(path.join(path.dirname(f), 'channels.json'), {}) || {}).claude_code_cloud).map((c) => [c.channel_id, (c.content || {}).name])), by = new Map(); for (const m of arr(o.claude_code_cloud)) if (m.text && !m.deleted_at) { const k = m.channel_id + '-' + String(m.created_at).slice(0, 10); by.set(k, [...(by.get(k) || []), m]); }
      for (const [k, l] of by) { l.sort((a, b) => t(a.created_at) - t(b.created_at)); r.chats += this.put(k, { src: 'channel', title: '', of: names[l[0].channel_id] || '' }, l.map((m) => ({ at: t(m.created_at), who: m.author_agent_id || !m.author_account_uuid ? 'claude' : 'you', text: m.text }))); }
    } else if (name === 'channel_session_transcripts.json') { const by = new Map(); for (const m of arr(o.claude_code_cloud)) { const x = texts(m.content); if (x) { if (!by.has(m.session_id)) by.set(m.session_id, []); by.get(m.session_id).push({ at: t(m.created_at), who: m.role === 'user' ? 'you' : 'claude', text: x }); } } for (const [k, l] of by) r.chats += this.put(k, { src: 'work', title: '' }, l); }
    else if (name === 'channel_memory_files.json') for (const m of arr(o.claude_code_cloud)) note(`Channels/${m.channel}/${m.path}`, m.content);
    else if (/^memories\//.test(rel)) { note('Claude app/Summary.md', o.conversations_memory); for (const [k, v] of Object.entries(o.project_memories || {})) note(`Claude app/project ${k.slice(-6)}.md`, v); for (const m of arr(o.memory_files)) note('Claude app/' + String(m.path).replace(/projects\/[\w-]*(\w{6})\//, 'project $1/'), m.content); }
    else if (/^projects\//.test(rel)) for (const d of arr(o.docs)) { if (!d.content) continue; const to = this.f('files', safe(o.name || 'Project'), ...String(d.filename).split(/[\\/]/).filter(Boolean).map(safe)); fs.mkdirSync(path.dirname(to), { recursive: true }); fs.writeFileSync(to, d.content); r.files++; }
  }
  lines(id) { try { return fs.readFileSync(this.f('chats', safe(id) + '.jsonl'), 'utf8').split('\n').filter(Boolean).map((x) => { try { return JSON.parse(x); } catch { return null; } }).filter(Boolean); } catch { return []; } }
  list(q = '') {
    q = flat(q, 80).toLowerCase(); const l = Object.entries(this.load()).filter(([, e]) => !e.skip && e.n && !ours(e, path.dirname(this.dir))).map(([id, e]) => ({ id, src: SRC[e.src], title: e.named || e.title || e.first || 'Chat', cwd: e.cwd || '', of: e.of || '', at: e.at, n: e.n })).sort((a, b) => b.at - a.at); if (!q) return l;
    return l.filter((c) => { if (c.title.toLowerCase().includes(q) || c.of.toLowerCase().includes(q) || c.cwd.toLowerCase().includes(q)) return true; let t; try { t = fs.readFileSync(this.f('chats', c.id + '.jsonl'), 'utf8'); } catch { return false; } if (!t.toLowerCase().includes(JSON.stringify(q).slice(1, -1))) return false; for (const m of this.lines(c.id)) { const i = m.text.toLowerCase().indexOf(q); if (i >= 0) { c.hit = (i > 60 ? '...' : '') + flat(m.text.slice(Math.max(0, i - 60), i + 160), 220); return true; } } return false; });
  }
  chat(id) { const e = this.load()[id]; return e && !e.skip ? { id, src: SRC[e.src], title: e.named || e.title || e.first || 'Chat', cwd: e.cwd || '', of: e.of || '', at: e.at, file: this.f('chats', safe(id) + '.jsonl'), lines: this.lines(id) } : null; }
  // Claude Code keeps notes per project. They stay where they are, so new ones show up by themselves.
  notes() {
    const where = {}, out = []; for (const e of Object.values(this.load())) if (e.dir && e.cwd && !where[e.dir]) where[e.dir] = e.cwd; const add = (group, dir, cwd) => { for (const f of walk(dir)) if (/\.md$/i.test(f)) try { const s = fs.statSync(f); out.push({ id: f, group, name: path.relative(dir, f).replace(/\\/g, '/').replace(/\.md$/i, ''), at: s.mtimeMs, cwd: cwd || '' }); } catch {} };
    try { for (const d of fs.readdirSync(this.chats, { withFileTypes: true })) if (d.isDirectory() && !d.isSymbolicLink() && !ours({ cwd: where[d.name] }, path.dirname(this.dir))) { const m = path.join(this.chats, d.name, 'memory'); if (fs.existsSync(m)) add(where[d.name] ? path.basename(where[d.name].replace(/\\/g, '/')) || where[d.name] : d.name.split('-').slice(-2).join(' '), m, where[d.name] || d.name); } } catch {}
    try { for (const d of fs.readdirSync(this.f('memories'))) add(d, this.f('memories', d)); } catch {} return out.sort((a, b) => a.group.localeCompare(b.group) || (b.name === 'MEMORY') - (a.name === 'MEMORY') || a.name.localeCompare(b.name));
  }
  note(id) { const n = this.notes().find((x) => x.id === id); return n ? { ...n, text: fs.readFileSync(n.id, 'utf8').slice(0, 200000) } : null; }
}
function walk(d) { const out = []; let l = []; try { l = fs.readdirSync(d, { withFileTypes: true }); } catch {} for (const e of l) { const p = path.join(d, e.name); if (e.isSymbolicLink()) continue; if (e.isDirectory()) out.push(...walk(p)); else out.push(p); } return out; }
// Which of your projects a chat belongs to: by its folder, whoever the Windows user was, or by the copy Orca made of it.
function owner(cwd, list) {
  const norm = (s) => String(s || '').replace(/\\/g, '/').replace(/\/+$/, '').toLowerCase().replace(/^[a-z]:\/users\/[^/]+/, '~'), c = norm(cwd); if (!c) return ''; let best = null; for (const p of list) for (const d of p.folders || []) { const f = norm(d); if ((c === f || c.startsWith(f + '/')) && (!best || f.length > best.n)) best = { n: f.length, name: p.name }; }
  if (best) return best.name; const m = /\/workspaces\/([^/]+)/.exec(c), p = m && list.find((x) => x.name.toLowerCase() === m[1]); return p ? p.name : '';
}
// The part the app talks to. Everything slow happens in the thread.
class History {
  constructor({ root, changed = () => {}, chats }) { this.root = root; this.n = 0; this.wait = new Map(); this.busy = true; const w = this.w = new Worker(__filename, { workerData: { root, chats } }); w.unref(); w.on('message', (m) => { if (m.news !== undefined) { this.busy = m.busy; return changed(); } const p = this.wait.get(m.id); this.wait.delete(m.id); if (p) (m.error ? p[1](new Error(m.error)) : p[0](m.out)); }); w.on('error', (e) => { console.error('history:', e.message); this.busy = false; for (const p of this.wait.values()) p[1](e); this.wait.clear(); this.dead = true; }); }
  ask(what, arg) { if (this.dead) return Promise.reject(new Error('The history stopped. Restart Tokenling')); return new Promise((ok, no) => { this.wait.set(++this.n, [ok, no]); this.w.postMessage({ id: this.n, what, arg }); }); }
  stop() { this.w.terminate(); }
}
if (!isMainThread && workerData && workerData.root && parentPort) {
  const s = new Shelf(workerData.root, workerData.chats || undefined); parentPort.on('message', ({ id, what, arg }) => { try { parentPort.postMessage({ id, out: { list: () => s.list(arg), chat: () => s.chat(arg), notes: () => s.notes(), note: () => s.note(arg), bring: () => s.bring(arg) }[what]() }); } catch (e) { parentPort.postMessage({ id, error: e.message }); } });
  const go = () => { try { parentPort.postMessage({ news: s.sync(() => parentPort.postMessage({ news: 1, busy: true })), busy: false }); } catch (e) { console.error('history:', e.message); parentPort.postMessage({ news: 0, busy: false }); } }; setTimeout(go, 1500); setInterval(go, 5 * 60000);
}
module.exports = { History, Shelf, owner, hide, clean };
