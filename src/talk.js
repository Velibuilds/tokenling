'use strict';
// One Claude Code chat as a conversation: what you wrote, what Claude answered, and the work in between. The file is only read, and after the first time only what is new in it.
const fs = require('fs'), path = require('path'), P = require('./projects'), { clean } = require('./history');
const REACH = 12 << 20, TURNS = 40, STEPS = 200, LINES = 600; // shortcut: a chat file can be hundreds of megabytes, so only its end is shown. The rest is under History.
const KIND = { Bash: 'ran', PowerShell: 'ran', Edit: 'edited', MultiEdit: 'edited', Write: 'edited', NotebookEdit: 'edited', Read: 'read', Grep: 'looked', Glob: 'looked', WebSearch: 'looked', WebFetch: 'looked', Task: 'asked', Agent: 'asked' };
const blocks = (c) => (typeof c === 'string' ? [{ type: 'text', text: c }] : Array.isArray(c) ? c.filter(Boolean) : []), seen = (l) => l.filter((x) => x.type === 'tool_result').flatMap((x) => blocks(x.content).filter(isPic)), isPic = (x) => x.type === 'image' && x.source && x.source.type === 'base64' && /^image\/(png|jpeg|gif|webp)$/.test(x.source.media_type);
// A command is kept in tags. You typed it as /name with the rest behind it.
const TAG = (t, s) => (new RegExp(`<${t}>([\\s\\S]*?)</${t}>`).exec(s) || [])[1], typed = (l) => l.map((x) => { const n = x.type === 'text' && /^\s*<command-/.test(x.text) && TAG('command-name', x.text); return n ? { ...x, text: ('/' + n.trim().replace(/^\//, '') + ' ' + (TAG('command-args', x.text) || '').trim()).trim() } : x; });
const words = (l) => clean(l.filter((x) => x.type === 'text').map((x) => x.text).join('\n\n').replace(/<\/?pasted_content[^>]*>/g, '')).slice(0, 20000);
const added = (e) => { const a = e.type === 'attachment' && e.attachment; return a && a.type === 'queued_command' && a.commandMode === 'prompt' ? a.prompt : null; }; // written while it was working
// The lines it changed in one file, kept as far as Claude Code wrote them down.
function touch(g, file, add, del, made, hunks) {
  let f = g.files.find((x) => x.path === file); if (!f) { f = { path: file, add: 0, del: 0, lines: [] }; g.files.push(f); } if (made) f.made = true; f.add += add; f.del += del; g.add += add; g.del += del;
  for (const h of hunks || []) if (f.lines.length < LINES) f.lines.push('@' + (h.newStart || 1), ...(h.lines || []).slice(0, LINES).map((x) => String(x).slice(0, 400)));
}
// A command that changed files counts as that, not as a command.
function wrote(g, d) {
  const l = d.changedFiles || [], made = d.createdFiles || []; if (!l.length) return; if (g.did.ran > 1) g.did.ran--; else delete g.did.ran;
  l.forEach((x, i) => { const k = made.includes(x) ? 'made' : 'edited', n = (d.changedLines || [])[i] || {}, f = (d.files || []).find((y) => y.filePath === x); if (!g.keys.includes('edited' + x)) { g.keys.push('edited' + x); g.did[k] = (g.did[k] || 0) + 1; } touch(g, x, n.added || 0, n.removed || 0, k === 'made', f && f.hunks); });
}
// The list it works through, as it keeps it itself (TodoWrite) or for the Claude app (update_plan, whose last step is ticked off by ending well).
function planned(o, name, i) {
  const put = (l) => { o.plan = l.slice(0, 50).map((x) => ({ text: String((x && x.content) || '').slice(0, 300), state: String((x && x.status) || 'pending') })); }; if (name === 'TodoWrite') { if (Array.isArray(i.todos)) put(i.todos); return; } if (!/update_plan$/.test(name)) return; o.ticks = true;
  if (Array.isArray(i.items)) put(i.items); const l = o.plan; for (const n of Array.isArray(i.done) ? i.done : []) if (l[n - 1]) l[n - 1].state = 'completed'; if (i.advance) { const a = l.find((x) => x.state === 'in_progress'), b = l.find((x) => x.state === 'pending'); if (a) a.state = 'completed'; if (b) b.state = 'in_progress'; } if (l[i.start - 1]) l[i.start - 1].state = 'in_progress';
}
let open = null, was = null;
function take(o, e, from, size) {
  if (e.isSidechain) return; if (e.cwd) o.cwd = e.cwd; if (e.gitBranch) o.branch = e.gitBranch; if (e.permissionMode) o.mode = e.permissionMode; const at = Date.parse(e.timestamp) || 0, more = added(e), m = e.message || {}, l = blocks(more || m.content);
  const turn = (id, text, pics) => { o.turns.push({ id, at, text, pics, parts: [], tok: {}, now: '', from, size, ...(more ? { more: true } : {}) }); if (o.turns.length > TURNS) { o.turns.shift(); o.more = true; } return o.turns[o.turns.length - 1]; }; let t = o.turns[o.turns.length - 1];
  // What a command like /context answers is kept in a tag, on a line of its own.
  const heard = /^\s*<local-command-stdout>([\s\S]*)<\/local-command-stdout>/.exec(e.type === 'system' ? e.content : l.length === 1 && l[0].type === 'text' ? l[0].text : ''); if (heard) { const say = clean(heard[1].replace(/\x1b\[[0-9;]*m/g, '')).slice(0, 20000); if (t && say) t.parts.push({ say, at }); return; }
  if (more || (e.type === 'user' && !l.some((x) => x.type === 'tool_result'))) { if (e.isMeta || e.isCompactSummary) return; const text = words(typed(l)), pics = l.filter(isPic).length; if (/^\[Request interrupted/.test(text)) { if (t) { t.parts.push({ stop: true }); t.now = ''; } } else if (text || pics) turn(e.uuid || '', text, pics); return; }
  if (e.type === 'system') { const c = e.subtype === 'compact_boundary' && (e.compactMetadata || {}); if (c && t) t.parts.push({ cut: Math.max(0, c.preTokens - c.postTokens) || 0 }); return; }
  if (e.type !== 'user' && e.type !== 'assistant') return; if (!t) t = turn(e.uuid || '', '', 0); const last = () => t.parts[t.parts.length - 1];
  if (e.type === 'user') { t.now = ''; const g = [...t.parts].reverse().find((p) => p.did), r = e.toolUseResult; if (!g) return; if (seen(l).length) (g.looks = g.looks || []).push([from, size]); if (!r) return; if (r.bashEditDiff) return wrote(g, r.bashEditDiff); if (!Array.isArray(r.structuredPatch)) return; if (r.type === 'create' && g.did.edited) { if (!--g.did.edited) delete g.did.edited; g.did.made = (g.did.made || 0) + 1; } const ls = r.type === 'create' ? String(r.content || '').replace(/\n$/, '').split('\n').map((x) => '+' + x) : r.structuredPatch.flatMap((h) => h.lines || []); const n = (c) => ls.filter((x) => x[0] === c).length; if (r.filePath) touch(g, r.filePath, n('+'), n('-'), r.type === 'create', r.type === 'create' ? [{ lines: ls }] : r.structuredPatch); return; }
  if (m.id && m.usage) { const u = m.usage; t.tok[m.id] = u.output_tokens || 0; o.context = (u.input_tokens || 0) + (u.cache_read_input_tokens || 0) + (u.cache_creation_input_tokens || 0) || o.context; } if (m.model && m.model !== '<synthetic>') o.model = m.model; if (m.stop_reason === 'end_turn' && o.ticks) for (const x of o.plan) if (x.state === 'in_progress') x.state = 'completed';
  // Notes on how it goes are written for you, and kept as thinking. Its own thinking has another mark and stays out.
  for (const x of l) if (x.type === 'text' || (x.type === 'thinking' && x.thinking && e.thinkingDisplay === 'updates')) { const say = words([x.type === 'text' ? x : { type: 'text', text: x.thinking }]); if (say) { t.parts.push({ say, at }); t.now = ''; } } else if (x.type === 'tool_use') {
    if (!last() || !last().did) t.parts.push({ did: {}, steps: [], add: 0, del: 0, n: from, files: [], keys: [] }); const g = last(), kind = KIND[x.name] || 'used', i = x.input || {}, f = (kind === 'edited' || kind === 'read') && kind + (i.file_path || i.notebook_path); planned(o, String(x.name || ''), i); t.now = P.toolText(x); if (g.steps.length < STEPS) g.steps.push(t.now);
    if (!f || !g.keys.includes(f)) { g.did[kind] = (g.did[kind] || 0) + 1; if (f) g.keys.push(f); }
  }
}
function talk(id) {
  const f = P.fileOf(id); if (!f) throw new Error('This chat isn’t on the list any more. You’ll find it under History'); const size = fs.statSync(f).size;
  if (!open || open.id !== id || size < open.off || size - open.off > REACH) { const off = Math.max(0, size - REACH); open = { id, f, off, more: off > 0, cwd: '', branch: '', mode: '', model: '', context: 0, plan: [], ticks: false, turns: [] }; }
  const b = Buffer.alloc(size - open.off), fd = fs.openSync(f, 'r'); let n; try { n = fs.readSync(fd, b, 0, b.length, open.off); } finally { fs.closeSync(fd); }
  let from = 0, to; for (; (to = b.indexOf(10, from)) >= 0 && to < n; from = to + 1) { if (/^\{"type":"(?!user|assistant|system|attachment)/.test(b.toString('latin1', from, Math.min(to, from + 30)))) continue; let e; try { e = JSON.parse(b.toString('utf8', from, to)); } catch { continue; } take(open, e, open.off + from, to - from); }
  open.off += from; return { id, more: open.more, cwd: open.cwd, branch: open.branch, mode: open.mode, model: open.model, context: open.context, plan: open.plan.map((x) => ({ ...x })), turns: open.turns.map(({ tok, from: _f, size: _s, ...t }) => ({ ...t, tokens: Object.values(tok).reduce((a, x) => a + x, 0), parts: t.parts.map(({ keys, ...p }) => (p.did ? { ...p, did: { ...p.did }, steps: [...p.steps], files: p.files.map(({ lines, ...f }) => ({ ...f })), ...(p.looks ? { looks: p.looks.map((x) => x[0]) } : {}) } : p)) })) };
}
// A picture you added or it looked at (known by its place), read again from its own line, so the conversation itself stays small.
function picture(id, turn, i) { const l = open && open.id === id ? open.turns : [], look = typeof turn === 'number' && l.flatMap((x) => x.parts.flatMap((p) => p.looks || [])).find((x) => x[0] === turn), t = look ? { from: look[0], size: look[1] } : l.find((x) => x.id === turn); if (!t) return null; const b = Buffer.alloc(t.size), fd = fs.openSync(open.f, 'r'); try { fs.readSync(fd, b, 0, t.size, t.from); } finally { fs.closeSync(fd); } const e = JSON.parse(b.toString('utf8')), c = blocks(added(e) || (e.message || {}).content), x = (look ? seen(c) : c.filter(isPic))[i]; return x ? `data:${x.source.media_type};base64,${x.source.data}` : null; }
// The changed lines of one file, in the steps `ns`. Claude Code often leaves the lines out, and then git shows what isn't committed yet in that file.
async function change(id, file, ns) {
  const l = (open && open.id === id ? open.turns : []).flatMap((t) => t.parts).filter((p) => p.did && ns.includes(p.n)).flatMap((p) => p.files.filter((f) => f.path === file)); if (!l.length) return null;
  const own = l.flatMap((f) => f.lines); if (l.every((f) => f.lines.length || !(f.add + f.del))) return { lines: own.slice(0, LINES) }; const dir = path.dirname(file); let out;
  try { if (await P.git(dir, ['--literal-pathspecs', 'ls-files', '--', file])) { out = (await P.git(dir, ['--literal-pathspecs', 'diff', 'HEAD', '--no-color', '--no-ext-diff', '--no-textconv', '--', file])).split('\n'); out = out.slice(Math.max(0, out.findIndex((x) => x.startsWith('@@')))).filter((x) => /^[-+ @]/.test(x)).map((x) => (x.startsWith('@@') ? '@' + ((/\+(\d+)/.exec(x) || [])[1] || 1) : x)); }
    else { await P.git(dir, ['rev-parse']); if (fs.statSync(file).size > 1e6) return null; out = ['@1', ...fs.readFileSync(file, 'utf8').replace(/\n$/, '').split('\n').map((x) => '+' + x)]; } } catch { return null; }
  return { git: true, lines: out.slice(0, LINES).map((x) => x.slice(0, 400)) };
}
// The files of its folder, for reading only. Nothing outside of that folder, also not through a link in it.
function place(id, rel) { if (!open || open.id !== id || !open.cwd) throw new Error('Open the chat first'); const top = fs.realpathSync(open.cwd), p = fs.realpathSync(path.resolve(top, String(rel || '.'))); if (p !== top && !p.startsWith(top + path.sep)) throw new Error('That’s outside of its folder'); return p; }
async function files(id, rel, find) {
  const dir = place(id, rel), top = place(id), f = String(find || '').toLowerCase(), MAX = f ? 200 : 500, named = (p) => path.relative(top, p).split(path.sep).join('/'); let l;
  if (f) { try { l = (await P.git(top, ['ls-files', '-co', '--exclude-standard', '-z'])).split('\0').filter((x) => x.toLowerCase().includes(f)).map((x) => ({ path: x, dir: false })); } catch { l = fs.readdirSync(top).filter((x) => x.toLowerCase().includes(f)).map((x) => ({ path: x, dir: P.isDir(path.join(top, x)) })); } } // shortcut: without git only the top folder is searched, walk it when somebody misses that
  else l = fs.readdirSync(dir).filter((x) => x !== '.git' && x !== '.DS_Store').map((x) => ({ path: named(path.join(dir, x)), dir: P.isDir(path.join(dir, x)) })).sort((a, b) => b.dir - a.dir || (a.path.toLowerCase() < b.path.toLowerCase() ? -1 : 1));
  return { list: l.slice(0, MAX), more: l.length > MAX };
}
function file(id, rel) {
  const p = place(id, rel), size = fs.statSync(p).size, pic = { '.png': 'png', '.jpg': 'jpeg', '.jpeg': 'jpeg', '.gif': 'gif', '.webp': 'webp' }[path.extname(p).toLowerCase()]; if (pic && size < 8e6) return { img: `data:image/${pic};base64,${fs.readFileSync(p).toString('base64')}` };
  const b = Buffer.alloc(Math.min(size, 4e5)), fd = fs.openSync(p, 'r'); try { fs.readSync(fd, b, 0, b.length, 0); } finally { fs.closeSync(fd); } if (b.includes(0)) throw new Error('This isn’t text, so it can’t be shown here'); return { text: b.toString('utf8'), cut: size > b.length };
}
// What isn't committed yet in its folder. Asked every second while you watch, so git answers at most every five.
async function changed(dir) {
  if (was && was.dir === dir && Date.now() - was.at < 5000) return was.v; let v = null;
  try { const [st, d] = await Promise.all([P.git(dir, ['status', '--porcelain']), P.git(dir, ['diff', '--numstat', 'HEAD'])]); v = { files: st.split('\n').filter(Boolean).length, add: 0, del: 0 }; for (const x of d.split('\n')) { const [a, b] = x.split('\t'); v.add += +a || 0; v.del += +b || 0; } } catch {}
  was = { dir, at: Date.now(), v }; return v;
}
module.exports = { talk, picture, change, changed, place, files, file };
