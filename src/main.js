'use strict';
const { History, owner } = require('./history'), Talk = require('./talk'), Carry = require('./carry'), Smart = require('./smart'), mac = require('./mac'), { MAC } = mac; let history = null; mac.programs(); // before anything looks for a program
const { app, BrowserWindow, safeStorage, nativeTheme, ipcMain, Tray, Menu, globalShortcut, nativeImage, shell, screen, dialog, systemPreferences, Notification } = require('electron');
const fs = require('fs'), os = require('os'), path = require('path');
const { Core } = require('./core'), { Runner } = require('./runner'), { Channels, MAINID } = require('./channels'), { Acts } = require('./acts'), board = require('./board'), { Orca } = require('./orca'), { Call } = require('./call'), { Meetings } = require('./meetings'), { Papers } = require('./papers'), { Flow } = require('./flow'), { Outbox } = require('./outbox'), { WhatsApp } = require('./whatsapp'), { Team } = require('./team'), settings = require('./settings'), looks = require('./looks'), agents = require('./agents'), projects = require('./projects'), { Keepers } = require('./keepers'), { view } = require('./view'), { Phone } = require('./server'), desk = require('./desktop'), { Collector } = require('./usage/collector');
const REAL = process.env.EVERYTHING_CLAUDE || (process.platform === 'win32' ? 'C:\\Everything Claude' : path.join(os.homedir(), 'Everything Claude'));
// Claude is the only card that is always there. The pipeline and Your yes come by themselves, the rest when you ask.
const CARDS = { claude: 'Everything', pipe: 'The pipeline', yes: 'Your yes', chan: 'Channels', clients: 'Clients', stats: 'Usage', music: 'Music', notes: 'Decisions', phone: 'Phone and tablet' }, KEYS = Object.keys(CARDS), OWN = ['pipe', 'yes'], W = 650, GAP = 26, TALLEST = 1054;
const high = { claude: 340, pipe: 360, yes: 388, chan: 520, clients: 430, stats: 320, music: 260, notes: 314, phone: 300 }, wins = {}, spots = {}, asked4 = new Set();
let tray, team = null, demoDir, demo = process.argv.includes('--demo'), placing = false, lifted = false, moon = null, index = null, helper = null, caller = null, orca = null, acts = null, mem = board.memory(), pipe = [], topped = false, topTill = 0, hotkey = '', channels = null, chan = '', asked = '', askedAll = '', collector, core, phone, link = { tail: 'missing' };
let cfg = { moved: {}, behind: true }, me = { call: 'idle', status: 'Call, and just talk' }, media = { has: false }, art = '';
let wall = null; // the board, a normal window
// The other layout: one window with the chat, the channels and the widgets in it, instead of cards on the desktop.
let studio = null, layout = 'window', within = [];
const oneWin = () => layout === 'window', cardOf = (f) => { try { return new URL(f.url).searchParams.get('card') || ''; } catch { return ''; } };
const inside = (c, ch, d) => { if (studio) for (const f of studio.webContents.mainFrame.framesInSubtree) if (f.parent && (c === 'wall' ? /wall\.html/.test(f.url) : cardOf(f) === c)) try { f.send(ch, d); } catch {} };
const isBoard = (e) => (!!wall && e.sender === wall.webContents) || (!!studio && e.sender === studio.webContents);
const cfgFile = () => path.join(app.getPath('userData'), 'cards.json');
const save = () => { try { fs.writeFileSync(cfgFile(), JSON.stringify(cfg, null, 2)); } catch (e) { console.error('settings:', e.message); } };
const root = () => (demo ? demoDir : REAL);
const each = (f) => KEYS.forEach((c) => wins[c] && !wins[c].isDestroyed() && f(wins[c], c));
const send = (c, ch, d) => { if (studio) { if (c === 'claude') studio.webContents.send(ch, d); inside(c, ch, d); } if (wins[c] && !wins[c].isDestroyed()) wins[c].webContents.send(ch, d); };
// An unexpected error goes to log.txt instead of a box that freezes every card.
for (const e of ['uncaughtException', 'unhandledRejection']) process.on(e, (x) => { console.error(x); try { fs.appendFileSync(path.join(app.getPath('userData'), 'log.txt'), new Date().toISOString() + ' ' + (x && x.stack || x) + '\n'); } catch {} });
if (!app.requestSingleInstanceLock()) app.quit();
app.on('second-instance', () => lift());

