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
    const p = project(CARD); if (!p) { top.replaceChildren(el('div', 'top', sprite(PROJ[CARD], 7), el('div', 't', el('h1', 'm', 'Empty spot'), el('div', 'sub', 'Add a project in Orca')))); show(top); made = false; return; } at3 = Math.min(at3, p.folders.length - 1); const f = p.folders[at3] || { chats: [] }, name = f.name, many = p.folders.length > 1;
    const task = p.tasks.find((t) => ['heard', 'planned', 'working', 'qa', 'waiting'].includes(t.stage)) || p.tasks.find((t) => Date.now() - Date.parse(t.updated) < 864e5), chat = f.chats[0];
    const state = f.missing ? 'Folder not found' : f.nogit ? 'Not a git project' : f.error ? 'Git: ' + f.error : !f.branch ? 'Reading...' : join(f.branch, f.changes ? f.changes + (f.changes === 1 ? ' unsaved change' : ' unsaved changes') : 'all saved');
    top.replaceChildren(el('div', 'top', sprite(face(p), 7), el('div', 't', el('h1', 'm', p.name), el('div', 'sub', name === p.name ? state : name), name === p.name ? null : el('div', 'sub', state)), many ? el('div', 'flip', icon('sq', 'prev', 3, '#f0eee6', () => { at3 = (at3 + p.folders.length - 1) % p.folders.length; draw(); }, 'Previous folder'), icon('sq', 'next', 3, '#f0eee6', () => { at3 = (at3 + 1) % p.folders.length; draw(); }, 'Next folder')) : null));
    const W = { heard: 'Waiting for a free agent', planned: 'Planning', working: 'Working', qa: 'QA', waiting: 'Needs your yes', done: 'Done', stopped: 'Stopped' }, C = { working: 'Busy', waiting: 'Waiting for you', idle: 'Open in Orca', quiet: 'Gone quiet' };
    const li = (a, b) => { const x = el('div', 'li', el('small', '', a), el('b', '', b)); x.title = a; return x; }, l = [];
    if (task) { const x = li(join(W[task.stage], task.step), task.title); if (task.link) { x.classList.add('nodrag'); x.style.cursor = 'pointer'; x.onclick = () => window.live.openLink(task.link); x.firstChild.textContent = 'Pushed. Open it on GitHub'; } l.push(x); }
    if (chat) l.push(li(join(C[chat.state], chat.step), chat.title)); if (!l.length) l.push(li('Nothing running', f.last || 'No agents or chats here'));
    mid.replaceChildren(el('div', 'list', ...l)); const busyP = (task && ['planned', 'working', 'qa'].includes(task.stage)) || (chat && chat.state === 'working');
    foot.replaceChildren(note(busyP ? 'on' : f.branch ? 'ok' : '', said || join(f.when ? 'Last commit ' + ago(f.when) : '', many ? at3 + 1 + ' of ' + p.folders.length : '') || 'From Orca'));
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
    else t.append(el('h1', 'm', 'Phone and tablet'), el('p', 'txt', p.tail === 'missing' ? 'Install Tailscale on this computer, your phone and your tablet, with the same account. It’s a private line between your own devices.' : p.tail === 'off' ? 'Tailscale is here but not signed in. Open it from the tray and sign in.' : 'Tailscale is ready. One more step switches on the private link.'));
    h.append(t); const dev = p.devices.map((d) => { const x = el('div', 'li one', el('b', '', d.name), btn('Remove', 'small', () => window.live.removeDevice(d.id))); return x; });
    show(h, !url ? el('div', 'row', btn(p.tail === 'missing' ? 'Get Tailscale' : p.tail === 'off' ? 'Check again' : 'Switch it on', 'hot', () => window.live.phoneStep())) : null, dev.length ? el('div', 'list', ...dev) : null, note(p.error ? '' : url ? 'on' : '', p.error || (dev.length ? dev.length + (dev.length === 1 ? ' device paired' : ' devices paired') : 'Only paired devices get in')));
  };
  window.live.onPhone(draw); document.fonts.ready.then(() => window.live.phone()).then(draw);
}

