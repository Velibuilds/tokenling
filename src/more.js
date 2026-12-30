'use strict';
// Project cards, Orca, Phone, and the talk card that only shows on a phone or tablet.
// p1 to p4 are the first four entries of projects.json. Each can name an icon: pack, bus, shoe or nut.
const PROJ = { p1: 'pack', p2: 'bus', p3: 'shoe', p4: 'nut' };
const project = (c) => S && S.projects && S.projects[c[1] - 1];
const face = (p) => (Object.values(PROJ).includes(p.icon) ? p.icon : PROJ[CARD]);

if (PROJ[CARD]) {
  let at3 = 0, said = '', sayT = 0, sending = false; const input = el('input'), form = el('div', 'askrow', input); input.placeholder = 'Give it a task'; input.setAttribute('aria-label', 'Give an agent a task'); input.maxLength = 4000; input.dir = 'auto';
  const tell = (t) => { said = t; clearTimeout(sayT); sayT = setTimeout(() => { said = ''; draw(); }, 7000); draw(); };
  const go = async () => { const p = project(CARD), f = p && p.folders[at3]; if (!f || !input.value.trim() || sending) return; sending = true; const r = await window.live.task(p.id, f.dir, input.value); sending = false; if (r.ok) { input.value = ''; input.blur(); tell('An agent has it. You’ll be asked before anything is sent.'); } else tell(r.error); };
  input.onkeydown = (e) => { if (e.key === 'Enter') go(); if (e.key === 'Escape') input.blur(); }; form.append(btn('Go', 'hot', go));
  const top = el('div'), mid = el('div'), foot = el('div'); let made = false;
  const draw = () => {
    const p = project(CARD); if (!p) { top.replaceChildren(el('div', 'top', sprite(PROJ[CARD], 7), el('div', 't', el('h1', 'm', 'Empty spot'), el('div', 'sub', 'Add a project in projects.json')))); show(top); made = false; return; } at3 = Math.min(at3, p.folders.length - 1); const f = p.folders[at3] || { chats: [] }, name = f.name, many = p.folders.length > 1;
    const task = p.tasks.find((t) => ['heard', 'planned', 'working', 'qa', 'waiting'].includes(t.stage)) || p.tasks.find((t) => Date.now() - Date.parse(t.updated) < 864e5), chat = f.chats[0];
    const state = f.missing ? 'Folder not found' : f.nogit ? 'Not a git project' : f.error ? 'Git: ' + f.error : !f.branch ? 'Reading...' : join(f.branch, f.changes ? f.changes + (f.changes === 1 ? ' unsaved change' : ' unsaved changes') : 'all saved');
    top.replaceChildren(el('div', 'top', sprite(face(p), 7), el('div', 't', el('h1', 'm', p.name), el('div', 'sub', name === p.name ? state : name), name === p.name ? null : el('div', 'sub', state)), many ? el('div', 'flip', icon('sq', 'prev', 3, '#f0eee6', () => { at3 = (at3 + p.folders.length - 1) % p.folders.length; draw(); }, 'Previous folder'), icon('sq', 'next', 3, '#f0eee6', () => { at3 = (at3 + 1) % p.folders.length; draw(); }, 'Next folder')) : null));
    const W = { heard: 'Waiting for a free agent', planned: 'Planning', working: 'Working', qa: 'QA', waiting: 'Needs your yes', done: 'Done', stopped: 'Stopped' }, C = { working: 'You and Claude, busy', waiting: 'Claude is waiting for you', quiet: 'Gone quiet' };
    const li = (a, b) => { const x = el('div', 'li', el('small', '', a), el('b', '', b)); x.title = a; return x; }, l = [];
    if (task) { const x = li(join(W[task.stage], task.step), task.title); if (task.link) { x.classList.add('nodrag'); x.style.cursor = 'pointer'; x.onclick = () => window.live.openLink(task.link); x.firstChild.textContent = 'Pushed. Open it on GitHub'; } l.push(x); }
    if (chat) l.push(li(join(C[chat.state], chat.step), chat.title)); if (!l.length) l.push(li('Nothing running', f.last || 'No agents or chats here'));
    mid.replaceChildren(el('div', 'list', ...l)); const busyP = (task && ['planned', 'working', 'qa'].includes(task.stage)) || (chat && chat.state === 'working');
    foot.replaceChildren(note(busyP ? 'on' : f.branch ? 'ok' : '', said || join(f.when ? 'Last commit ' + ago(f.when) : '', many ? at3 + 1 + ' of ' + p.folders.length : '') || 'Folders are set in projects.json'));
    if (!made) { made = true; show(top, mid, form, foot); } else fit();
  };
  const take2 = (d) => { S = d; const k = JSON.stringify([d.projects, d.demo]); if (k !== shown) { shown = k; draw(); } };
  window.live.onData(take2); document.fonts.ready.then(() => window.live.get()).then(take2); setInterval(draw, 30000);
}

