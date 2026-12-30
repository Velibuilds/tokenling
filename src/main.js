'use strict';
const { app, BrowserWindow, ipcMain, Tray, Menu, globalShortcut, nativeImage, shell, screen, dialog } = require('electron');
const fs = require('fs'), os = require('os'), path = require('path');
const { Core } = require('./core'), { Ask } = require('./ask'), { Phone } = require('./server'), desk = require('./desktop'), { Collector } = require('./usage/collector');
const REAL = process.env.EVERYTHING_CLAUDE || (process.platform === 'win32' ? 'C:\\Everything Claude' : path.join(os.homedir(), 'Everything Claude'));
const CARDS = { claude: 'Claude', music: 'Music', work: 'The work', yes: 'Your yes', notes: 'Decisions', stats: 'Usage', p1: 'Project 1', p2: 'Project 2', p3: 'Project 3', p4: 'Project 4', orca: 'Orca', phone: 'Phone and tablet' };
const KEYS = Object.keys(CARDS), SETS = [[['claude', 'music', 'work'], ['yes', 'notes', 'stats']], [['p1', 'p2', 'p3'], ['p4', 'orca', 'phone']]], SECOND = SETS[1].flat(), W = 650, GAP = 26, TALLEST = 1054;
const high = { claude: 340, music: 224, work: 345, yes: 388, notes: 314, stats: 300, p1: 330, p2: 330, p3: 330, p4: 330, orca: 250, phone: 300 }, wins = {};
let tray, demoDir, demo = process.argv.includes('--demo'), placing = false, lifted = false, moon = null, index = null, helper = null, caller = null, ask = null, asked = '', collector, core, phone, link = { tail: 'missing' };
let cfg = { moved: {}, hidden: {}, behind: true }, me = { call: 'idle', status: 'Voice call in Claude Code' }, media = { has: false }, art = '';
const nameOf = (c) => { const p = /^p\d$/.test(c) && core && core.list && core.list[c[1] - 1]; return (p && p.name) || CARDS[c]; };
const cfgFile = () => path.join(app.getPath('userData'), 'cards.json');
const save = () => { try { fs.writeFileSync(cfgFile(), JSON.stringify(cfg, null, 2)); } catch (e) { console.error('settings:', e.message); } };
const root = () => (demo ? demoDir : REAL);
const each = (f) => KEYS.forEach((c) => wins[c] && !wins[c].isDestroyed() && f(wins[c], c));
const send = (c, ch, d) => { if (wins[c] && !wins[c].isDestroyed()) wins[c].webContents.send(ch, d); };
// An unexpected error goes to log.txt instead of a box that freezes every card.
for (const e of ['uncaughtException', 'unhandledRejection']) process.on(e, (x) => { console.error(x); try { fs.appendFileSync(path.join(app.getPath('userData'), 'log.txt'), new Date().toISOString() + ' ' + (x && x.stack || x) + '\n'); } catch {} });
if (!app.requestSingleInstanceLock()) app.quit();
app.on('second-instance', () => lift());

// ---- the Everything Claude folder
const FOLDER = ['work', 'yes', 'notes', ...SECOND.filter((c) => c !== 'phone')];
function push(d) { FOLDER.forEach((c) => send(c, 'data', d)); if (phone) phone.send('data', d); }
function resetDemo() {
  demoDir = path.join(app.getPath('temp'), 'tokenling-demo-' + process.pid); fs.rmSync(demoDir, { recursive: true, force: true }); fs.cpSync(path.join(__dirname, '..', 'demo'), demoDir, { recursive: true });
  // Keep the made-up times recent, whatever day the demo is opened.
  const shift = Date.now() - Date.parse('2026-12-30T13:10:00Z');
  for (const d of ['tasks', 'decisions', 'approvals/waiting', '.']) for (const f of fs.readdirSync(path.join(demoDir, d))) if (f.endsWith('.json')) {
    const file = path.join(demoDir, d, f);
    fs.writeFileSync(file, fs.readFileSync(file, 'utf8').replace(/"(updated|last)": "([^"]+)"/g, (_m, k, v) => `"${k}": "${new Date(Date.parse(v) + shift).toISOString()}"`));
  }
}
const setDemo = (on) => { demo = !!on; if (demo) resetDemo(); core.setDemo(demo, demoDir); };

