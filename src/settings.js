'use strict';
// Your choices, in settings.json in your own Tokenling folder: which AI does the work, which calendar and mailbox, which WhatsApp chats.
const fs = require('fs'), path = require('path'), { execFile } = require('child_process');
const file = (root) => path.join(root, 'settings.json');
function read(root) { try { const o = JSON.parse(fs.readFileSync(file(root), 'utf8').replace(/^\uFEFF/, '')); return o && typeof o === 'object' && !Array.isArray(o) ? o : {}; } catch { return {}; } }
function write(root, o) { let was = {}; try { was = JSON.parse(fs.readFileSync(file(root), 'utf8').replace(/^\uFEFF/, '')); } catch (e) { if (e.code !== 'ENOENT') throw new Error('settings.json can’t be read. Fix it or delete it'); } const n = { ...was, ...o }; for (const k in n) if (n[k] === undefined) delete n[k]; fs.mkdirSync(root, { recursive: true }); fs.writeFileSync(file(root) + '.new', JSON.stringify(n, null, 2)); fs.renameSync(file(root) + '.new', file(root)); return n; }
// The apps connected to your Claude, by the names Claude Code gives them. Only names come back.
const apps = (exe, pre = []) => new Promise((ok) => execFile(exe, [...pre, 'mcp', 'list'], { timeout: 60000, windowsHide: true }, (_e, out) => ok(names(out))));
const names = (out) => String(out || '').split('\n').map((l) => /^(claude\.ai [^:]+):.*(?:✔|✓) Connected/.exec(l.trim())).filter(Boolean).map((m) => m[1]);
module.exports = { read, write, apps, names };