if (CARD === 'talk') {
  // The same Claude, in the same chat, as the card on your computer. Type, or call: your voice becomes text on the phone and the phone reads the answer out.
  const Rec = window.SpeechRecognition || window.webkitSpeechRecognition, LANG = [['en-US', 'English'], ['ar', 'العربية'], ['tr-TR', 'Türkçe']]; let on = false, state = 'off', li = 0, heard = '', rec = null, err = '', wake = null, A = null, quiet = 0;
  try { li = +localStorage.getItem('lang') || 0; } catch {}
  const T = { listen: ['Listening...', 'Say it, then pause'], think: ['Thinking...', 'Your computer is on it'], speak: ['Claude', 'Tap Skip to answer now'] };
  const input = el('input'), h = el('h1', 'm'), sub = el('div', 'sub'), you = el('p', 'you'), out = el('pre', 'nodrag said'), field = el('div', 'field', you, out), foot = el('div'), row = el('div', 'row callrow'); input.placeholder = 'What are we making?'; input.setAttribute('aria-label', 'Tell Claude'); input.maxLength = 4000; input.dir = out.dir = 'auto';
  const ask = async () => { const q = input.value.trim(); if (!q) return; err = ''; const was = A; A = { q, busy: true, steps: ['Sent to your computer'], text: '' }; draw(); try { const r = await window.live.ask(q); if (r.ok) { input.value = ''; input.blur(); } else { err = r.error; A = was; } } catch { err = 'Your computer can’t be reached'; A = was; } draw(); };
  input.onkeydown = (e) => { if (e.key === 'Enter') ask(); }; const typed = el('div', 'askrow', input, btn('Ask', 'hot', ask));
  const draw = () => {
    [h.textContent, sub.textContent] = on ? T[state] : A && A.busy ? ['On it...', 'Your computer is on it'] : ['Talk to Claude', 'All your projects, one chat']; typed.hidden = on; const q = on ? heard : A && A.q, t = on && state === 'listen' ? '' : !A ? '' : A.busy ? A.steps.map((s) => '> ' + s).join('\n') : A.text; field.hidden = !q && !t; you.textContent = q || ''; you.hidden = !q; out.textContent = t || ''; out.hidden = !t;
    const lang = btn(LANG[li][1], '', () => { li = (li + 1) % LANG.length; try { localStorage.setItem('lang', li); } catch {} draw(); }, 'Language: ' + LANG[li][1]), callB = el('button', 'hot' + (on ? ' live' : ''), sprite('phone', 3, '#141413'), el('span', '', on ? 'Hang up' : 'Call')); callB.onclick = () => (on ? end() : start()); callB.disabled = !Rec && !on;
    row.replaceChildren(...[callB, on && state === 'speak' ? btn('Skip', '', () => speechSynthesis.cancel()) : null, on ? null : lang, !on && A && A.busy ? btn('Stop', '', () => window.live.askStop()) : null, !on && A && !A.busy ? btn('New chat', '', () => window.live.askClear()) : null].filter(Boolean));
    foot.replaceChildren(note(on || (A && A.busy) ? 'on' : '', err || (!Rec ? 'To call, open this in Chrome' : on ? 'Approving is still a button' : 'Say or type what to start, change or stop'))); fit();
  };
  const listen = () => {
    if (!on) return; state = 'listen'; heard = ''; draw(); let text = '', stopErr = ''; rec = new Rec(); rec.lang = LANG[li][0]; rec.interimResults = true; rec.continuous = false;
    rec.onresult = (e) => { text = [...e.results].map((r) => r[0].transcript).join(' ').trim(); heard = text; draw(); };
    rec.onerror = (e) => { stopErr = e.error; }; rec.onend = () => { rec = null; if (!on) return; if (['not-allowed', 'service-not-allowed'].includes(stopErr)) { err = 'Allow the microphone for this page, then call again'; return end(); } if (stopErr === 'network') { err = 'No connection for voice typing'; return end(); } if (text) return send(text); quiet++; if (quiet > 5) { err = 'Hung up, it was quiet'; return end(); } listen(); };
    try { rec.start(); } catch { setTimeout(listen, 400); }
  };
  const send = async (text) => { quiet = 0; state = 'think'; err = ''; draw(); let r; try { r = await window.live.ask(text, true); } catch { r = { ok: false, error: 'Your computer can’t be reached' }; } if (!on) return; if (!r.ok) err = r.error; speak(r.ok ? r.text : 'Sorry. ' + r.error); };
  const speak = (t) => { state = 'speak'; draw(); const u = new SpeechSynthesisUtterance(t), g = LANG[li][0]; u.lang = g; const v = speechSynthesis.getVoices().find((x) => x.lang.replace('_', '-').startsWith(g.slice(0, 2))); if (v) u.voice = v; let done = false; const next = () => { if (!done) { done = true; clearTimeout(k); listen(); } }, k = setTimeout(next, 4000 + t.length * 120); u.onend = next; u.onerror = next; speechSynthesis.speak(u); };
  const start = () => { on = true; quiet = 0; err = ''; speechSynthesis.cancel(); speechSynthesis.speak(new SpeechSynthesisUtterance('')); if (navigator.wakeLock) navigator.wakeLock.request('screen').then((w) => { if (on) wake = w; else w.release(); }).catch(() => {}); listen(); }; // a call never waits for that
  const end = () => { on = false; state = 'off'; if (rec) rec.abort(); speechSynthesis.cancel(); if (wake) { wake.release().catch(() => {}); wake = null; } draw(); };
  const take4 = (a) => { A = a; draw(); }; show(el('div', 'top', sprite('mic', 7), el('div', 't', h, sub)), field, typed, row, foot); draw(); window.live.onAsk(take4); document.fonts.ready.then(() => window.live.askNow()).then(take4);
}

