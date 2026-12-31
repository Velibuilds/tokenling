'use strict';
// What a Mac does differently: where programs are, what is playing, and starting when you log in.
const { execFile, execFileSync } = require('child_process'), fs = require('fs'), os = require('os'), path = require('path');
const MAC = process.platform === 'darwin', HOME = os.homedir();
// An app that isn't started from a terminal gets a short list of program folders, without Homebrew, nvm or Claude Code. The list from your own shell is added.
const MORE = [path.join(HOME, '.local', 'bin'), path.join(HOME, '.claude', 'local'), '/opt/homebrew/bin', '/usr/local/bin'];
const join = (...lists) => [...new Set(lists.flatMap((l) => String(l || '').split(':')).concat(MORE).filter((d) => d.startsWith('/')))].join(':');
function programs() {
  if (!MAC) return; let own = '';
  try { own = (/<<(.*?)>>/s.exec(execFileSync(process.env.SHELL || '/bin/zsh', ['-ilc', 'printf "<<%s>>" "$PATH"'], { timeout: 6000, killSignal: 'SIGKILL', encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] })) || [])[1]; } catch {}
  process.env.PATH = join(own, process.env.PATH);
}
const name = () => { try { return MAC ? execFileSync('id', ['-F'], { encoding: 'utf8', timeout: 3000 }).trim().split(/\s+/)[0] : ''; } catch { return ''; } };

// ---- Music: Spotify and Apple Music, asked only while one of them is open. macOS asks you once whether that is all right.
const ASK = (a, does) => `const a = Application(${JSON.stringify(a)}); ` + (does ? `a.${does}();` : `let o = { has: false }; try { const t = a.currentTrack, s = String(a.playerState()); if (s !== 'stopped') o = { has: true, playing: s === 'playing', title: t.name(), artist: t.artist(), pos: a.playerPosition(), dur: t.duration() ${a === 'Spotify' ? '/ 1000, cover: t.artworkUrl()' : ''} }; } catch (e) { if (/-1743|not allowed/i.test(String(e) + e.errorNumber)) o.denied = true; } JSON.stringify(o)`);
const DO = { play: 'playpause', next: 'nextTrack', prev: 'previousTrack' };
const run = (f, args) => new Promise((ok) => execFile(f, args, { timeout: 30000 }, (e, out) => ok(e ? '' : String(out).trim())));
function music(tell, wanted = () => true) {
  let app = '', key = '', last = '', timer, off = false;
  const say = (o) => { const j = JSON.stringify(o); if (j !== last) { last = j; tell(o); } };
  const look = async () => {
    let wait = 2500; try {
      if (wanted()) { app = ''; let o = { has: false }; for (const a of ['Spotify', 'Music']) if (await run('pgrep', ['-x', a])) { const x = JSON.parse(await run('osascript', ['-l', 'JavaScript', '-e', ASK(a)]) || '{}'); if (x.denied) { wait = 60000; o.denied = true; } if (x.has && (!o.has || (x.playing && !o.playing))) { o = x; app = a; } }
        const { cover, ...m } = o; say({ kind: 'media', ...m, ...(m.has ? { pos: Math.round(m.pos * 10) / 10, dur: Math.round(m.dur * 10) / 10 } : {}) });
        const k = m.has ? m.title + '|' + m.artist : ''; if (k !== key) { key = k; tell({ kind: 'art', data: '' }); if (/^https:\/\/[\w.-]+\.(scdn\.co|spotifycdn\.com)\//.test(cover || '')) { const b = Buffer.from(await (await fetch(cover, { signal: AbortSignal.timeout(8000) })).arrayBuffer()); if (key === k && b.length < 8 << 20) tell({ kind: 'art', data: b.toString('base64') }); } } }
    } catch {} if (!off) timer = setTimeout(look, wait);
  };
  look(); return { stdin: { writable: true, write: (s) => { const does = DO[String(s).trim()]; if (does && app) run('osascript', ['-l', 'JavaScript', '-e', ASK(app, does)]).then(() => { clearTimeout(timer); if (!off) look(); }); }, end: () => {} }, kill: () => { off = true; clearTimeout(timer); } };
}

// ---- Open at login, as a small file in your own LaunchAgents folder.
const AGENT = path.join(HOME, 'Library', 'LaunchAgents', 'tokenling.plist'), xml = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const plist = (exe, dir, env = {}) => `<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0"><dict>\n<key>Label</key><string>tokenling</string>\n<key>ProgramArguments</key><array><string>${xml(exe)}</string><string>${xml(dir)}</string></array>\n${Object.keys(env).length ? `<key>EnvironmentVariables</key><dict>${Object.entries(env).map(([k, v]) => `<key>${xml(k)}</key><string>${xml(v)}</string>`).join('')}</dict>\n` : ''}<key>RunAtLoad</key><true/>\n<key>ProcessType</key><string>Interactive</string>\n</dict></plist>\n`;
const atLogin = (file = AGENT) => fs.existsSync(file);
function setLogin(on, exe, dir, file = AGENT) { if (!on) return fs.rmSync(file, { force: true }); fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, plist(exe, dir, process.env.EVERYTHING_CLAUDE ? { EVERYTHING_CLAUDE: process.env.EVERYTHING_CLAUDE } : {})); }
module.exports = { MAC, programs, join, name, music, plist, atLogin, setLogin };
