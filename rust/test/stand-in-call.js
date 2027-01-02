'use strict';
// Plays Claude Code in the hidden terminal for rust/test/call.js: shows what the file "screen" says, and writes the chat down the way Claude Code does.
if (process.argv[2] === 'auth') { require('./stand-in-login'); return; }
if (process.argv[2] === 'mcp') process.exit(0); // asked which apps are connected: none. Staying open would keep a test from ending.
const fs = require('fs'), path = require('path'), a = process.argv.slice(2), d = process.env.TOKENLING_RPC, id = a[a.indexOf('--session-id') + 1], env = Object.keys(process.env).filter((k) => /^(CLAUDE|ANTHROPIC|ELECTRON)/.test(k));
fs.writeFileSync(path.join(d, 'started.json'), JSON.stringify({ a, cwd: process.cwd(), env, own: process.env.CLAUDE_CONFIG_DIR || '', tty: !!process.stdout.isTTY, pid: process.pid })); const show = fs.readFileSync(path.join(d, 'screen'), 'utf8'), chat = path.join(process.env.CLAUDE_CONFIG_DIR || d, 'projects', 'x', id + '.jsonl');
if (show === 'close') process.exit(0); if (show !== 'call') process.stdout.write(show); else { fs.mkdirSync(path.dirname(chat), { recursive: true }); fs.writeFileSync(chat, 'Started a call with Claude.\n'); let n = 0; setInterval(() => { const f = path.join(d, 'talk-' + n); if (fs.existsSync(f)) { fs.appendFileSync(chat, fs.readFileSync(f)); n++; } }, 30); } setInterval(() => {}, 1000);