// ---- where the cards sit. Drawn for a 1920 x 1080 screen, scaled with the monitor.
const scaleOf = (d) => { const wa = d.workArea; return Math.min(Math.max(d.bounds.width / 1920, d.bounds.height / 1080), (wa.height - 16) / TALLEST); };
const home = () => screen.getAllDisplays().find((d) => d.id === cfg.screen) || (moon && screen.getDisplayNearestPoint(moon)) || screen.getPrimaryDisplay();
const onScreen = (p) => screen.getAllDisplays().find((d) => p.x >= d.bounds.x - 300 && p.x < d.bounds.x + d.bounds.width - 60 && p.y >= d.bounds.y - 40 && p.y < d.bounds.y + d.bounds.height - 60);
// The project cards go to another screen when there is one: the one you picked, or the next one along.
const second = (d0) => { const l = screen.getAllDisplays().filter((d) => d.id !== d0.id); return l.find((d) => d.id === cfg.screen2) || l.sort((a, b) => Math.abs(a.bounds.x - d0.bounds.x) - Math.abs(b.bounds.x - d0.bounds.x))[0] || null; };
const hiddenCard = (c) => (cfg.hidden[c] === undefined ? SECOND.includes(c) && screen.getAllDisplays().length < 2 : cfg.hidden[c]);
function place() {
  const d0 = home(), d1 = second(d0) || d0, spot = {}, size = {}; placing = true;
  SETS.forEach((cols, n) => { const d = n ? d1 : d0, wa = d.workArea, k = scaleOf(d); cols.forEach((col, i) => {
    col.forEach((c) => { size[c] = k; spot[c] = [wa.x + 65 * k, wa.y + 40 * k]; });
    const l = col.filter((c) => !hiddenCard(c) && !cfg.moved[c]), sum = l.reduce((m, c) => m + high[c], 0) * k, gap = Math.max(0, Math.min(GAP * k, (wa.height - 16 - sum) / Math.max(1, l.length - 1)));
    let y = wa.y + Math.max(8, Math.min((wa.height - sum - gap * (l.length - 1)) / 2, 125 * k)); for (const c of l) { spot[c] = [i ? wa.x + wa.width - 715 * k : wa.x + 65 * k, y]; y += high[c] * k + gap; }
  }); });
  each((w, c) => {
    const m = cfg.moved[c], d = m && onScreen(m), z = d ? scaleOf(d) : size[c], p = d ? [m.x, m.y] : spot[c];
    w.webContents.setZoomFactor(z); w.setBounds({ x: Math.round(p[0]), y: Math.round(p[1]), width: Math.ceil(W * z), height: Math.round(high[c] * z) });
  });
  setTimeout(() => { placing = false; }, 150);
}
const visible = () => KEYS.some((c) => wins[c] && wins[c].isVisible());
const show = () => each((w, c) => (hiddenCard(c) ? w.hide() : w.showInactive()));
function lift() { lifted = true; show(); each((w, c) => !hiddenCard(c) && w.moveTop()); const c = KEYS.find((x) => !hiddenCard(x)); if (c) wins[c].focus(); }
const toggle = () => (visible() && (lifted || !cfg.behind) ? (lifted = false, each((w) => w.hide())) : lift());
const handleOf = (w) => { const b = w.getNativeWindowHandle(); return String(b.length >= 8 ? b.readBigUInt64LE() : b.readUInt32LE()); };
function settle() {
  if (!helper || !cfg.behind || cfg.top || lifted || BrowserWindow.getFocusedWindow()) return;
  const l = []; each((w) => { if (w.isVisible()) l.push(handleOf(w)); }); if (l.length) tell('settle ' + l.join(','));
}
const tell = (s) => { if (helper && helper.stdin.writable) helper.stdin.write(s + '\n'); };