if (CARD === 'orca') {
  const draw = () => {
    const o = S && S.orca, w = (o && o.tasks) || [], n = (s) => w.filter((t) => s.includes(t.status)).length, l = w.filter((t) => ['dispatched', 'blocked', 'ready'].includes(t.status)).slice(0, 2);
    const [a, b] = !o ? ['Orca', 'Looking for it...'] : !o.found ? ['Orca', 'Its command isn’t set up yet'] : !o.running ? ['Orca is closed', 'Open it to see its agents'] : [w.length ? n(['dispatched']) + ' of ' + w.length + ' running' : 'Orca is open', o.note || (w.length ? 'Jobs between Orca’s agents' : 'No team jobs right now')];
    show(el('div', 'top', sprite('whale', 7, null, { k: '#d97757', w: '#f0eee6', c: '#d97757', g: '#8a432b' }), el('div', 't', el('h1', 'm', a), el('div', 'sub', b))), l.length ? el('div', 'list', ...l.map((t) => el('div', 'li one', el('b', '', t.title), el('small', '', { dispatched: 'running', blocked: 'has a question', ready: 'up next' }[t.status])))) : null,
      el('div', 'row', btn('Open Orca', 'hot', () => window.live.openOrca())), note(o && o.running ? 'on' : '', w.length ? join(n(['completed']) + ' finished', n(['failed']) ? n(['failed']) + ' failed' : '') : 'Jobs that Orca hands between agents'));
  };
  const t3 = (d) => { S = d; const k = JSON.stringify(d.orca || 0); if (k !== shown) { shown = k; draw(); } }; window.live.onData(t3); document.fonts.ready.then(() => window.live.get()).then(t3);
}

if (CARD === 'phone') {
  const draw = (p) => {
    const url = p.url, h = el('div', 'phone'), t = el('div', 't');
    if (url) { const q = qrcode(0, 'M'); q.addData(url); q.make(); const n = q.getModuleCount(), c = el('canvas', 'qr'); c.width = c.height = n + 4; const g = c.getContext('2d'); g.fillStyle = '#f0eee6'; g.fillRect(0, 0, n + 4, n + 4); g.fillStyle = '#141413'; for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (q.isDark(y, x)) g.fillRect(x + 2, y + 2, 1, 1); c.setAttribute('role', 'img'); c.setAttribute('aria-label', 'QR code for ' + url); h.append(c); }
    else h.append(sprite('phonepad', 7));
    if (url) t.append(el('div', 'sub', 'Scan, then type this code'), el('div', 'code', p.code.slice(0, 3) + ' ' + p.code.slice(3)), el('div', 'sub', url.replace('https://', '')));
    else t.append(el('h1', 'm', 'Phone and tablet'), el('p', 'txt', p.tail === 'missing' ? 'Install Tailscale on this PC, your phone and your tablet, with the same account. It’s a private line between your own devices.' : p.tail === 'off' ? 'Tailscale is here but not signed in. Open it from the tray and sign in.' : 'Tailscale is ready. One more step switches on the private link.'));
    h.append(t); const dev = p.devices.map((d) => { const x = el('div', 'li one', el('b', '', d.name), btn('Remove', 'small', () => window.live.removeDevice(d.id))); return x; });
    show(h, !url ? el('div', 'row', btn(p.tail === 'missing' ? 'Get Tailscale' : p.tail === 'off' ? 'Check again' : 'Switch it on', 'hot', () => window.live.phoneStep())) : null, dev.length ? el('div', 'list', ...dev) : null, note(p.error ? '' : url ? 'on' : '', p.error || (dev.length ? dev.length + (dev.length === 1 ? ' device paired' : ' devices paired') : 'Only paired devices get in')));
  };
  window.live.onPhone(draw); document.fonts.ready.then(() => window.live.phone()).then(draw);
}

