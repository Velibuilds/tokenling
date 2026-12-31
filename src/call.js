'use strict';
// A voice call with Claude Code, on the card. Listen, ask, read the answer out, listen again.
const { BrowserWindow, ipcMain, net, protocol, session, systemPreferences } = require('electron'), fs = require('fs'), path = require('path'), { pathToFileURL } = require('url');
const MODS = path.join(__dirname, '..', 'node_modules'), DIRS = { app: path.join(__dirname, 'voice'), lib: path.join(MODS, '@huggingface', 'transformers', 'dist'), ort: path.join(MODS, 'onnxruntime-web', 'dist') };
const MAC = process.platform === 'darwin', LANGS = ['en', 'ar', 'tr'], QUIET = 90000, WARM = 10 * 60000; // after a call the speech model stays loaded a while, with the microphone off
protocol.registerSchemesAsPrivileged([{ scheme: 'tokenling', privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true } }]);

class Call {
  // tell(state, status): idle, dialing or live. send(text): resolves with what to say, or '' when nothing should be said.
  constructor({ tell, send, lang }) { Object.assign(this, { tell, send }); this.lang = LANGS.includes(lang) ? lang : 'en'; this.state = 'idle'; this.turn = 0; ipcMain.on('voice', (e, o) => { if (this.win && !this.win.isDestroyed() && e.sender === this.win.webContents) this.got(o); }); }
  set(state, status) { this.state = state; this.tell(state, status); }
  start() {
    if (this.state !== 'idle') return; clearTimeout(this.cool); if (!fs.existsSync(path.join(DIRS.lib, 'transformers.min.js'))) return this.set('idle', `Calls need one install: close the cards, open ${MAC ? 'Tokenling.command' : 'Tokenling.cmd'}`);
    if (MAC && systemPreferences.getMediaAccessStatus('microphone') !== 'granted') { if (this.asking) return; this.asking = true; this.set('idle', 'Allow the microphone, then the call starts'); return void systemPreferences.askForMediaAccess('microphone').then((ok) => { this.asking = false; if (ok) this.start(); else this.set('idle', 'Allow it in System Settings, Privacy & Security, Microphone'); }); }
    this.phase = ''; this.set('dialing', 'Getting ready to listen...'); if (this.win && !this.win.isDestroyed() && this.open) return this.to({ do: 'start', lang: this.lang }); const s = session.fromPartition('persist:voice');
    if (!this.ready) { this.ready = true;
      s.protocol.handle('tokenling', (r) => { const p = decodeURIComponent(new URL(r.url).pathname).split('/').filter(Boolean), d = DIRS[p.length > 1 ? p[0] : 'app'], f = d && p.length <= 2 && path.join(d, path.basename(p[p.length - 1] || 'index.html')); return f && fs.existsSync(f) ? net.fetch(pathToFileURL(f).href) : new Response('', { status: 404 }); });
      const ours = (w) => !!this.win && !this.win.isDestroyed() && w === this.win.webContents; // the microphone, for this one page only
      s.setPermissionRequestHandler((w, what, ok) => ok(what === 'media' && ours(w))); s.setPermissionCheckHandler((w, what) => what === 'media' && (!w || ours(w))); }
    this.open = false; if (this.win && !this.win.isDestroyed()) this.win.destroy(); this.win = new BrowserWindow({ show: false, width: 300, height: 200, skipTaskbar: true, webPreferences: { session: s, preload: path.join(DIRS.app, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true, backgroundThrottling: false } });
    this.win.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); this.win.webContents.on('will-navigate', (e) => e.preventDefault()); this.win.webContents.on('render-process-gone', () => { this.end(); if (this.state !== 'idle') this.stop('The call dropped. Try again'); });
    this.win.loadURL('tokenling://voice/index.html').catch((e) => this.stop('Couldn’t start the call: ' + e.message.slice(0, 80)));
  }
  to(o) { if (this.win && !this.win.isDestroyed()) this.win.webContents.send('voice', o); }
  listen(status) { clearTimeout(this.quiet); const t = this.waiting && this.waiting.shift(); if (t) { this.turn++; this.phase = 'speaking'; this.to({ do: 'pause' }); this.set('live', 'A channel answered'); return void this.to({ do: 'speak', text: t }); } this.phase = ''; this.to({ do: 'listen' }); this.set('live', status || 'Listening. Just talk'); this.quiet = setTimeout(() => this.stop('Hung up, it was quiet'), QUIET); }
  async got(o) {
    if (o.kind === 'open') { this.open = true; if (this.state === 'dialing') this.to({ do: 'start', lang: this.lang }); return; } if (this.state === 'idle') return; const busy = this.phase === 'thinking' || this.phase === 'speaking';
    if (o.kind === 'loading') { if (this.phase !== 'hearing') { clearTimeout(this.quiet); this.set('live', `Listening. Speech model loading: ${o.n}%`); } } else if (o.kind === 'loaded') { if (!this.phase) this.listen(); else if (this.phase === 'caught') this.set('live', 'Thinking...'); }
    else if (o.kind === 'ready' || o.kind === 'nothing') { if (!busy) this.listen(); } else if (o.kind === 'spoken') { if (this.phase === 'speaking') this.listen(o.silent ? 'This computer has no voice for this language. Listening' : ''); }
    else if (o.kind === 'hearing') { this.phase = 'hearing'; clearTimeout(this.quiet); this.set('live', 'Hearing you...'); } else if (o.kind === 'caught') { this.phase = 'caught'; this.set('live', 'Thinking...'); } else if (o.kind === 'error') { this.stop(String(o.text).slice(0, 160)); this.end(); }
    else if (o.kind === 'heard') { clearTimeout(this.quiet); const n = ++this.turn; this.phase = 'thinking'; this.set('live', 'Thinking...'); this.to({ do: 'pause' }); const r = await this.send(String(o.text).slice(0, 4000)); if (n !== this.turn || this.state !== 'live') return; if (r) { this.phase = 'speaking'; this.set('live', 'Speaking'); this.to({ do: 'speak', text: r }); } else this.listen(); }
  }
  // Something to say that nobody asked for just now. It waits until you and the answer are finished.
  news(text) { this.waiting = [...(this.waiting || []), text].slice(-3); if (this.phase === '' && this.state === 'live') this.listen(); }
  language() { this.lang = LANGS[(LANGS.indexOf(this.lang) + 1) % LANGS.length]; this.to({ do: 'lang', lang: this.lang }); return this.lang; }
  // The shortcut: start talking, cut a long answer short, or hang up.
  press() { if (this.state === 'idle') this.start(); else if (this.phase === 'speaking') this.to({ do: 'skip' }); else this.stop(); }
  stop(status) { clearTimeout(this.quiet); this.turn++; this.phase = ''; this.waiting = []; this.to({ do: 'stop' }); clearTimeout(this.cool); this.cool = setTimeout(() => this.end(), WARM); this.set('idle', status || 'Call ended'); }
  end() { clearTimeout(this.cool); const w = this.win; this.win = null; this.open = false; if (w && !w.isDestroyed()) w.destroy(); }
}
module.exports = { Call };