// ---- the Everything Claude folder
let last = null, gone = false, told = '', begun = false;
const withPipe = (s) => ({ ...s, pipe });
// A Windows or Mac notification, only when you aren't looking at Tokening anyway.
let known = null, wasBusy = new Map();
function ring(title, body, to) { if (demo || !Notification.isSupported() || settings.read(REAL).notify === false || BrowserWindow.getFocusedWindow()) return; const n = new Notification({ title, body: String(body || '').replace(/\*\*|`/g, '').replace(/\s+/g, ' ').slice(0, 180) }); n.on('click', () => { if (oneWin()) { openStudio(); if (studio) setTimeout(() => studio.webContents.send('go', to), 300); } else lift(); }); n.show(); }
function newsOf(d) { const l = [...d.approvals, ...(d.needs || [])], ids = new Set(l.map((a) => a.id)); if (known && !demo) { const n = l.filter((a) => !known.has(a.id)); if (n.length === 1) ring('Needs your yes', n[0].title, { t: 'chat', id: MAINID }); else if (n.length) ring('Needs your yes', n.length + ' things are waiting for you', { t: 'chat', id: MAINID }); } if (!demo) known = ids; }
function push(d) { last = d; newsOf(d); if (phone) phone.send('data', d); refresh(); tellAsk(); }
function resetDemo() {
  demoDir = path.join(app.getPath('temp'), 'tokenling-demo-' + process.pid); fs.rmSync(demoDir, { recursive: true, force: true }); fs.cpSync(path.join(__dirname, '..', 'demo'), demoDir, { recursive: true });
  // Keep the made-up times recent, whatever day the demo is opened.
  const shift = Date.now() - Date.parse('2026-12-30T13:10:00Z');
  for (const d of ['tasks', 'decisions', 'approvals/waiting', '.']) for (const f of fs.readdirSync(path.join(demoDir, d))) if (f.endsWith('.json')) {
    const file = path.join(demoDir, d, f);
    fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/"(updated|last)": "([^"]+)"/g, (_m, k, v) => `"${k}": "${new Date(Date.parse(v) + shift).toISOString()}"`));
  }
}
const setDemo = (on) => { demo = !!on; mem = board.memory(); if (demo) resetDemo(); core.setDemo(demo, demoDir); };

// ---- where the cards sit. Drawn for a 1920 x 1080 screen, scaled with the monitor.
const scaleOf = (d) => { const wa = d.workArea; return Math.min(Math.max(d.bounds.width / 1920, d.bounds.height / 1080), (wa.height - 16) / TALLEST); };
const home = () => screen.getAllDisplays().find((d) => d.id === cfg.screen) || (moon && screen.getDisplayNearestPoint(moon)) || screen.getPrimaryDisplay();
const onScreen = (p) => screen.getAllDisplays().find((d) => p.x >= d.bounds.x - 300 && p.x < d.bounds.x + d.bounds.width - 60 && p.y >= d.bounds.y - 40 && p.y < d.bounds.y + d.bounds.height - 60);
// When the first screen is full, widgets go to another one when there is one: the one you picked, or the next one along.
const second = (d0) => { const l = screen.getAllDisplays().filter((d) => d.id !== d0.id); return l.find((d) => d.id === cfg.screen2) || l.sort((a, b) => Math.abs(a.bounds.x - d0.bounds.x) - Math.abs(b.bounds.x - d0.bounds.x))[0] || null; };
const alive = (c) => wins[c] && !wins[c].isDestroyed();
// Opens and closes windows so the screen matches what is going on, and passes the news to the ones that are open.
function refresh() {
  if (!last || !begun || app.quitting) return; pipe = board.pipeline(last, mem); const auto = board.wanted(last, mem, pipe), want = new Set(['claude', ...auto, ...asked4]);
  if (oneWin()) { const l = KEYS.filter((c) => want.has(c) && !['claude', 'chan'].includes(c)); want.clear(); if (l.join() !== within.join()) { within = l; if (studio) studio.webContents.send('widgets', widgets()); } }
  for (const c of KEYS) if (want.has(c) && !alive(c)) make(c); else if (!want.has(c) && alive(c) && !(OWN.includes(c) && wins[c].isFocused())) { wins[c].destroy(); delete wins[c]; delete spots[c]; place(); away(); }
  const d = withPipe(last), k = JSON.stringify({ ...d, at: 0 }); if (k !== told) { told = k; for (const c of ['pipe', 'yes', 'notes', 'chan', 'clients']) send(c, 'data', d); if (wall) wall.webContents.send('data', d); if (studio) { studio.webContents.send('data', d); inside('wall', 'data', d); } }
}
const widgets = () => ({ list: within, all: Object.fromEntries(KEYS.filter((c) => !['claude', 'chan'].includes(c)).map((c) => [c, CARDS[c]])) }), up = (c) => (oneWin() ? within.includes(c) : !!alive(c));
const keepOpen = () => { cfg.open = [...asked4]; save(); }; // the widgets that come back after a restart
// ---- the look. A window's glass is set when it is made, so a new look makes the windows again.
let look = 'pixel', picker = null;
const dress = () => ({ look, ...(looks.frost(look) ? { frost: '1' } : {}) }), theme = () => { nativeTheme.themeSource = { glass: 'dark', liquid: 'light', paper: 'light' }[look] || 'system'; };
function setLook(l) {
  if (!Object.hasOwn(looks.LOOKS, l)) return; set({ look: l }); const now = looks.chosen(REAL); if (now === look) return; look = now; theme(); told = ''; if (phone) phone.send('look', look); if (studio) studio.webContents.send('look', look);
  const open = KEYS.filter(alive), board2 = !!wall; for (const c of open) { wins[c].destroy(); delete wins[c]; make(c); } if (board2) { const w = wall; w.once('closed', openWall); w.close(); } if (picker) picker.moveTop();
}
function pickLook() {
  if (picker) { picker.show(); return picker.focus(); } const a = home().workArea, width = Math.min(960, a.width), height = Math.min(910, a.height);
  const w = picker = new BrowserWindow({ width, height, x: a.x + ((a.width - width) >> 1), y: a.y + ((a.height - height) >> 1), minWidth: 420, minHeight: 420, show: false, title: 'Pick a look', backgroundColor: '#1d1a17', autoHideMenuBar: true, webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true } });
  if (!MAC) w.setMenu(null); w.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); w.webContents.on('will-navigate', (e) => e.preventDefault()); w.once('ready-to-show', () => w.show()); w.on('closed', () => { picker = null; }); w.loadFile(path.join(__dirname, 'pick.html')).catch((e) => console.error('looks:', e.message));
}
const showCard = (c) => { if (c === 'wall') return openWall(); if (oneWin()) { if (c === 'chan') return goStudio({ t: 'chat', id: chan || MAINID }); asked4.add(c); keepOpen(); refresh(); return goStudio({ t: 'widget', id: c }); } asked4.add(c); keepOpen(); gone = false; refresh(); if (alive(c)) wins[c].showInactive(); topTill = Date.now() + 8000; layer(); };
// ---- the one window. Closing it puts it away, Tokening goes on in the tray.
// On a Mac a window that hides in full screen leaves an empty black screen behind, so it leaves full screen first.
const putAway = (w) => { if (MAC && w.isFullScreen()) { w.once('leave-full-screen', () => w.hide()); w.setFullScreen(false); } else w.hide(); };
function openStudio() {
  if (studio) { if (studio.isMinimized()) studio.restore(); studio.show(); return Promise.resolve(studio.focus()); } const b = cfg.studio || {}, on = Number.isFinite(b.x) && onScreen(b), a = (on || home()).workArea, width = Math.min(b.width || 1480, a.width), height = Math.min(b.height || 900, a.height), mac = process.platform === 'darwin';
  const w = studio = new BrowserWindow({ width, height, x: on ? b.x : a.x + ((a.width - width) >> 1), y: on ? b.y : a.y + ((a.height - height) >> 1), minWidth: 760, minHeight: 480, show: false, title: 'Tokening', backgroundColor: '#1a1a19', autoHideMenuBar: true, titleBarStyle: mac ? 'hiddenInset' : 'hidden', ...(mac ? {} : { titleBarOverlay: { color: '#00000000', symbolColor: '#b4b2a8', height: 46 } }), webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, nodeIntegrationInSubFrames: true, sandbox: true } });
  if (!mac) w.setMenu(null); w.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); w.webContents.on('will-navigate', (e) => e.preventDefault()); w.webContents.on('will-frame-navigate', (e) => { if (!/^file:/.test(e.url)) e.preventDefault(); }); w.webContents.on('context-menu', (_e, p) => { if (!p.isEditable && !p.selectionText) openMenu(w); else Menu.buildFromTemplate([{ role: 'cut', enabled: p.isEditable }, { role: 'copy' }, { role: 'paste', enabled: p.isEditable }]).popup({ window: w }); });
  w.webContents.on('did-frame-finish-load', (_e, top) => { if (!top) tellMedia(); }); const keep = () => { cfg.studio = { ...w.getNormalBounds(), max: w.isMaximized() }; save(); }; w.once('ready-to-show', () => { if (b.max) w.maximize(); w.show(); });
  w.on('close', (e) => { keep(); if (!app.quitting && oneWin()) { e.preventDefault(); putAway(w); } }); w.on('closed', () => { studio = null; }); return w.loadFile(path.join(__dirname, 'window.html'), { query: { look: 'window' } }).catch((e) => console.error('window:', e.message));
}
const goStudio = (to) => Promise.resolve(openStudio()).then(() => { if (studio) studio.webContents.send('go', to); });
function setLayout(l) {
  if (l === layout || !['cards', 'window'].includes(l)) return; set({ layout: l === 'window' ? undefined : l }); layout = l; told = ''; within = []; gone = false; if (!oneWin()) { if (MAC) app.dock.hide(); make('claude').then(() => { if (studio) studio.destroy(); refresh(); if (!looks.picked(REAL)) pickLook(); }); return; } if (picker) picker.close();
  if (MAC) app.dock.show();
  openStudio().then(() => { if (wall) wall.close(); refresh(); });
}
function openWall() {
  if (oneWin()) return goStudio({ t: 'board' });
  if (wall) { if (wall.isMinimized()) wall.restore(); wall.show(); return wall.focus(); } const b = cfg.wall || {}, on = Number.isFinite(b.x) && onScreen(b), a = (on || home()).workArea, width = Math.min(b.width || 1360, a.width), height = Math.min(b.height || 840, a.height);
  const w = wall = new BrowserWindow({ width, height, x: on ? b.x : a.x + ((a.width - width) >> 1), y: on ? b.y : a.y + ((a.height - height) >> 1), minWidth: 560, minHeight: 420, show: false, title: 'Tokening board', ...(looks.frost(look) ? looks.glass() : { backgroundColor: { pixel: '#1d1a17', glass: '#1a2632', liquid: '#dfe9f5', paper: '#fffefa' }[look] }), autoHideMenuBar: true, webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true } });
  if (!MAC) w.setMenu(null); w.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); w.webContents.on('will-navigate', (e) => e.preventDefault()); w.once('ready-to-show', () => { if (b.max) w.maximize(); w.show(); }); w.on('close', () => { cfg.wall = { ...w.getNormalBounds(), max: w.isMaximized() }; save(); }); w.on('closed', () => { wall = null; }); w.loadFile(path.join(__dirname, 'wall.html'), { query: dress() }).catch((e) => console.error('board:', e.message));
}
function closeCard(c) { if (c === 'wall') return wall && wall.close(); if (c === 'all') return ['wall', ...KEYS.slice(1)].forEach(closeCard); if (c === 'claude' || !CARDS[c]) return; asked4.delete(c); keepOpen(); if (OWN.includes(c) && last) board.close(last, mem, pipe, c); if (alive(c)) wins[c].blur(); refresh(); if (alive(c)) { wins[c].destroy(); delete wins[c]; delete spots[c]; place(); } away(); }
// Claude sits top left. A widget takes the first free place: right of it, below it, then the other screen, and keeps its column.
function place() {
  const d0 = home(), d1 = second(d0), cols = [[d0, 1], [d0, 0], ...(d1 ? [[d1, 0], [d1, 1]] : [])].map(([d, right]) => { const wa = d.workArea, k = scaleOf(d); return { d, k, x: right ? wa.x + wa.width - 715 * k : wa.x + 65 * k, y: wa.y + 62 * k, end: wa.y + wa.height - 10, l: [] }; }); placing = true;
  const m = cfg.moved.claude, dm = m && onScreen(m), kc = scaleOf(dm || d0), box = { x: dm ? m.x : cols[1].x, y: dm ? m.y : cols[1].y, w: W * kc, h: high.claude * kc }, put = (c, x, y, k) => { wins[c].webContents.setZoomFactor(k); wins[c].setBounds({ x: Math.round(x), y: Math.round(y), width: Math.ceil(W * k), height: Math.round(high[c] * k) }); };
  if (alive('claude')) put('claude', box.x, box.y, kc);
  for (const c of cols) if (box.x < c.x + W * c.k && box.x + box.w > c.x && box.y < c.end && box.y + box.h > c.y) c.y = box.y + box.h + GAP * c.k; // start below Claude, wherever it was dragged
  const l = KEYS.slice(1).filter(alive).sort((a, b) => (spots[a] ? spots[a].at : Infinity) - (spots[b] ? spots[b].at : Infinity)), used = (c) => c.l.reduce((n, x) => n + (high[x] + GAP) * c.k, 0);
  for (const c of l) { const s = spots[c] = spots[c] || { at: Date.now() + KEYS.indexOf(c) / 100 }; if (s.xy) continue; const i = cols[s.col] ? s.col : cols.findIndex((o) => o.y + used(o) + high[c] * o.k <= o.end); s.col = i < 0 ? cols.length - 1 : i; cols[s.col].l.push(c); }
  for (const o of cols) { let y = o.y; for (const c of o.l) { put(c, o.x, Math.max(o.d.workArea.y, Math.min(y, o.end - high[c] * o.k)), o.k); y += (high[c] + GAP) * o.k; } }
  for (const c of l) if (spots[c].xy) { const p = spots[c].xy, d = onScreen(p); if (d) put(c, p.x, p.y, scaleOf(d)); else delete spots[c].xy; }
  setTimeout(() => { placing = false; }, 150);
}
const visible = () => (oneWin() ? !!studio && studio.isVisible() && studio.isFocused() : KEYS.some((c) => alive(c) && wins[c].isVisible()));
const show = () => (oneWin() ? openStudio() : each((w) => w.showInactive()));
function lift() { if (oneWin()) return openStudio(); lifted = true; gone = false; mem.closed = {}; refresh(); place(); if (MAC) settle(); show(); each((w) => w.moveTop()); if (alive('claude')) wins.claude.focus(); }
const toggle = () => (oneWin() ? (visible() ? putAway(studio) : openStudio()) : visible() && (lifted || !cfg.behind) ? (lifted = false, gone = true, each((w) => w.hide())) : lift());
// While you talk, the cards are in front of your work without taking the keyboard. Afterwards they go back behind it.
const upNow = () => (caller && caller.state !== 'idle') || Date.now() < topTill;
function layer() { const up = upNow() && !gone; if (up !== topped) { topped = up; if (MAC) return settle(); each((w) => w.setAlwaysOnTop(up)); if (!up) settle(); } }
const away = () => setTimeout(() => { if (!BrowserWindow.getFocusedWindow()) { lifted = false; settle(); } }, 120);
const handleOf = (w) => { const b = w.getNativeWindowHandle(); return String(b.length >= 8 ? b.readBigUInt64LE() : b.readUInt32LE()); };
// On a Mac a card sits one level under normal windows, so it stays above the wallpaper and behind your work.
const levels = new WeakMap(), rest = () => each((w) => { const l = topped ? 'top' : cfg.behind && !lifted ? 'low' : 'off'; if (levels.get(w) === l) return; levels.set(w, l); if (l === 'top') w.setAlwaysOnTop(true, 'floating'); else if (l === 'low') w.setAlwaysOnTop(true, 'normal', -1); else w.setAlwaysOnTop(false); });
function settle() {
  if (MAC) return rest();
  if (!helper || menuOpen || !cfg.behind || topped || lifted || BrowserWindow.getFocusedWindow()) return;
  const l = []; each((w) => { if (w.isVisible()) l.push(handleOf(w)); }); if (l.length) tell('settle ' + l.join(','));
}
const tell = (s) => { if (helper && helper.stdin.writable) helper.stdin.write(s + '\n'); };

// ---- Claude: ask, project, call
const myName = mac.name();
function mine() {
  const h = new Date().getHours(), n = cfg.name || process.env.USERNAME || myName || os.userInfo().username;
  return { ...me, greeting: h >= 5 && h < 12 ? 'Good morning' : h >= 12 && h < 18 ? 'Good afternoon' : 'Good evening', name: n.charAt(0).toUpperCase() + n.slice(1), calls: true };
}
const tellMe = (o) => { Object.assign(me, o); send('claude', 'me', mine()); if (o.call) { if (o.call === 'idle') topTill = Date.now() + 4000; layer(); } };
const channelView = () => channels.view((c) => (c === channels.main || !last ? 0 : last.approvals.filter((a) => { const p = (core.list || []).find((x) => x.name === a.project); return p && channels.owner(p) === c; }).length));
const tellAsk = () => { if (!channels) return; const v = channels.main.ask.view(), k = JSON.stringify(v); if (k !== asked) { asked = k; send('claude', 'asked', v); if (phone) phone.send('asked', v); } for (const c of channels.all.values()) { const b = c.ask.busy; if (wasBusy.get(c.id) && !b && c.ask.now && (c.ask.now.text || c.ask.now.error)) { if (c.ask.now.error !== 'You stopped it') ring(c.name + ' answered', c.ask.now.error || c.ask.now.text, { t: 'chat', id: c.id }); } wasBusy.set(c.id, b); } const l = channelView(), kl = JSON.stringify(l); if (kl !== askedAll) { askedAll = kl; for (const c of ['claude', 'chan']) send(c, 'channels', l); if (wall) wall.webContents.send('channels', l); inside('wall', 'channels', l); if (phone) phone.send('channels', l); } };
// Typing, calling and the phone all reach the same main Claude. With to, straight to one channel.
async function askNow(q, spoken, to, files) { if (core.orca && !core.list.length) await orca.ready().catch(() => {}); return channels.ask(q, { spoken, to, files }); }
async function askPhone(a) { const q = String(a.q || '').trim(); if (!q) return { ok: false, error: 'I didn’t hear anything' }; if (a.to && !channels.all.has(String(a.to))) return { ok: false, error: 'That channel is gone' }; const w = askNow(q, !!a.spoken, a.to ? String(a.to) : undefined); if (!a.spoken) return { ok: true }; const n = await w; return n && !n.error ? { ok: true, text: n.text } : { ok: false, error: (n && n.error) || 'Stopped' }; }
const openIn = (d) => { fs.mkdirSync(d, { recursive: true }); shell.openPath(d); };
// The documents of one channel: its business, or all clients.
const openDocs = (id) => { const c = channels.all.get(id), b = c && (c.brands || []); openIn(b && b.length === 1 ? core.papers.clients.home(b[0]) : core.papers.clients.dir()); };
const openChannel = (id) => { if (!channels.all.has(id)) return; chan = id; channels.seen(id); if (oneWin()) return goStudio({ t: 'chat', id }); showCard('chan'); send('chan', 'chan', id); };
// Orca on or off. Off takes its projects over into your own list.
function setOrca(on) { try { core.useOrca(on ? orca : null); settings.write(REAL, { orca: on ? undefined : false }); } catch (e) { dialog.showErrorBox('Not switched', e.message + '.'); } }
async function addProject(from) { const o = { title: 'Pick a project folder', properties: ['openDirectory'] }, r = await (from ? dialog.showOpenDialog(from, o) : dialog.showOpenDialog(o)), d = !r.canceled && r.filePaths[0]; if (!d) return { ok: false, error: 'Nothing picked' }; projects.add(REAL, d); core.look(); return { ok: true, name: projects.nameOf(REAL, d) }; }
// Off until you switch it on, and then only meetings that end from that moment.
function hearMeetings(on) { cfg.meetings = on ? cfg.meetings || Date.now() : 0; save(); core.meetings.switch(on, cfg.meetings); }
// ---- a voice call: Claude's own /voice call, out of sight
async function call() {
  if (demo) return tellMe({ status: 'Leave the demo first' }); if (caller.state === 'idle' && caller.fix) return setUpCalls(caller.fix);
  if (MAC && caller.state === 'idle' && systemPreferences.getMediaAccessStatus('microphone') !== 'granted' && !(await systemPreferences.askForMediaAccess('microphone'))) return tellMe({ status: 'Allow it in System Settings, Privacy & Security, Microphone' });
  caller.press();
}
// A window you can see, for what only you can do: trust the folder, or sign in. "own" keeps a sign-in just for calls, next to the one you work with.
function setUpCalls(kind) {
  caller.hangUp(); caller.room(); if (kind === 'own') fs.mkdirSync(caller.own, { recursive: true }); const again = kind === 'own' && !!caller.signed(), cmd = [...caller.cmd(), ...(again ? ['/login'] : [])], env = caller.env(), q1 = (x) => `'${String(x).replace(/'/g, `'\\''`)}'`; let go;
  if (MAC) { const f = path.join(caller.dir, 'set-up.command'); fs.writeFileSync(f, `#!/bin/bash\ncd ${q1(caller.dir)}\nexport PATH=${q1(process.env.PATH)}\n${env.CLAUDE_CONFIG_DIR ? `export CLAUDE_CONFIG_DIR=${q1(env.CLAUDE_CONFIG_DIR)}\n` : ''}exec ${cmd.map(q1).join(' ')}\n`, { mode: 0o755 }); fs.chmodSync(f, 0o755); go = ['open', ['-a', 'Terminal', f]]; }
  else go = process.platform === 'win32' ? ['cmd.exe', ['/d', '/c', 'start', 'Set up calls', '/d', caller.dir, ...cmd]] : ['x-terminal-emulator', ['-e', ...cmd]];
  const c = require('child_process').spawn(go[0], go[1], { cwd: caller.dir, env, detached: true, stdio: 'ignore' }); c.on('error', (e) => tellMe({ status: e.message.slice(0, 120) })); c.unref(); caller.fix = '';
  tellMe({ fix: '', status: again ? 'Pick your other account in the browser. Then close the terminal and press Call' : kind === 'own' ? 'Sign in there and trust the folder. Then close it and press Call' : 'Say yes there, close it, and press Call' });
}
// The first of these that no other program has taken. "talk" in cards.json picks your own.
const keys = (k) => k.replace('Control', 'Ctrl').replace('Alt', MAC ? 'Option' : 'Alt');
function takeKey() { for (const k of [cfg.talk, MAC ? 'Control+Alt+V' : 'Control+Alt+Space', 'Control+Alt+T', 'Control+Alt+C']) try { if (k && globalShortcut.register(k, call)) { hotkey = keys(k); break; } } catch {} me.status = hotkey ? hotkey + ' calls Claude' : 'Call, and just talk'; }
function pixelArt(b64) { // a cover as 17 x 17 big pixels
  try { const i = nativeImage.createFromBuffer(Buffer.from(b64, 'base64')), s = i.getSize(), n = Math.min(s.width, s.height); if (!n) return ''; return i.crop({ x: (s.width - n) >> 1, y: (s.height - n) >> 1, width: n, height: n }).resize({ width: 17, height: 17, quality: 'best' }).toDataURL(); } catch { return ''; }
}
const tellMedia = () => { send('music', 'media', { ...media, art }); if (phone) phone.send('media', { ...media, art }); };
function startHelper() {
  const heard = (o) => {
    if (o.kind === 'media') { media = o; tellMedia(); }
    else if (o.kind === 'art') { art = o.data ? pixelArt(o.data) : ''; tellMedia(); }
    else if (o.kind === 'moon') { moon = process.platform === 'win32' ? screen.screenToDipPoint({ x: o.x, y: o.y }) : { x: o.x, y: o.y }; place(); }
    else if (o.kind === 'log') console.error('helper:', o.text);
  };
  helper = MAC ? mac.music(heard, () => up('music')) : desk.run('desk', [], heard, () => { helper = null; });
}

// ---- Tokening: usage read from the Claude Code chats on this computer
async function readUsage() {
  try { const d = await collector.refresh((p) => { if (!index) send('stats', 'usage', { reading: p }); }); if (d) { index = d; send('stats', 'usage', d); if (phone) phone.send('usage', d); } }
  catch (e) { console.error('usage:', e.message); if (!index) send('stats', 'usage', { error: 'Couldn’t read the chats' }); }
}

// ---- phone and tablet
const phoneInfo = (o) => ({ ...link, ...(phone ? phone.current() : { code: '', devices: [] }), ...o });
async function lookPhone(o) { link = phone ? await desk.tail(phone.port) : { tail: 'missing' }; send('phone', 'phone', phoneInfo(phone ? o : { error: 'Another copy is using the phone link' })); }
async function phoneStep() {
  if (link.tail === 'missing') { shell.openExternal('https://tailscale.com/download'); return; } if (link.tail !== 'ready') return lookPhone();
  send('phone', 'phone', phoneInfo({ error: 'Switching it on...' })); const r = await desk.tailOn(phone.port, link.taken); if (r.link) shell.openExternal(r.link); await lookPhone(r.link ? { error: 'Allow it on the page that opened, then press again' } : r.error ? { error: r.error } : {});
}
const media2 = (c) => { if (['play', 'next', 'prev'].includes(c)) tell(c); };
const stopAsk = (to) => { const c = channels.all.get(String(to || MAINID)); if (c) c.ask.stop(); }, clearAsk = (to) => { const c = channels.all.get(String(to || MAINID)); if (c) c.ask.clear(); };
const openOrca = () => orca.front();
const openLink = (u) => { try { const x = new URL(String(u)); if (x.protocol === 'https:' && x.hostname === 'github.com') shell.openExternal(x.href); } catch {} };
// A picture that belongs to an idea on Your yes, small enough for a phone.
const picture = (id) => { try { const i = nativeImage.createFromPath(core.keepers.picture(String(id))), s = i.getSize(); return 'data:image/jpeg;base64,' + i.crop({ x: 0, y: 0, width: s.width, height: Math.min(s.height, Math.round(s.width * 1.6)) }).resize({ width: Math.min(s.width, 640), quality: 'best' }).toJPEG(80).toString('base64'); } catch { return ''; } };
const needAnswer = async (id, text) => { try { await orca.reply(id, text); return { ok: true }; } catch (e) { return { ok: false, error: e.message.slice(0, 160) }; } };
async function startPhone() {
  phone = new Phone({ core, devices: cfg.devices || [], saveDevices: (l) => { cfg.devices = l; save(); }, api: {
    get: () => core.state(), usage: () => index || { reading: true }, me: () => mine(), answer: (a) => core.answer(String(a.id), a.choice, a.note), task: (a) => core.task(String(a.project), a.dir ? String(a.dir) : '', a.text), stop: (a) => core.stopTask(a.id), carryon: (a) => core.carryOn(a.id), orcareply: (a) => needAnswer(String(a.id), a.text), orcalater: (a) => orca.later(String(a.id)),
    picture: (a) => picture(a.id), media: (a) => media2(a.c), orca: () => openOrca(), ask: (a) => askPhone(a), asknow: () => channels.main.ask.view(), channels: () => channelView(), askstop: (a) => stopAsk(a.to), askclear: (a) => clearAsk(a.to) }, port: +process.env.TOKENLING_PORT || 4713 });
  phone.look = () => look; phone.onPaired = () => lookPhone(); if (!(await phone.listen())) phone = null; await lookPhone(); setInterval(() => lookPhone(), 30000);
}

// Your own choices, kept in settings.json in your Tokening folder.
let whatsapp = null, connected = [], askedApps = 0;
const lookApps = () => { if (Date.now() - askedApps < 6e4) return; askedApps = Date.now(); const c = Runner.cmd(); settings.apps(c[0], c.slice(1)).then((l) => { if (l.length) connected = l; }); };
function set(o) { try { settings.write(REAL, o); } catch (e) { dialog.showErrorBox('Tokening', e.message + '.'); } tellMe({}); }
function setup() {
  lookApps(); whatsapp.look(true); const now = agents.chosen(REAL), s = settings.read(REAL), cals = core.outbox.calendars(), picked = Array.isArray(s.whatsapp) ? s.whatsapp : [], names = [...new Set([...picked, ...whatsapp.names])].sort((a, b) => a.localeCompare(b)), more = connected.filter((n) => /calendar/i.test(n) && !Object.values(cals).includes(n));
  return [{ label: 'Look', submenu: [...Object.entries(looks.LOOKS).map(([id, [name]]) => ({ label: name, type: 'radio', checked: look === id, click: () => setLook(id) })), { type: 'separator' }, { label: 'See them side by side', click: pickLook }] }, { label: 'The AI that does the work', submenu: [...Object.entries(agents.AGENTS).map(([id, name]) => { const there = agents.there(id); return { label: name + (there ? '' : ' (not installed)'), type: 'radio', enabled: there, checked: now.id === id, click: () => set({ agent: id }) }; }), ...(now.id === 'own' ? [{ label: now.name, type: 'radio', checked: true }] : [])] },
    { label: 'Calendar for invites', submenu: [...Object.keys(cals).map((n) => ({ label: n, type: 'checkbox', checked: true, click: () => { const l = { ...cals }; delete l[n]; set({ calendars: l }); } })), ...more.map((n) => ({ label: n.replace(/^claude\.ai /, ''), type: 'checkbox', checked: false, click: () => set({ calendars: { ...cals, [n.replace(/^claude\.ai /, '')]: n } }) })), ...(Object.keys(cals).length || more.length ? [] : [{ label: 'None connected to your Claude. Invites open in your calendar app', enabled: false }])] },
    { label: 'WhatsApp chats to read', submenu: names.length ? names.map((n) => ({ label: n.replace(/&/g, '&&'), type: 'checkbox', checked: picked.includes(n), click: () => set({ whatsapp: picked.includes(n) ? picked.filter((x) => x !== n) : [...picked, n] }) })) : [{ label: whatsapp.found() ? 'A chat shows up here after it sends you a notification' : MAC ? 'Not on a Mac yet. Calls come in through Wispr Flow' : 'Windows notifications weren’t found', enabled: false }] },
    { label: 'My documents folder', enabled: !core.papers.kinds().length, click: () => { const d = path.join(REAL, 'documents'); if (!fs.existsSync(d)) fs.cpSync(path.join(__dirname, '..', 'starter', 'documents'), d, { recursive: true }); shell.openPath(path.join(d, 'brands')); } },
    { label: 'Open settings.json', click: () => { if (!fs.existsSync(path.join(REAL, 'settings.json'))) set({}); shell.openPath(path.join(REAL, 'settings.json')); } }];
}

const keeping = () => { const s = settings.read(REAL), go = (who) => { try { core.keepers.run(who); } catch (e) { dialog.showErrorBox('Tokening', e.message + '.'); } }; return [['improver', 'Improver: ideas for Tokening, once a day'], ['caretaker', 'Caretaker: checks one project a day']].map(([who, label]) => ({ label, type: 'checkbox', checked: s[who] === true, click: () => set({ [who]: s[who] !== true }) })).concat([{ type: 'separator' }, { label: 'Look for improvements now', enabled: !core.keepers.now.has('improver'), click: () => go('improver') }, { label: 'Check the next project now', enabled: !core.keepers.now.has('caretaker'), click: () => go('caretaker') }]); };
const login = () => ({ path: process.execPath, args: [`"${path.join(__dirname, '..')}"`] });
const menu = () => Menu.buildFromTemplate([
  { label: `Bring to front or hide (${keys('Control+Alt+E')})`, click: toggle },
  { label: 'Call Everything' + (hotkey ? ` (${hotkey})` : ''), click: call },
  { label: 'New chat with Everything', click: () => clearAsk() },
  { label: 'Open the board', click: openWall },
  { label: 'Layout', submenu: [['window', 'One window'], ['cards', 'Cards on the desktop']].map(([id, label]) => ({ label, type: 'radio', checked: layout === id, click: () => setLayout(id) })) },
  { label: 'Widgets', submenu: KEYS.slice(1).filter((c) => !oneWin() || c !== 'chan').map((c) => ({ label: CARDS[c], type: 'checkbox', checked: up(c), click: () => (up(c) ? closeCard(c) : showCard(c)) })) },
  { label: 'Screen', submenu: [{ label: 'Moon wallpaper, or the main one', type: 'radio', checked: !cfg.screen, click: () => { delete cfg.screen; cfg.moved = {}; save(); place(); } },
    ...screen.getAllDisplays().map((d, i) => ({ label: `Screen ${i + 1}: ${d.label || ''} ${d.size.width} x ${d.size.height}`, type: 'radio', checked: cfg.screen === d.id, click: () => { cfg.screen = d.id; cfg.moved = {}; save(); place(); } }))] },
  { label: 'Second screen', enabled: screen.getAllDisplays().length > 2, submenu: screen.getAllDisplays().map((d, i) => ({ label: `Screen ${i + 1}: ${d.label || ''} ${d.size.width} x ${d.size.height}`, type: 'radio', enabled: d.id !== home().id, checked: (second(home()) || {}).id === d.id, click: () => { cfg.screen2 = d.id; save(); place(); } })) },
  { label: 'Put cards back', click: () => { cfg.moved = {}; for (const c in spots) delete spots[c]; save(); place(); } },
  { label: 'Take work from my meetings' + (core.meetings.wispr.found() ? '' : ' (Wispr Flow not found)'), type: 'checkbox', checked: !!cfg.meetings, click: () => hearMeetings(!cfg.meetings) },
  { label: 'My setup', submenu: setup() },
  { label: 'Agents that keep going', submenu: keeping() },
  { label: 'Notifications', type: 'checkbox', checked: settings.read(REAL).notify !== false, click: () => set({ notify: settings.read(REAL).notify === false ? undefined : false }) }, { label: 'Use another Claude account for calls...', click: () => setUpCalls('own') },
  ...(core && orca.cli() ? [{ label: 'Run agents in Orca', type: 'checkbox', checked: !!core.orca, click: () => setOrca(!core.orca) }] : []),
  { label: 'Stay behind other windows', type: 'checkbox', checked: !!cfg.behind, click: () => { cfg.behind = !cfg.behind; save(); } },
  { type: 'separator' }, { label: 'Demo work', type: 'checkbox', checked: demo, click: () => setDemo(!demo) }, { label: 'Open the folder', click: () => shell.openPath(root()) }, { label: 'My documents', enabled: !!(core && core.papers && core.papers.kinds().length), click: () => { const d = core.papers.clients.dir(); fs.mkdirSync(d, { recursive: true }); shell.openPath(d); } }, core.orca ? { label: 'Open Orca', click: () => openOrca() } : { label: 'Add a project folder...', click: () => addProject().catch((e) => dialog.showErrorBox('Tokening', e.message)) }, { label: 'Read usage again', click: readUsage },
  { type: 'separator' }, MAC ? { label: 'Open at login', type: 'checkbox', checked: mac.atLogin(), click: (i) => { try { mac.setLogin(i.checked, process.execPath, path.join(__dirname, '..')); } catch (e) { dialog.showErrorBox('Tokening', e.message); } } } : { label: 'Start with Windows', type: 'checkbox', checked: app.getLoginItemSettings(login()).openAtLogin, click: (i) => app.setLoginItemSettings({ ...login(), openAtLogin: i.checked }) }, { label: 'Quit', click: () => app.quit() }]);

// One right-click can arrive twice, from Windows and from the page. A second menu would close the first, and so would moving the cards while it is open.
let menuAt = 0, menuOpen = false;
function openMenu(w) { if (menuOpen || Date.now() - menuAt < 300) return; menuAt = Date.now(); menuOpen = true; const m = menu(); w.focus(); m.popup({ window: w, callback: () => { menuOpen = false; menuAt = Date.now(); away(); } }); }
async function make(c) {
  const w = wins[c] = new BrowserWindow({ width: W, height: high[c], show: false, frame: false, ...(looks.frost(look) ? looks.glass() : { transparent: true }), hasShadow: false, resizable: false, maximizable: false, minimizable: false, fullscreenable: false, skipTaskbar: true, title: 'Tokening: ' + CARDS[c],
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true, backgroundThrottling: c !== 'stats' } });
  w.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); w.webContents.on('will-navigate', (e) => e.preventDefault());
  w.on('system-context-menu', (e) => { e.preventDefault(); openMenu(w); }); w.webContents.on('context-menu', () => openMenu(w));
  w.on('moved', () => { if (placing) return; const [x, y] = w.getPosition(); if (c === 'claude') { cfg.moved.claude = { x, y }; save(); } else if (spots[c]) spots[c].xy = { x, y }; });
  w.on('close', (e) => { if (!app.quitting) { e.preventDefault(); closeCard(c); } }); w.on('blur', away);
  try { await w.loadFile(path.join(__dirname, 'index.html'), { query: { card: c, ...dress() } }); } catch (e) { if (!w.isDestroyed()) console.error('card:', e.message); return; } if (w.isDestroyed()) return;
  if (MAC) w.setVisibleOnAllWorkspaces(true, { skipTransformProcessType: true }); if (c === 'music') tellMedia(); place(); if (topped && !MAC) w.setAlwaysOnTop(true); if (!gone) w.showInactive(); settle();
}

