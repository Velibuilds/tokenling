'use strict';
// Carries on a finished Claude Code chat with what you write. While another program has that chat open it goes on in a copy, because two programs writing in one chat split it.
const { spawn } = require('child_process'), P = require('./projects'), Talk = require('./talk'), { Runner } = require('./runner');
const runs = new Map(), ended = new Map();
// Without the list of open chats nobody can tell, and then a copy is the safe way.
const holder = (id) => { const on = P.open(); return on ? on.get(id) : {}; };
const elsewhere = (id) => !runs.has(id) && !!holder(id), mark = (c) => { const e = ended.get(c.id); return runs.has(c.id) ? { ...c, state: 'working', mine: true } : e && c.at < e.at + 1000 ? { ...c, state: 'waiting', ...(e.why ? { error: e.why } : {}) } : c; }; // its file alone can't tell that a run broke off
function send(id, text, changed) {
  const on = runs.get(id); if (on) { if (!on.say(text)) throw new Error('It’s just finishing. Send it again in a moment'); return { id, copy: false }; } // read after the step it is on
  const c = P.chats().map(mark).find((x) => x.id === id), held = holder(id); if (!c) throw new Error('This chat isn’t on the list any more. You’ll find it under History');
  if (c.state === 'working' || (held && held.status && held.status !== 'idle')) throw new Error('It’s still working. Write to it when it’s done'); if (!P.isDir(c.cwd)) throw new Error('The folder of this chat isn’t there any more');
  // It keeps the permissions it had, except that nothing runs unchecked from here: what would need a yes is refused.
  const { mode } = Talk.talk(id), args = ['-p', '--input-format', 'stream-json', '--output-format', 'stream-json', '--replay-user-messages', '--verbose', '--strict-mcp-config', '--mcp-config', '{"mcpServers":{}}', '--permission-prompts', 'none', '--permission-mode', mode === 'bypassPermissions' ? 'auto' : mode || 'default', '--resume', id, ...(held ? ['--fork-session', `--name=${c.title.replace(/ \(copy\)$/, '')} (copy)`] : [])];
  return new Promise((ok, no) => {
    // Its own mark, because chats marked as started by a script are left out of the lists.
    const cmd = Runner.cmd(), k = spawn(cmd[0], [...cmd.slice(1), ...args], { cwd: c.cwd, env: { ...Runner.env(), CLAUDE_CODE_ENTRYPOINT: 'tokenling' }, windowsHide: true }); let buf = '', err = '', at = id, bad = '', sent = 0, heard = 0, over = false, told = false;
    const put = (x) => k.stdin.write(JSON.stringify(x) + '\n'), run = { kill: () => k.kill(), say: (s) => { if (over) return false; sent++; put({ type: 'user', message: { role: 'user', content: s } }); return true; }, stop: () => { if (run.stopped) return; run.stopped = true; put({ type: 'control_request', request_id: 'stop', request: { subtype: 'interrupt' } }); run.late = setTimeout(run.kill, 5000); } };
    const end = (why) => { clearTimeout(run.late); over = true; runs.delete(id); runs.delete(at); if (!told) no(new Error(why || 'Claude Code ended early')); else ended.set(at, { at: Date.now(), why: run.stopped ? '' : why }); changed(); };
    runs.set(id, run); k.stdin.on('error', () => {}); k.stdout.setEncoding('utf8'); k.stderr.on('data', (d) => { err = (err + d).slice(-500); }); run.say(text);
    k.stdout.on('data', (d) => { buf += d; let i; while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); let e; try { e = JSON.parse(l); } catch { continue; }
      if (e.type === 'system' && e.subtype === 'init' && e.session_id !== at) { runs.delete(at); at = e.session_id; runs.set(at, run); }
      if (e.type === 'user' && e.isReplay) { heard++; if (!told) { told = true; changed(); ok({ id: at, copy: at !== id }); } }
      if (e.type === 'result' && !e.is_error && !e.num_turns && heard < sent) { heard++; if (!told) { told = true; ok({ id: at, copy: at !== id }); } } // a command like /context is answered without being said back
      if (e.type === 'result') { if (e.is_error) bad = String(e.result || e.subtype); if (e.is_error || heard >= sent) { over = true; k.stdin.end(); } } } });
    k.on('error', (e) => end(e.code === 'ENOENT' ? 'Claude Code wasn’t found on this computer' : e.message)); k.on('close', (code) => end(bad || (code ? err.trim() || 'Claude Code ended early (' + code + ')' : '')));
  });
}
module.exports = { send, mark, elsewhere, stop: (id) => { const r = runs.get(id); if (r) r.stop(); }, stopAll: () => { for (const r of runs.values()) r.kill(); } };
