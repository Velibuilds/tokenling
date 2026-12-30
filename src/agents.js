'use strict';
// The AI that does the thinking. Claude Code unless you choose another one that is signed in on this computer.
// Each run is one of four kinds: none (only words in and out), read, check (may run the project's checks) and write.
const fs = require('fs'), os = require('os'), path = require('path'), { spawn } = require('child_process'), settings = require('./settings');
const AGENTS = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini' };
// Installed by npm, a program is a small .cmd file on Windows. The script behind it is started directly, so nothing you type passes through a shell.
function find(name, dirs = [path.join(os.homedir(), '.local', 'bin'), ...String(process.env.PATH || '').split(path.delimiter)]) {
  const win = process.platform === 'win32';
  for (const d of dirs) { if (!d) continue; const f = path.join(d, name); if (!win) { if (fs.existsSync(f)) return [f]; continue; } if (fs.existsSync(f + '.exe')) return [f + '.exe'];
    if (fs.existsSync(f + '.cmd')) { let m = null; try { m = /"%(?:~dp0|dp0%)\\([^"%]+\.(?:[cm]?js|exe))"\s+%\*/.exec(fs.readFileSync(f + '.cmd', 'utf8')); } catch {} if (m) { const to = path.join(d, m[1]); if (/\.exe$/.test(to)) return [to]; const node = name === 'node' ? null : find('node', dirs); if (node) return [...node, to]; } } }
  return null;
}
const where = (id) => { const own = process.env['TOKENLING_' + id.toUpperCase()]; return own && fs.existsSync(own) ? [own] : find(id); }, there = (id) => !!where(id);
// Nothing chosen: Claude Code, or Codex when that is the only one here.
// What was chosen: {id, name, model}, or your own program: "agent": {"name": "My model", "command": ["ollama", "run", "some-model"]}.
function chosen(root) { const a = settings.read(root).agent; if (a && typeof a === 'object' && Array.isArray(a.command) && a.command.length && a.command.every((x) => typeof x === 'string')) return { id: 'own', name: String(a.name || 'Your own AI').slice(0, 40), command: a.command }; const o = a && typeof a === 'object' ? a : { id: a }, id = Object.hasOwn(AGENTS, o.id) ? o.id : there('claude') || !there('codex') ? 'claude' : 'codex'; return { id, name: AGENTS[id], model: typeof o.model === 'string' ? o.model : '' }; }
const level = (mode, allow) => (!allow.length ? 'none' : mode === 'acceptEdits' ? 'write' : allow.some((x) => /npm test/.test(x)) ? 'check' : 'read');

const HOW = {
  codex: {
    // Codex keeps its own fence: writing only inside this folder, so it can't commit. On Windows that fence doesn't stop programs from reaching the internet. Your other Codex settings and connected apps stay out.
    args: (a, l, cwd, resume) => { const box = l === 'write' || l === 'check' ? 'workspace-write' : 'read-only', all = ['--json', '--skip-git-repo-check', '--ignore-user-config', '--web-search', 'disabled', '-c', 'approval_policy="never"', '-c', 'windows.sandbox="unelevated"', '-c', 'sandbox_workspace_write.exclude_tmpdir_env_var=true', '-c', 'sandbox_workspace_write.exclude_slash_tmp=true', '-c', 'sandbox_workspace_write.network_access=false', '--disable', 'apps', '--disable', 'plugins', ...(l === 'none' ? ['--disable', 'shell_tool'] : []), ...(a.model ? ['-m', a.model] : [])]; return resume ? ['exec', 'resume', ...all, '-c', `sandbox_mode="${box}"`, resume, '-'] : ['exec', ...all, '-s', box, '-C', cwd, '-']; },
    line: (e, r) => { if (e.type === 'thread.started') r.session = e.thread_id; const i = e.item || {}; if (e.type === 'item.completed' && i.type === 'agent_message') r.text = i.text; if (e.type === 'turn.failed' || e.type === 'error') r.error = (e.error && e.error.message) || e.message || 'Codex stopped'; if (e.type === 'turn.completed') r.done = true; if (e.type === 'item.started') return i.type === 'command_execution' ? { name: 'Bash', input: { description: String(i.command || '').slice(0, 80) } } : i.type === 'file_change' ? { name: 'Edit', input: {} } : null; return null; },
  },
  gemini: { args: (a, l) => ['-p', '', '--output-format', 'json', '--approval-mode', l === 'write' ? 'auto_edit' : 'plan', '--allowed-mcp-server-names', 'none', '-e', 'none', '--skip-trust', ...(a.model ? ['-m', a.model] : [])], all: (out) => { const o = JSON.parse(out.slice(out.indexOf('{'))); if (o.error) throw new Error(o.error.message || 'Gemini stopped'); return o.response; } },
  own: { args: () => [], all: (out) => out.trim() },
};
function run(a, { level: l, cwd, prompt, resume, job, saw = () => {}, log = () => {} }) {
  return new Promise((ok, no) => {
    const how = HOW[a.id], at = a.id === 'own' ? find(a.command[0]) || (path.isAbsolute(a.command[0]) && fs.existsSync(a.command[0]) ? [a.command[0]] : null) : where(a.id); if (!at) return no(new Error(`${a.name} wasn’t found on this computer`));
    if (a.id === 'own' && l === 'write') return no(new Error(`${a.name} can answer and write documents, but not change projects. Choose Claude Code, Codex or Gemini for that`));
    const env = { ...process.env }; for (const k of ['ELECTRON_RUN_AS_NODE', 'OPENAI_API_KEY', 'CLAUDECODE']) delete env[k]; env.GIT_CONFIG_PARAMETERS = "'protocol.allow=never'"; /* git can't reach any other copy from here, so nothing is pushed */ if (l === 'none') prompt = 'Answer from the words below only. Do not open files or run anything.\n\n' + prompt;
    const c = spawn(at[0], [...at.slice(1), ...(a.id === 'own' ? a.command.slice(1) : []), ...how.args(a, l, cwd, resume)], { cwd, env, windowsHide: true }), r = { text: '', session: '' }; if (job) job.child = c; let out = '', buf = '', err = '';
    const time = setTimeout(() => { err = 'It took too long'; c.kill(); }, 45 * 6e4); c.stdout.setEncoding('utf8'); c.stdin.on('error', () => {}); c.stdin.end(prompt); c.stderr.on('data', (d) => { err = (err + d).slice(-500); });
    c.stdout.on('data', (d) => { log(d); out = (out + d).slice(-(1 << 24)); if (!how.line) return; buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const s = buf.slice(0, i); buf = buf.slice(i + 1); let e; try { e = JSON.parse(s); } catch { continue; } const u = how.line(e, r); if (u) saw(u); } });
    c.on('error', (e) => { clearTimeout(time); no(new Error(e.code === 'ENOENT' ? `${a.name} wasn’t found on this computer` : e.message)); });
    c.on('close', (code) => { clearTimeout(time); if (job) job.child = null; try { if (how.all) { if (code) throw new Error(err.trim() || `${a.name} ended early (${code})`); r.text = how.all(out); } else if (r.error || !r.done) throw new Error(r.error || err.trim() || `${a.name} ended early (${code})`); if (!String(r.text || '').trim()) throw new Error(`${a.name} gave no answer`); ok({ text: r.text, session: r.session }); } catch (e) { no(new Error(e.message.slice(0, 300))); } });
  });
}
module.exports = { AGENTS, HOW, find, there, chosen, level, run };