// The Rust version may have the same folder open. Two at once would do every job twice.
const taken = () => new Promise((ok) => { if (process.env.EVERYTHING_CLAUDE) return ok(false); const c = require('net').connect(Number(process.env.TOKENLING_PORT) || 4713, '127.0.0.1', () => { c.destroy(); ok(true); }); c.on('error', () => ok(false)); c.setTimeout(800, () => { c.destroy(); ok(false); }); });
app.whenReady().then(async () => {
  if (await taken()) { dialog.showErrorBox('Tokening', 'Tokening is already open. Quit that one first, from its icon near the clock.'); return app.exit(0); }
  resetDemo(); orca = new Orca(); core = new Core(REAL, orca.cli() && settings.read(REAL).orca !== false ? orca : null); whatsapp = new WhatsApp({ root: REAL, chats: () => { const l = settings.read(REAL).whatsapp; return cfg.meetings && Array.isArray(l) ? l : []; } });
  core.outbox = new Outbox({ root: REAL, runner: core.runner, changed: () => core.push(), open: async ({ link, file }) => { if (link) return shell.openExternal(link); const e = await shell.openPath(file); if (e) throw new Error(e); } });
  core.meetings = new Meetings({ root: REAL, whatsapp, add: () => (!core.orca ? 'No projects yet. Right-click the card and choose Add a project folder' : core.orca.up ? 'Orca has no git projects yet. Add yours there, then answer again' : 'Orca is closed. Open it, then answer again'), invite: (o, m, key) => core.outbox.create('invite', o, m.text, { from: m.title, key }), runner: core.runner, list: () => core.list || [], start: (o) => core.runner.create(o), changed: () => core.push(), minutes: (m) => { if (core.papers.kinds().includes('minutes')) core.papers.create({ kind: 'minutes', about: m.text, title: m.title, meeting: m.title, at: m.at, exact: m.exact, key: m.id.replace(/[^a-z0-9]/gi, '').slice(-24).toLowerCase() }); }, offer: (o, m, key) => { if (core.papers.kinds().includes('proposal')) core.papers.create({ kind: 'proposal', key: 'offer' + key, title: o.client, about: `Write a proposal for ${o.client}: ${o.what}\n\nIt comes from this meeting:\n${m.text}` }); } }); core.papers = new Papers({ root: REAL, runner: core.runner, changed: () => core.push(), opened: ({ file, link }) => (link.startsWith('https://mail.google.com/') ? shell.openExternal(link) : shell.showItemInFolder(file)) }); core.on('data', push);
  core.flow = new Flow({ root: REAL, clients: core.papers.clients, papers: core.papers, tasks: () => { const l = []; try { for (const n of fs.readdirSync(path.join(REAL, 'tasks'))) if (n.endsWith('.json')) try { l.push(core.runner.read(n.slice(0, -5))); } catch {} } catch {} return l; }, ask: (a) => core.meetings.ask(a), codes: () => core.list || [], changed: () => core.push() });
  core.papers.onReady = (p, d) => core.flow.ready(p, d); core.papers.onDrop = (p) => core.flow.dropped(p); core.runner.over = () => core.flow.safely();
  core.keepers = new Keepers({ root: REAL, runner: core.runner, list: () => core.list || [], start: (o) => core.runner.create(o), view: (u, d) => view(BrowserWindow, u, d), changed: () => core.push(), log: path.join(app.getPath('userData'), 'log.txt'), busy: () => { const s = core.state(); return !!(channels && channels.busy) || (caller && caller.state !== 'idle') || s.tasks.some((t) => t.runner && board.BUSY.includes(t.stage)) || s.hearing.length > 0 || s.chats.some((c) => c.state === 'working'); } });
  try { core.start(); core.papers.recover(); core.outbox.recover(); core.flow.start(); } catch (e) { console.error('Could not make the folder:', e.message); demo = true; } if (demo) core.setDemo(true, demoDir);
  let first = false; try { cfg = { ...cfg, ...JSON.parse(fs.readFileSync(cfgFile(), 'utf8')) }; } catch { first = !looks.picked(REAL); cfg = { ...cfg, ...desk.oldSettings() }; save(); } look = looks.chosen(REAL); layout = settings.read(REAL).layout === 'cards' ? 'cards' : 'window'; if (MAC && !oneWin()) app.dock.hide(); theme(); // the cards live in the menu bar, the window has its place in the Dock
  app.on('activate', () => { if (oneWin()) openStudio(); });
  for (const c of Array.isArray(cfg.open) ? cfg.open : ['stats', 'music']) if (CARDS[c] && c !== 'claude') asked4.add(c);
  collector = new Collector(path.join(app.getPath('userData'), 'usage.json'));
  // Agents get to read the notes Claude kept about their project, and Everything knows where the old chats are.
  let notes = []; history = new History({ root: REAL, changed: () => { if (!history.busy) history.ask('notes').then((l) => { notes = l; }).catch(() => {}); if (studio) studio.webContents.send('old-news'); } });
  core.runner.past = (t) => { const l = notes.filter((n) => n.cwd && owner(n.cwd, core.list || []) === t.project), d = [...new Set(l.filter((n) => n.name === 'MEMORY').map((n) => n.id))]; return d.length ? ` Earlier Claude chats left notes about this project. Read the ones that matter, starting with ${d.slice(0, 3).join(' and ')}. They are background and can be out of date.` : ''; };
  core.old = () => `Old chats, from Claude Code and the Claude app: one file each in ${path.join(REAL, 'history', 'chats')}, listed by title in ${path.join(REAL, 'history', 'list.md')}. Old notes: ${path.join(REAL, 'history', 'memories')}. Search them with Grep when the person mentions something from before.`;
  ipcMain.handle('get', () => withPipe(core.state())); ipcMain.handle('me', mine); ipcMain.handle('usage', () => index);
  ipcMain.handle('ready', (_e, n) => core.ready(String(n)));
  ipcMain.handle('amend', async (_e, id, text) => { text = String(text || '').trim().slice(0, 4000); if (!text) return { ok: false, error: 'Say what to change' }; if (demo) return { ok: false, error: 'Leave the demo first' }; try { return (await core.amend(String(id), text)) ? { ok: true } : { ok: false, error: 'It is being checked right now. Try again in a moment' }; } catch (e) { return { ok: false, error: e.message.slice(0, 160) }; } });
  ipcMain.handle('answer', (_e, id, c, n) => core.answer(id, c, n)); ipcMain.on('open-paper', (_e, id, what) => { try { shell.openPath(what === 'email' ? core.papers.page(String(id)) : core.papers.pdf(String(id))); } catch (e) { console.error('paper:', e.message); } }); ipcMain.handle('task', (_e, p, d, t) => core.task(String(p), d ? String(d) : '', t)); ipcMain.handle('stop-task', (_e, id) => core.stopTask(id)); ipcMain.handle('carry-on', (_e, id) => core.carryOn(id));
  ipcMain.handle('phone', () => phoneInfo()); ipcMain.on('phone-step', phoneStep); ipcMain.on('remove-device', (_e, id) => { if (phone) { phone.remove(String(id)); lookPhone(); } }); ipcMain.on('open-orca', openOrca); ipcMain.on('open-link', (_e, u) => openLink(u));
  ipcMain.handle('picture', (_e, id) => picture(id)); ipcMain.handle('demo', (_e, on) => setDemo(on)); ipcMain.on('open', () => shell.openPath(root()));
  acts = new Acts({ core, show: showCard, close: closeCard, open: () => [...(wall ? ['Board'] : []), ...KEYS.slice(1).filter(up).map((c) => CARDS[c])], channels: () => channels, folder: openIn });
  channels = new Channels({ root: REAL, runner: core.runner, changed: () => tellAsk(), about: (c) => acts.about(c), act: (o, said, c) => acts.act(o, said, c), news: () => {} }); core.channels = channels; setInterval(() => { refresh(); layer(); }, 1000);
  ipcMain.on('close-me', (e) => { const c = studio && e.sender === studio.webContents ? cardOf(e.senderFrame) : KEYS.find((x) => alive(x) && wins[x].webContents === e.sender); if (c) closeCard(c); }); ipcMain.on('open-yes', () => showCard('yes')); ipcMain.on('open-wall', openWall);
  ipcMain.handle('said', (_e, id) => { const c = channels.all.get(String(id)), k = c && c.ask.kept(); return c ? c.ask.said(60).filter((x) => !(x.at <= k.since)).map((x) => ({ at: x.at, from: x.from || '', q: String(x.q || '').slice(0, 4000), text: String(x.text || '').slice(0, 8000), more: x.more, files: x.files, talk: x.talk, did: x.did, start: x.start })) : []; });
  // What was said in your meetings, for that window only.
  const mineOnly = (e) => !!studio && e.senderFrame === studio.webContents.mainFrame; ipcMain.handle('meetings', (e, q) => { if (!mineOnly(e)) return { list: [] }; if (demo) return { list: [], error: 'Leave the demo to see your meetings' }; try { return core.meetings.shelf(String(q || '')); } catch (x) { return { list: [], error: x.message }; } }); ipcMain.handle('meeting', (e, id) => { try { return mineOnly(e) && !demo ? core.meetings.one(String(id)) : null; } catch { return null; } });
  ipcMain.handle('new-channel', (_e, n) => { try { return { ok: true, id: channels.make(n).id }; } catch (e) { return { ok: false, error: e.message }; } }); ipcMain.on('seen-channel', (_e, id) => channels.seen(String(id)));
  ipcMain.handle('widgets', () => widgets()); ipcMain.on('widget', (_e, c, on) => { if (CARDS[c] && c !== 'claude') (on ? showCard : closeCard)(c); }); ipcMain.on('open-menu', (e) => { if (studio && e.sender === studio.webContents) openMenu(studio); });
  // Your old chats and memories, and work that was started before.
  const only = (f) => async (e, ...a) => { if (!mineOnly(e) || demo) return { ok: false, error: demo ? 'Leave the demo first' : 'Not here' }; try { return await f(...a); } catch (x) { return { ok: false, error: x.message }; } };
  ipcMain.handle('old-chats', only(async (q) => ({ ok: true, busy: history.busy, list: (await history.ask('list', String(q || ''))).map((c) => ({ ...c, project: owner(c.cwd, core.list || []) })) }))); ipcMain.handle('old-chat', only(async (id) => { const c = await history.ask('chat', String(id)); return c && { ok: true, ...c, project: owner(c.cwd, core.list || []) }; })); ipcMain.handle('talk', only(async (id) => { const t = Talk.talk(String(id)); return { ok: true, ...t, open: Carry.elsewhere(t.id), git: await Talk.changed(t.cwd) }; })); ipcMain.handle('drafts', only((d) => { const f = path.join(app.getPath('userData'), 'drafts.json'); if (d) return fs.writeFileSync(f, JSON.stringify(d)); try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return {}; } })); ipcMain.handle('carry', only(async (id, q) => { if (!String(q || '').trim()) throw new Error('Write something first'); return { ok: true, ...(await Carry.send(String(id), String(q).trim(), () => core.push())) }; })); ipcMain.handle('carry-stop', only((id) => { Carry.stop(String(id)); return { ok: true }; })); ipcMain.handle('talk-picture', only((id, turn, i) => Talk.picture(String(id), typeof turn === 'number' ? turn : String(turn), +i))); ipcMain.handle('talk-files', only(async (id, rel, find) => ({ ok: true, ...(await Talk.files(String(id), String(rel || ''), find)) }))); ipcMain.handle('talk-file', only((id, rel) => ({ ok: true, ...Talk.file(String(id), String(rel)) }))); ipcMain.handle('talk-tip', only(async (id) => ({ ok: true, tip: await Smart.tip(String(id), channels.turns(String(id))) }))); ipcMain.handle('talk-commands', only(async (id) => ({ ok: true, list: await Smart.commands(String(id)) }))); ipcMain.handle('talk-open', only(async (id) => { const e = await shell.openPath(Talk.place(String(id))); return e ? { ok: false, error: e } : { ok: true }; })); ipcMain.handle('talk-change', only((id, file, ns) => Talk.change(String(id), String(file), Array.isArray(ns) ? ns : []))); ipcMain.handle('old-notes', only(async () => ({ ok: true, list: (await history.ask('notes')).map((n) => ({ ...n, project: owner(n.cwd, core.list || []) })) }))); ipcMain.handle('old-note', only((id) => history.ask('note', String(id))));
  ipcMain.handle('bring-chats', only(async () => { const r = await dialog.showOpenDialog(studio, { title: 'Pick the zip files from your Claude export', properties: ['openFile', 'multiSelections'], filters: [{ name: 'Claude export', extensions: ['zip'] }] }); return r.canceled ? { ok: false, error: 'Nothing picked' } : { ok: true, ...(await history.ask('bring', r.filePaths)) }; }));
  team = new Team({ root: REAL, file: path.join(app.getPath('userData'), 'team.bin'), lock: safeStorage, list: () => core.list || [], state: () => core.state() }); team.start(); ipcMain.handle('team', only((o) => team.act(o || {})));
  ipcMain.handle('unfinished', only((n) => core.unfinished(String(n)))); ipcMain.handle('bring', only((n, d, t) => core.bring(String(n), String(d), String(t || '').slice(0, 2000)))); ipcMain.handle('new-project', only((n) => core.create(n))); ipcMain.handle('add-project', only(() => addProject(studio)));
  // The Documents view. Only papers and pictures open; anything else is shown in its folder.
  ipcMain.handle('docs', (e) => { if (!isBoard(e)) return { list: [] }; if (demo) return { list: [], error: 'Leave the demo to see your documents' }; try { return { list: core.papers.clients.files(), drafts: core.papers.waiting().map((p) => ({ id: p.id, kind: p.kind, title: p.name || p.title || p.kind, client: (p.where || {}).client || '', project: (p.where || {}).project || '', business: (p.where || {}).business || p.from || '', date: p.date || '' })) }; } catch (x) { return { list: [], error: x.message }; } });
  ipcMain.handle('open-doc', async (e, f, what) => { if (!isBoard(e) || demo) return { ok: false, error: 'Not here' }; try { let p = core.papers.clients.path(f); if (what === 'email') { const m = (x) => core.papers.clients.path(String(f).replace(/\.pdf$/i, ' email.' + x)); try { p = m('html'); } catch { p = m('txt'); } } if (what === 'folder' || !/\.(pdf|png|jpe?g|webp|gif|txt|md|csv|docx?|xlsx?|pptx?|html?)$/i.test(p)) { shell.showItemInFolder(p); return { ok: true }; } const w = await shell.openPath(p); return w ? { ok: false, error: w } : { ok: true }; } catch (x) { return { ok: false, error: x.message }; } });
  ipcMain.handle('wall', (e, o) => (isBoard(e) ? core.todo.act(o || {}) : { ok: false, error: 'Not here' }));
  caller = new Call({ dir: path.join(REAL, 'channels', MAINID, 'call'), words: () => channels.words(channels.main), act: (o, said) => (o.do === 'remember' ? channels.main.ask.remember(o.text) : acts.act(o, said, channels.main)), own: path.join(REAL, 'claude-for-calls'), tell: (state, status, fix) => tellMe({ call: state, status, fix }), log: (o, said, r) => { channels.main.ask.log(said || 'On the call', r || 'Done.'); tellAsk(); }, save: (c) => channels.main.ask.call(c) }); caller.watch();
  ipcMain.handle('ask', (_e, q, to, files) => { if (!String(q || '').trim()) return false; const c = channels.all.get(String(to || MAINID)); askNow(q, false, to ? String(to) : undefined, (Array.isArray(files) ? files : []).map(String).filter((f) => c && path.dirname(f) === c.ask.file('files')).slice(0, 10)); return true; });
  // Files you drop on the message box are copied into the chat's own folder, so Claude can read them there.
  const addFile = (to, name, put) => { const c = channels.all.get(String(to)) || channels.main, d = c.ask.file('files'), safe = String(name).replace(/[^\p{L}\p{N}._ -]+/gu, '-').replace(/^[. ]+/, '').slice(-80) || 'file', f = path.join(d, Date.now().toString(36) + '-' + safe); fs.mkdirSync(d, { recursive: true }); put(f); return { ok: true, path: f, name: safe }; }, BIG = 50 * 1048576;
  ipcMain.handle('add-file', only((to, p) => { const st = fs.statSync(String(p)); if (!st.isFile()) throw new Error('Drop a file, not a folder'); if (st.size > BIG) throw new Error('That file is over 50 MB'); return addFile(to, path.basename(String(p)), (f) => fs.copyFileSync(String(p), f)); }));
  ipcMain.handle('add-bytes', only((to, name, b) => { b = Buffer.from(b); if (b.length > BIG) throw new Error('That file is over 50 MB'); return addFile(to, name, (f) => fs.writeFileSync(f, b)); }));
  ipcMain.handle('pick-files', only(async () => { const r = await dialog.showOpenDialog(studio, { properties: ['openFile', 'multiSelections'] }); return { ok: true, list: r.canceled ? [] : r.filePaths }; }));
  ipcMain.on('drop-waiting', (_e, to, i) => { const c = channels.all.get(String(to)); if (c) c.ask.drop(+i); });
  // Speaking instead of typing is Wispr Flow's work: it types where the cursor is.
  ipcMain.handle('dictate', only(async (on) => { if (!app.getApplicationNameForProtocol('wispr-flow://')) return { ok: false, error: MAC ? 'Install Wispr Flow for this, or press the dictation key on your keyboard' : 'Install Wispr Flow for this, or press Windows and H' }; await shell.openExternal(on ? 'wispr-flow://start-hands-free' : 'wispr-flow://stop-hands-free'); return { ok: true }; }));
  ipcMain.on('open-web', (e, u) => { if (!mineOnly(e)) return; try { const x = new URL(String(u)); if (/^https?:$/.test(x.protocol)) shell.openExternal(x.href); } catch {} });
  ipcMain.handle('orca-reply', (_e, id, text) => needAnswer(String(id), text)); ipcMain.on('orca-later', (_e, id) => orca.later(String(id))); ipcMain.on('orca-show', (_e, id) => orca.open(String(id)));
  ipcMain.handle('ask-now', () => channels.main.ask.view()); ipcMain.on('ask-stop', (_e, to) => stopAsk(to)); ipcMain.on('ask-clear', (_e, to) => clearAsk(to)); ipcMain.handle('channels', () => ({ list: channelView(), open: chan })); ipcMain.on('open-docs', (_e, id) => openDocs(String(id))); ipcMain.on('open-client', (_e, c, p) => { try { openIn(core.flow.where({ client: String(c), project: p ? String(p) : '' })); } catch (e) { console.error('client:', e.message); } }); ipcMain.on('open-channel', (_e, id) => openChannel(String(id)));
  ipcMain.handle('looks', () => ({ now: look, looks: looks.LOOKS })); ipcMain.handle('pick-look', (e, l) => { if (!picker || e.sender !== picker.webContents) return null; setLook(String(l)); return { now: look, looks: looks.LOOKS }; });
  ipcMain.on('call', () => call()); ipcMain.on('media', (_e, c) => media2(c));
  ipcMain.on('open-project', (_e, p) => { if (index && index.projects.some((x) => x.path === p) && desk.isDir(p)) shell.openPath(p); });
  ipcMain.on('height', (e, h) => { if (studio && e.sender === studio.webContents) { const card = cardOf(e.senderFrame); if (card && h > 60 && h < 3000) studio.webContents.send('size', { card, h: Math.ceil(h) }); return; } const c = KEYS.find((x) => alive(x) && wins[x].webContents === e.sender); if (c && h > 100 && h < 1200 && high[c] !== h) { high[c] = h; place(); } });
  setInterval(() => whatsapp.look(), 4000); hearMeetings(!!cfg.meetings); setInterval(() => core.meetings.look().catch((e) => console.error('meetings:', e.message)), 20000);
  setInterval(() => { if (!demo) try { core.keepers.look(); } catch (e) { console.error('keepers:', e.message); } }, 60000);
  takeKey(); (oneWin() ? openStudio() : make('claude')).then(() => { begun = true; startHelper(); startPhone(); collector.load().then(readUsage); refresh(); if (first && !demo && !oneWin()) pickLook(); });
  screen.on('display-metrics-changed', place); screen.on('display-removed', place); screen.on('display-added', place);
  const px = Buffer.alloc(16 * 16 * 4); for (let i = 0; i < 256; i++) { const x = i % 16, y = i >> 4, on = x > 1 && x < 14 && y > 2 && y < 13, eye = on && (x === 5 || x === 10) && y > 5 && y < 9; px.set(eye ? [19, 20, 20, 255] : on ? [87, 119, 217, 255] : [0, 0, 0, 0], i * 4); }
  tray = new Tray(nativeImage.createFromBitmap(px, { width: 16, height: 16 })); tray.setToolTip('Tokening'); const trayMenu = () => tray.popUpContextMenu(menu()); tray.on('click', MAC ? trayMenu : toggle); tray.on('right-click', trayMenu);
  globalShortcut.register('Control+Alt+E', toggle);
  setInterval(settle, 1500); setInterval(() => tellMe({}), 60000); setInterval(readUsage, 5 * 60000);
});
app.on('before-quit', () => { app.quitting = true; }); app.on('window-all-closed', () => app.quit());
app.on('will-quit', () => { globalShortcut.unregisterAll(); if (caller) caller.stop(); if (channels) channels.stopAll(); Carry.stopAll(); if (core) core.stop(); if (team) team.stop(); if (history) history.stop(); if (phone) phone.close(); if (helper) { helper.stdin.end(); helper.kill(); } try { fs.rmSync(demoDir, { recursive: true, force: true }); } catch {} });