// ---- Claude: ask, project, call
function mine() {
  const h = new Date().getHours(), n = cfg.name || process.env.USERNAME || os.userInfo().username, r = desk.projectsRoot(cfg);
  return { ...me, greeting: h >= 5 && h < 12 ? 'Good morning' : h >= 12 && h < 18 ? 'Good afternoon' : 'Good evening', name: n.charAt(0).toUpperCase() + n.slice(1), project: desk.isDir(cfg.project) ? path.basename(cfg.project) : r ? 'All projects' : 'Choose folder' };
}
const tellMe = (o) => { Object.assign(me, o); send('claude', 'me', mine()); };
const tellAsk = () => { const v = ask.view(), k = JSON.stringify(v); if (k !== asked) { asked = k; send('claude', 'asked', v); } };
async function chooseFolder() {
  const r = await dialog.showOpenDialog({ title: 'Choose the folder that holds all your projects', properties: ['openDirectory'] });
  if (r.canceled || !r.filePaths[0]) return ''; cfg.projectsRoot = r.filePaths[0]; cfg.project = ''; save(); tellMe({}); return cfg.projectsRoot;
}
function projectMenu() {
  const r = desk.projectsRoot(cfg); if (!r) return void chooseFolder();
  const pick = (p) => { cfg.project = p; save(); tellMe({}); };
  Menu.buildFromTemplate([{ label: 'All projects', type: 'radio', checked: !cfg.project, click: () => pick('') }, { type: 'separator' },
    ...desk.listProjects(r).map((p) => ({ label: path.basename(p).replace(/&/g, '&&'), type: 'radio', checked: p.toLowerCase() === (cfg.project || '').toLowerCase(), click: () => pick(p) })),
    { type: 'separator' }, { label: 'Choose projects folder...', click: chooseFolder }]).popup({ window: wins.claude });
}
const stopCaller = () => { if (caller) { const c = caller; caller = null; c.kill(); } };
function watchCall(mode) {
  const c = desk.run('call', ['-Mode', mode], (o) => { if (c === caller && o.kind === 'call') tellMe({ call: o.state, status: o.status }); },
    () => { if (c === caller) { caller = null; if (me.call !== 'idle') tellMe({ call: 'idle', status: 'Call ended' }); } });
  caller = c; if (!c) tellMe({ call: 'idle', status: 'Now press Talk to Claude in the app' });
}
async function call() {
  if (me.call === 'dialing') { stopCaller(); return tellMe({ call: 'idle', status: 'Call cancelled' }); }
  if (me.call === 'live') { stopCaller(); tellMe({ status: 'Hanging up...' }); return watchCall('hangup'); }
  const folder = desk.isDir(cfg.project) ? cfg.project : desk.projectsRoot(cfg) || await chooseFolder(); if (!folder) return;
  tellMe({ call: 'dialing', status: 'Opening Claude Code...' });
  try { await shell.openExternal(desk.codeLink(folder)); } catch { return tellMe({ call: 'idle', status: 'Couldn’t open the Claude app' }); }
  if (me.call === 'dialing') watchCall('start');
}
function pixelArt(b64) { // a cover as 17 x 17 big pixels
  try { const i = nativeImage.createFromBuffer(Buffer.from(b64, 'base64')), s = i.getSize(), n = Math.min(s.width, s.height); if (!n) return ''; return i.crop({ x: (s.width - n) >> 1, y: (s.height - n) >> 1, width: n, height: n }).resize({ width: 17, height: 17, quality: 'best' }).toDataURL(); } catch { return ''; }
}
const tellMedia = () => { send('music', 'media', { ...media, art }); if (phone) phone.send('media', { ...media, art }); };
function startHelper() {
  helper = desk.run('desk', [], (o) => {
    if (o.kind === 'media') { media = o; tellMedia(); }
    else if (o.kind === 'art') { art = o.data ? pixelArt(o.data) : ''; tellMedia(); }
    else if (o.kind === 'moon') { moon = process.platform === 'win32' ? screen.screenToDipPoint({ x: o.x, y: o.y }) : { x: o.x, y: o.y }; place(); }
    else if (o.kind === 'log') console.error('helper:', o.text);
  }, () => { helper = null; });
}

