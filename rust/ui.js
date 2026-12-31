'use strict';
// Collects the card pages for the Rust app into rust/ui.
const fs = require('fs'), path = require('path'), src = path.join(__dirname, '..', 'src'), out = path.join(__dirname, 'ui');
fs.rmSync(out, { recursive: true, force: true }); fs.mkdirSync(path.join(out, 'web'), { recursive: true });
for (const f of ['style.css', 'looks.css', 'look.js', 'place.js', 'app.js', 'home.js', 'more.js', 'pipe.js', 'chan.js', 'sprites.js', 'web/web.js', 'web/qrcode.js']) fs.copyFileSync(path.join(src, f), path.join(out, f));
fs.copyFileSync(path.join(__dirname, 'shell.js'), path.join(out, 'shell.js')); fs.cpSync(path.join(__dirname, '..', 'fonts'), path.join(out, 'fonts'), { recursive: true });
fs.writeFileSync(path.join(out, 'index.html'), fs.readFileSync(path.join(src, 'index.html'), 'utf8').replace('<script src="web/web.js">', '<script src="shell.js"></script><script src="web/web.js">'));
