'use strict';
// Plays Claude Code for the tests: hands the prompt to the test, and prints its answer the way Claude Code does.
if (process.argv[2] === 'auth') { require('./stand-in-login'); return; }
const fs = require('fs'), path = require('path'), a = process.argv.slice(2), d = process.env.TOKENLING_RPC;
const n = `agent-${process.pid}-${Date.now()}.json`, ask = path.join(d, 'ask', n), reply = path.join(d, 'reply', n);
let p = '';
process.stdin.on('data', (x) => { p += x; });
process.stdin.on('end', () => {
  fs.writeFileSync(ask + '.tmp', JSON.stringify({ what: 'claude', a: [process.cwd(), a[a.indexOf('--permission-mode') + 1], [], 0, p] }));
  fs.renameSync(ask + '.tmp', ask);
  const t = setInterval(() => {
    let r; try { r = JSON.parse(fs.readFileSync(reply, 'utf8')); } catch { return; }
    clearInterval(t); console.log(JSON.stringify({ type: 'result', is_error: !!r.error, result: r.error || r.text, session_id: 's' }));
  }, 4);
});