// ---- Tokenling: usage read from the Claude Code chats on this computer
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
const openOrca = () => { const e = desk.orcaExe(); if (e) shell.openPath(e); };
const openLink = (u) => { try { const x = new URL(String(u)); if (x.protocol === 'https:' && x.hostname === 'github.com') shell.openExternal(x.href); } catch {} };
let orcaBusy = false; async function lookOrca() { if (orcaBusy) return; orcaBusy = true; try { core.orca = await desk.orca(); core.push(); } finally { orcaBusy = false; } }
async function startPhone() {
  phone = new Phone({ core, devices: cfg.devices || [], saveDevices: (l) => { cfg.devices = l; save(); }, api: {
    get: () => core.state(), usage: () => index || {}, me: () => mine(), answer: (a) => core.answer(String(a.id), a.choice, a.note), task: (a) => core.task(String(a.project), a.dir ? String(a.dir) : '', a.text), stop: (a) => core.stopTask(a.id),
    media: (a) => media2(a.c), orca: () => openOrca(), talk: (a, me2) => core.talk(me2.id, String(a.project), a.text), endtalk: (_a, me2) => core.endTalk(me2.id) }, port: +process.env.TOKENLING_PORT || 4713 });
  phone.onPaired = () => lookPhone(); if (!(await phone.listen())) phone = null; await lookPhone(); setInterval(() => lookPhone(), 30000);
}

const login = () => ({ path: process.execPath, args: [`"${path.join(__dirname, '..')}"`] });
const menu = () => Menu.buildFromTemplate([
  { label: 'Bring to front or hide (Ctrl+Alt+E)', click: toggle },
  { label: 'Cards', submenu: KEYS.map((c) => ({ label: nameOf(c), type: 'checkbox', checked: !hiddenCard(c), click: () => { cfg.hidden[c] = !hiddenCard(c); save(); place(); show(); } })) },
  { label: 'Screen', submenu: [{ label: 'Moon wallpaper, or the main one', type: 'radio', checked: !cfg.screen, click: () => { delete cfg.screen; cfg.moved = {}; save(); place(); } },
    ...screen.getAllDisplays().map((d, i) => ({ label: `Screen ${i + 1}: ${d.label || ''} ${d.size.width} x ${d.size.height}`, type: 'radio', checked: cfg.screen === d.id, click: () => { cfg.screen = d.id; cfg.moved = {}; save(); place(); } }))] },
  { label: 'Screen for projects', enabled: screen.getAllDisplays().length > 2, submenu: screen.getAllDisplays().map((d, i) => ({ label: `Screen ${i + 1}: ${d.label || ''} ${d.size.width} x ${d.size.height}`, type: 'radio', enabled: d.id !== home().id, checked: (second(home()) || {}).id === d.id, click: () => { cfg.screen2 = d.id; SECOND.forEach((c) => delete cfg.moved[c]); save(); place(); } })) },
  { label: 'Put cards back', click: () => { cfg.moved = {}; save(); place(); } },
  { label: 'Stay behind other windows', type: 'checkbox', checked: !!cfg.behind, click: () => { cfg.behind = !cfg.behind; save(); } },
  { type: 'separator' }, { label: 'Demo work', type: 'checkbox', checked: demo, click: () => setDemo(!demo) }, { label: 'Open the folder', click: () => shell.openPath(root()) }, { label: 'Choose projects folder...', click: chooseFolder }, { label: 'Read usage again', click: readUsage },
  { type: 'separator' }, { label: 'Start with Windows', type: 'checkbox', checked: app.getLoginItemSettings(login()).openAtLogin, click: (i) => app.setLoginItemSettings({ ...login(), openAtLogin: i.checked }) }, { label: 'Quit', click: () => app.quit() }]);