if (CARD === 'talk') {
  // Your voice becomes text on the phone, Claude Code on the PC answers, and the phone reads it out.
  const Rec = window.SpeechRecognition || window.webkitSpeechRecognition, LANG = [['en-US', 'English'], ['ar', 'العربية'], ['tr-TR', 'Türkçe']]; let on = false, state = 'off', who = '', li = 0, heard = '', reply2 = '', task = '', rec = null, err = '', wake = null;
  try { li = +localStorage.getItem('lang') || 0; who = localStorage.getItem('who') || who; } catch {}
  const keep = (k, v) => { try { localStorage.setItem(k, v); } catch {} };
  const T = { off: ['Talk to Claude', 'About your projects, hands free'], listen: ['Listening...', 'Say it, then pause'], think: ['Thinking...', 'Reading the project on your PC'], speak: ['Claude', 'Tap Skip to answer now'] };
  const draw = () => {
    const p = S && S.projects ? S.projects : []; if (!p.some((x) => x.id === who)) who = p[0] ? p[0].id : ''; const sel = el('select'); sel.setAttribute('aria-label', 'Project'); p.forEach((x) => { const o = el('option', '', x.name); o.value = x.id; o.selected = x.id === who; sel.append(o); }); sel.onchange = () => { who = sel.value; keep('who', who); }; sel.disabled = on;
    const lang = btn(LANG[li][1], '', () => { li = (li + 1) % LANG.length; keep('lang', li); draw(); }, 'Language: ' + LANG[li][1]); lang.disabled = on;
    const callB = el('button', 'hot' + (on ? ' live' : ''), sprite('phone', 3, '#141413'), el('span', '', on ? 'Hang up' : 'Call')); callB.onclick = () => (on ? end() : start()); callB.disabled = !Rec && !on;
    show(el('div', 'top', sprite('mic', 7), el('div', 't', el('h1', 'm', T[state][0]), el('div', 'sub', T[state][1]))), heard || reply2 ? el('div', 'field', heard ? el('p', 'you', heard) : null, reply2 ? el('h2', '', reply2) : null) : null,
      task ? el('div', 'field', el('p', '', 'Start this task?'), el('h2', '', task), el('div', 'row', btn('Start it', 'hot', async () => { const r = await window.live.task(who, '', task); err = r.ok ? 'An agent has it' : r.error; task = ''; draw(); }), btn('Not now', '', () => { task = ''; draw(); }))) : null,
      on ? null : el('div', 'row pickrow', sel, lang), el('div', 'row callrow', callB, on && state === 'speak' ? btn('Skip', '', () => { speechSynthesis.cancel(); }) : null), note(on ? 'on' : '', err || (!Rec ? 'This browser can’t listen. Use Chrome.' : on ? 'Claude can read the project, not change it' : 'Uses your phone’s own voice typing')));
  };
  const listen = () => {
    if (!on) return; state = 'listen'; draw(); let text = '', stopErr = ''; rec = new Rec(); rec.lang = LANG[li][0]; rec.interimResults = true; rec.continuous = false;
    rec.onresult = (e) => { text = [...e.results].map((r) => r[0].transcript).join(' ').trim(); heard = text; draw(); };
    rec.onerror = (e) => { stopErr = e.error; }; rec.onend = () => { rec = null; if (!on) return; if (['not-allowed', 'service-not-allowed'].includes(stopErr)) { err = 'Allow the microphone for this page, then call again'; return end(); } if (stopErr === 'network') { err = 'No connection for voice typing'; return end(); } if (text) return send(text); quiet++; if (quiet > 5) { err = 'Hung up, it was quiet'; return end(); } listen(); };
    try { rec.start(); } catch { setTimeout(listen, 400); }
  };
  let quiet = 0;
  const send = async (text) => { quiet = 0; state = 'think'; reply2 = ''; err = ''; draw(); let r; try { r = await window.live.talk(who, text); } catch { r = { ok: false, error: 'Your PC can’t be reached' }; } if (!on) return; if (!r.ok) { err = r.error; return speak('Sorry. ' + r.error); } task = r.task || task; reply2 = r.text; speak(r.text || 'Here is the task. Tap start if you want it.'); };
  const speak = (t) => { state = 'speak'; draw(); const u = new SpeechSynthesisUtterance(t), g = LANG[li][0]; u.lang = g; const v = speechSynthesis.getVoices().find((x) => x.lang.replace('_', '-').startsWith(g.slice(0, 2))); if (v) u.voice = v; let done = false; const next = () => { if (!done) { done = true; clearTimeout(k); listen(); } }, k = setTimeout(next, 4000 + t.length * 120); u.onend = next; u.onerror = next; speechSynthesis.speak(u); };
  const start = async () => { on = true; quiet = 0; heard = reply2 = task = err = ''; speechSynthesis.cancel(); speechSynthesis.speak(new SpeechSynthesisUtterance('')); try { wake = await navigator.wakeLock.request('screen'); } catch {} listen(); };
  const end = () => { on = false; state = 'off'; if (rec) rec.abort(); speechSynthesis.cancel(); if (wake) { wake.release().catch(() => {}); wake = null; } window.live.endTalk(); draw(); };
  const t4 = (d) => { S = d; if (!shown) { shown = '1'; draw(); } }; window.live.onData(t4); document.fonts.ready.then(() => window.live.get()).then(t4);
}