if (CARD === 'board') {
  // Every task on one board. Tap one to see where it stands.
  const COLS = [['To do', ['heard', 'planned']], ['Working', ['working', 'qa']], ['Your yes', ['waiting']], ['Done', ['done', 'stopped']]]; let pick = '';
  const all = (s) => {
    const day = (t) => Date.now() - Date.parse(t.updated) < 864e5, l = s.tasks.filter((t) => (t.runner || s.demo) && (!['done', 'stopped'].includes(t.stage) || day(t))).map((t) => ({ id: t.id, title: t.title, from: t.project, stage: t.stage, step: t.step, stop: t.runner && ['heard', 'planned', 'working', 'qa'].includes(t.stage), cut: t.runner && t.stage === 'stopped' && t.cut === true }));
    for (const a of s.approvals) if (!l.some((x) => x.id === a.id)) l.push({ id: a.id, title: a.title, from: a.project || a.kind, stage: 'waiting', step: a.detail }); for (const h of s.hearing || []) if (!l.some((x) => x.id === h.id)) l.push({ id: h.id, title: h.title, from: h.step || 'Reading a meeting', stage: h.lane || 'heard', step: h.why || h.step }); return l;
  };
  const draw = () => {
    const l = all(S), old = box.querySelector('.board'), x = old ? old.scrollLeft : 0, on = l.filter((t) => ['planned', 'working', 'qa'].includes(t.stage)).length, yes = l.filter((t) => t.stage === 'waiting').length, p = l.find((t) => t.id === pick);
    const b = el('div', 'board', ...COLS.map(([name, k]) => { const c = l.filter((t) => k.includes(t.stage)), s = el('section', c.length ? 'has' + (name === 'Your yes' ? ' you' : '') : '', el('h2', '', el('span', '', name), el('span', '', String(c.length)))); for (const t of c.slice(0, 6)) { const e = el('button', '', el('b', '', t.title), el('small', '', join(t.from, { qa: 'QA', stopped: 'stopped' }[t.stage]))); e.onclick = () => { if (t.stage === 'waiting') return window.live.go('yes'); pick = pick === t.id ? '' : t.id; draw(); }; s.append(e); } if (c.length > 6) s.append(el('small', '', c.length - 6 + ' more')); return s; })); b.tabIndex = 0; b.setAttribute('aria-label', 'Tasks');
    show(el('div', 'top', sprite('bot', 7), el('div', 't', el('h1', 'm', 'Tasks'), el('div', 'sub', join(on ? on + ' moving' : '', yes ? yes + (yes === 1 ? ' needs' : ' need') + ' your yes' : '') || (l.length ? 'Nothing moving right now' : 'Tell Claude what to work on')))), b, p ? el('div', 'field', el('h2', '', p.title), el('p', '', p.step || ''), p.stop ? el('div', 'row', btn('Stop it', '', () => { window.live.stopTask(p.id); pick = ''; draw(); })) : p.cut ? el('div', 'row', btn('Carry on', '', () => { window.live.carryOn(p.id); pick = ''; draw(); })) : null) : null, note(on ? 'on' : '', demoNote() || 'Done ones stay here for a day')); b.scrollLeft = x;
  };
  const take5 = (d) => { S = d; const k = JSON.stringify([d.tasks, d.approvals, d.hearing]); if (k !== shown) { shown = k; draw(); } }; window.live.onData(take5); document.fonts.ready.then(() => window.live.get()).then(take5);
}