app.whenReady().then(() => {
  resetDemo(); core = new Core(REAL); core.on('data', push);
  try { core.start(); } catch (e) { console.error('Could not make the folder:', e.message); demo = true; } if (demo) core.setDemo(true, demoDir);
  try { cfg = { ...cfg, ...JSON.parse(fs.readFileSync(cfgFile(), 'utf8')) }; } catch { cfg = { ...cfg, ...desk.oldSettings() }; }
  collector = new Collector(path.join(app.getPath('userData'), 'usage.json'));
  ipcMain.handle('get', () => core.state()); ipcMain.handle('me', mine); ipcMain.handle('usage', () => index);
  ipcMain.handle('answer', (_e, id, c, n) => core.answer(id, c, n)); ipcMain.handle('task', (_e, p, d, t) => core.task(String(p), d ? String(d) : '', t)); ipcMain.handle('stop-task', (_e, id) => core.stopTask(id));
  ipcMain.handle('phone', () => phoneInfo()); ipcMain.on('phone-step', phoneStep); ipcMain.on('remove-device', (_e, id) => { if (phone) { phone.remove(String(id)); lookPhone(); } }); ipcMain.on('open-orca', openOrca); ipcMain.on('open-link', (_e, u) => openLink(u));
  ipcMain.handle('demo', (_e, on) => setDemo(on)); ipcMain.on('open', () => shell.openPath(root()));
  ask = new Ask(core.runner, tellAsk); setInterval(tellAsk, 1000);
  ipcMain.handle('ask', async (_e, q) => {
    if (!String(q || '').trim() || (ask.now && ask.now.busy)) return false; const r = desk.projectsRoot(cfg), folder = desk.isDir(cfg.project) ? cfg.project : r || await chooseFolder(); if (!folder) return false;
    const all = [...new Set([...(desk.isDir(cfg.project) ? [cfg.project] : []), ...core.list.flatMap((p) => p.folders), ...desk.listProjects(desk.projectsRoot(cfg))])].filter((d) => fs.existsSync(path.join(d, '.git')));
    ask.ask(q, folder, all); return true;
  });
  ipcMain.handle('ask-now', () => ask.view()); ipcMain.on('ask-stop', () => ask.stop()); ipcMain.on('ask-clear', () => ask.clear());
  ipcMain.on('project', projectMenu); ipcMain.on('call', call); ipcMain.on('media', (_e, c) => media2(c));
  ipcMain.on('open-project', (_e, p) => { if (index && index.projects.some((x) => x.path === p) && desk.isDir(p)) shell.openPath(p); });
  ipcMain.on('height', (e, h) => { const c = KEYS.find((x) => wins[x] && wins[x].webContents === e.sender); if (c && h > 100 && h < 1200 && high[c] !== h) { high[c] = h; place(); } });
  let ready = 0;
  for (const c of KEYS) {
    const w = wins[c] = new BrowserWindow({ width: W, height: high[c], show: false, frame: false, transparent: true, hasShadow: false, resizable: false, maximizable: false, minimizable: false, fullscreenable: false, skipTaskbar: true, title: 'Tokenling: ' + CARDS[c],
      webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, sandbox: true, backgroundThrottling: c !== 'stats' } });
    w.webContents.setWindowOpenHandler(() => ({ action: 'deny' })); w.webContents.on('will-navigate', (e) => e.preventDefault());
    w.on('system-context-menu', (e) => { e.preventDefault(); menu().popup({ window: w }); }); w.webContents.on('context-menu', () => menu().popup({ window: w }));
    w.on('moved', () => { if (placing) return; const [x, y] = w.getPosition(); cfg.moved[c] = { x, y }; save(); });
    w.on('close', (e) => { if (!app.quitting) e.preventDefault(); });
    w.on('blur', () => setTimeout(() => { if (!BrowserWindow.getFocusedWindow()) { lifted = false; settle(); } }, 120));
    w.loadFile(path.join(__dirname, 'index.html'), { query: { card: c } }).then(() => { place(); if (!hiddenCard(c)) w.showInactive(); if (++ready === KEYS.length) { startHelper(); startPhone(); lookOrca(); setInterval(lookOrca, 12000); collector.load().then(readUsage); } });
  }
  screen.on('display-metrics-changed', place); screen.on('display-removed', place); screen.on('display-added', place);
  const px = Buffer.alloc(16 * 16 * 4); for (let i = 0; i < 256; i++) { const x = i % 16, y = i >> 4, on = x > 1 && x < 14 && y > 2 && y < 13, eye = on && (x === 5 || x === 10) && y > 5 && y < 9; px.set(eye ? [19, 20, 20, 255] : on ? [87, 119, 217, 255] : [0, 0, 0, 0], i * 4); }
  tray = new Tray(nativeImage.createFromBitmap(px, { width: 16, height: 16 })); tray.setToolTip('Tokenling'); tray.on('click', toggle); tray.on('right-click', () => tray.popUpContextMenu(menu()));
  globalShortcut.register('Control+Alt+E', toggle);
  setInterval(settle, 1500); setInterval(() => tellMe({}), 60000); setInterval(readUsage, 5 * 60000);
});
app.on('before-quit', () => { app.quitting = true; }); app.on('window-all-closed', () => app.quit());
app.on('will-quit', () => { globalShortcut.unregisterAll(); stopCaller(); if (ask) ask.stopAsk(); if (core) core.stop(); if (phone) phone.close(); if (helper) { helper.stdin.end(); helper.kill(); } try { fs.rmSync(demoDir, { recursive: true, force: true }); } catch {} });
