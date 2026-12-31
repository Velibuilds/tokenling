'use strict';
// A call is Claude's own: Claude Code runs /voice call in Everything's call folder, in a terminal that stays out of sight.
// That Claude gets the same rules and the same view of your work. What you ask for it writes as a small file, and Tokenling carries it out.
const crypto = require('crypto'), fs = require('fs'), os = require('os'), path = require('path'), { NEVER, Runner } = require('./runner'), { RULE } = require('./ask');
const NAME = /^[a-z0-9][a-z0-9-]{0,60}\.json$/i, MAX = 20000;
const HOW = `This is a voice call. Speak in one or two short sentences, with no file paths, ids or code, and never read a file or JSON out loud.
To get something done, use the Write tool instead of ending with DO lines: one file per thing in the folder do, with a new short name such as do/fix-header.json. Its content is exactly one of the objects below, without "DO:", plus "said": the person's own words. Tokenling carries it out within a few seconds and writes what happened in a file with the same name ending in .answer.txt. Read that before you say it worked. Never write anywhere else, and never do the work yourself.
Read NOW.md before you answer anything about projects, jobs, documents or channels. It is kept up to date, so read it again each time. Your notes from other chats are in ../memory.md.`;
const ALLOW = ['Read', 'Glob', 'Grep', 'Write(do/**)', 'Edit(do/**)']; // only its own requests
// What came of it, for the chat.
const DID = { project: (o) => `I made the project ${o.name}.`, work: (o) => `An agent is working on it in ${o.project}.`, tell: (o) => `I asked ${o.channel}.`, change: () => 'I passed on the change.', stop: () => 'I stopped it.', remember: () => 'I’ll remember that.', paper: () => 'I’m preparing the document.', invite: () => 'The invite is ready for your yes.', message: () => 'The message is ready for your yes.' };
const plain = (s) => s.replace(/\x1b\][^\x07\x1b]*(\x07|\x1b\\)/g, '').replace(/\x1b\[[0-9;?<>=]*[A-Za-z]/g, ' ').replace(/\s+/g, ' ');
// What the hidden terminal shows, in words for the card. Signing in and trusting the folder are yours to do, in a window you can see.
const STOPS = [[/Unknown mode: .{0,3}call/i, 'This Claude account doesn’t have voice calls yet. Sign in for calls with one that does', 'own'], [/Select login method|Please run \/login|Not logged in|Choose the text style|Invalid API key/i, 'Claude isn’t signed in for calls yet', 'own'], [/trust this folder|trust the files|Do you trust|Is this a project you/i, 'One thing first: tell Claude you trust its call folder', 'trust'], [/microphone.{0,60}(denied|access|not found|unavailable)|No microphone/i, 'Claude can’t use the microphone. Check it in your privacy settings']];
// npm can lose the right to run on the little helper a Mac needs for this.
function terminal() { if (process.platform === 'darwin') { const d = path.join(__dirname, '..', 'node_modules', 'node-pty', 'prebuilds'); try { for (const n of fs.readdirSync(d)) if (n.startsWith('darwin')) fs.chmodSync(path.join(d, n, 'spawn-helper'), 0o755); } catch {} } return require('node-pty'); }
class Call {
  // words(): the lists Everything gets with every message. act(o, said): does one thing, resolves with '' or what went wrong.
  constructor({ dir, own, words, act, tell = () => {}, pty = terminal, cmd = () => Runner.cmd(), log = () => {}, save = () => {} }) { Object.assign(this, { dir, own, words, act, tell, pty, cmd, log, save }); this.at = 0; this.state = 'idle'; }
  file(...p) { return path.join(this.dir, ...p); }
  put(name, text) { const f = this.file(name); let was = ''; try { was = fs.readFileSync(f, 'utf8'); } catch {} if (was === text) return; fs.writeFileSync(f + '.new', text); fs.renameSync(f + '.new', f); }
  room() {
    fs.mkdirSync(this.file('do'), { recursive: true }); fs.mkdirSync(this.file('.claude'), { recursive: true });
    this.put('CLAUDE.md', `# Everything, on a call\n\nYou are Everything, the main Claude of the person who is calling. You see all of their work.\n\n${HOW}\n\n${RULE}\n`);
    this.put(path.join('.claude', 'settings.json'), JSON.stringify({ permissions: { allow: ALLOW, deny: NEVER } }, null, 2)); this.now();
  }
  now() { this.put('NOW.md', this.words() + '\n'); }
  set(state, status, fix = '') { this.state = state; this.fix = fix; this.tell(state, status, fix); }
  // Calls can have a Claude sign-in of their own, so the account you work with stays as it is.
  env() { const env = { ...process.env }; for (const k of Object.keys(env)) if (/^(CLAUDE(?!_CONFIG_DIR)|ANTHROPIC|ELECTRON_RUN)/.test(k)) delete env[k]; if (fs.existsSync(this.own)) env.CLAUDE_CONFIG_DIR = this.own; return env; }
  home() { return this.env().CLAUDE_CONFIG_DIR || path.join(os.homedir(), '.claude'); }
  // Who a Claude folder is signed in as. The browser likes to pick the account it already knows, so the sign-in for calls can end up on the same one.
  who(f) { try { return (JSON.parse(fs.readFileSync(f, 'utf8')).oauthAccount || {}).accountUuid || ''; } catch { return ''; } }
  signed() { return this.who(path.join(this.own, '.claude.json')); }
  same() { const a = this.signed(); return !!a && a === this.who(this.main || path.join(os.homedir(), '.claude.json')); }
  // What was said, both sides, as Claude Code writes it down during the call.
  words2(t) { const out = []; for (const l of t.split('\n')) { if (!l.includes('"voice_call_talk"')) continue; let j; try { j = JSON.parse(l); } catch { continue; } if (j.subtype !== 'voice_call_talk') continue; const s = String(j.content || '').replace(/^\[TALK FROM A VOICE CALL[^\]]*\]\s*/, ''), p = s.split(/(?:^|\n)(User|Claude) \(voice\): /).slice(1); for (let i = 0; i + 1 < p.length; i += 2) if (p[i + 1].trim()) out.push({ at: Date.parse(j.timestamp) || 0, who: p[i] === 'User' ? 'you' : 'claude', text: p[i + 1].trim().slice(0, 4000) }); } return out; }
  keep(id, t) { const c = this.rec, talk = this.words2(t); if (!c || c.id !== id || talk.length === c.talk.length) return; c.talk = talk; c.at = Date.now(); this.save({ ...c }); }
  // Claude notes in the chat's own file that the call started and ended. That is surer than reading the screen.
  noted(id) { const d = path.join(this.home(), 'projects'); let l = []; try { l = fs.readdirSync(d); } catch {} for (const n of l) { let t; try { t = fs.readFileSync(path.join(d, n, id + '.jsonl'), 'utf8'); } catch { continue; } this.keep(id, t); const a = t.lastIndexOf('Started a call with Claude'), b = t.lastIndexOf('Ended the call'); return a < 0 ? '' : b > a ? 'ended' : 'started'; } return ''; }
  start() {
    if (this.state !== 'idle') return; this.room(); this.at = Date.now(); this.watch(); this.set('dialing', 'Calling Claude...'); const id = crypto.randomUUID(), [exe, ...pre] = this.cmd(); let out = '', p;
    try { p = this.pty().spawn(exe, [...pre, '--session-id', id, '--permission-mode', 'dontAsk', '--strict-mcp-config', '--mcp-config', '{"mcpServers":{}}', '--allowedTools', ALLOW.join(','), '--disallowedTools', NEVER.join(','), '--', '/voice call'], { cols: 120, rows: 40, cwd: this.dir, env: this.env() }); } catch (e) { return this.set('idle', 'The call couldn’t start: ' + e.message.slice(0, 100)); }
    this.rec = { id, start: Date.now(), at: Date.now(), talk: [], did: [] }; this.term = p; const began = Date.now(), done = (why, fix) => { if (this.term !== p) return; this.term = null; clearInterval(this.eye); this.noted(id); this.recTill = Date.now() + 6e4; try { p.kill(); } catch {} this.set('idle', why, fix); }; this.done = done;
    p.onData((d) => { out = (out + d).slice(-20000); }); p.onExit(() => done(this.state === 'live' ? 'Call ended' : 'Claude closed before the call started'));
    this.eye = setInterval(() => {
      const n = this.noted(id); this.at = Date.now(); if (n === 'ended') return done('Call ended'); if (n === 'started') { if (this.state !== 'live') this.set('live', 'On a call. Just talk'); return; }
      const t = plain(out), s = STOPS.find(([r]) => r.test(t)); if (s) return done(s[2] === 'own' && /Unknown mode/i.test(t) && this.same() ? 'Calls are signed in with the same account as your agents, and it has no voice calls. Sign in with your other one' : s[1], s[2]); if (Date.now() - began > 40000) done('The call didn’t start. Try again');
    }, 500);
  }
  hangUp() { if (this.done) this.done('Call ended'); }
  press() { if (this.state === 'idle') this.start(); else this.hangUp(); }
  // Requests that were left from before are carried out too, once each: a file with an answer is done.
  watch() { if (this.timer || !fs.existsSync(this.file('do'))) return; this.timer = setInterval(() => this.look(), 1000); if (this.timer.unref) this.timer.unref(); }
  async look() {
    if (this.busy) return; this.busy = true;
    try {
      let l = []; try { l = fs.readdirSync(this.file('do')); } catch {}
      for (const n of l.filter((x) => NAME.test(x) && !l.includes(x.replace(/\.json$/i, '.answer.txt')))) {
        const f = this.file('do', n), st = fs.statSync(f); if (Date.now() - st.mtimeMs < 300) continue; let o = null, r; try { if (st.size < MAX) o = JSON.parse(fs.readFileSync(f, 'utf8').replace(/^\uFEFF/, '')); } catch {}
        this.at = Date.now(); if (!o || typeof o !== 'object' || !o.do) r = 'That file can’t be read. Write it again under a new name.'; else { const { said, ...what } = o; try { r = await this.act(what, String(said || '').slice(0, 2000)); } catch (e) { r = e.message.slice(0, 200); } const did = r || (DID[what.do] || (() => 'Done.'))(what); if (this.rec && this.rec.talk.length && (this.state !== 'idle' || Date.now() < this.recTill)) { this.rec.did.push(did); this.rec.at = Date.now(); this.save({ ...this.rec }); } else this.log(what, String(said || ''), did); }
        fs.writeFileSync(f.replace(/\.json$/i, '.answer.txt'), r ? 'Not done: ' + r : 'Done.'); this.told = 0;
      }
      if (Date.now() - this.at < 2 * 36e5 && Date.now() - (this.told || 0) > 5000) { this.told = Date.now(); this.now(); }
    } catch (e) { console.error('call', e.message); } finally { this.busy = false; }
  }
  stop() { this.hangUp(); clearInterval(this.timer); this.timer = null; }
}
module.exports = { Call, ALLOW };
