'use strict';
// Plays Claude Code for rust/test/core.js, over the same lines of JSON the real one uses. say.json in TOKENLING_RPC holds [pattern, answer] pairs, and the first pattern found in the message is used.
// An answer: { text, steps, live, wait: hold until a file with this name is there, fail, session }.
const fs = require('fs'), path = require('path'), d = process.env.TOKENLING_RPC, a = process.argv.slice(2), arg = (k) => { const i = a.indexOf(k); return i < 0 ? '' : a[i + 1]; }, chat = a.includes('--input-format');
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n'), nap = (ms) => new Promise((r) => setTimeout(r, ms)); let raw = '', heard = [], ended = false, done = 0, going = false;
const note = (p) => { const f = path.join(d, 'saw', `${Date.now()}-${process.pid}-${Math.random()}`); fs.writeFileSync(f + '.tmp', JSON.stringify({ cwd: process.cwd(), mode: arg('--permission-mode'), turns: arg('--max-turns'), allow: arg('--allowedTools'), resume: arg('--resume'), chat, p, ...(process.env.TOKENLING_TOOLS ? { tools: arg('--tools'), never: arg('--disallowedTools') } : {}) })); fs.renameSync(f + '.tmp', f + '.json'); };
async function go() {
  if (going) return; going = true;
  while (done < heard.length) {
    const p = heard[done++]; if (chat) out({ type: 'user', isReplay: true, message: { role: 'user', content: p } }); note(p); const say = JSON.parse(fs.readFileSync(path.join(d, 'say.json'), 'utf8')), r = (say.find(([m]) => new RegExp(m).test(p)) || [0, { text: 'Nothing to say.' }])[1];
    if (r.live) { out({ type: 'stream_event', event: { type: 'message_start' } }); for (const t of r.live) out({ type: 'stream_event', event: { type: 'content_block_delta', delta: { type: 'text_delta', text: t } } }); }
    for (const s of r.steps || []) out({ type: 'assistant', message: { content: [s] } });
    if (r.wait) while (!fs.existsSync(path.join(d, r.wait))) await nap(5);
    if (r.fail) out({ type: 'result', is_error: true, result: r.fail }); else out({ type: 'result', is_error: false, result: r.text, session_id: r.session || 's1' });
  }
  going = false; if (ended) process.exit(0);
}
process.stdin.setEncoding('utf8'); process.stdin.on('data', (x) => { raw += x; if (!chat) return; let i; while ((i = raw.indexOf('\n')) >= 0) { heard.push(JSON.parse(raw.slice(0, i)).message.content); raw = raw.slice(i + 1); } go(); });
process.stdin.on('end', () => { ended = true; if (!chat) heard.push(raw); if (!going) go(); });
