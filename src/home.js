'use strict';
// The Claude and Music cards (from PixelWidgets) and Tokenling (from the Claude Board).
const show = (...k) => { box.replaceChildren(...k.filter(Boolean)); fit(); };
const icon = (cls, s, px, tint, fn, name) => { const b = btn(sprite(s, px, tint), cls, fn, name); return b; };

if (CARD === 'claude') {
  const h1 = el('h1'), h2 = el('h1'), input = el('input'), text = el('span'), dot = el('i', 'dot'), label = el('span'), callB = el('button', 'call hot');
  input.placeholder = 'What are we making?'; input.setAttribute('aria-label', 'Ask Everything'); input.maxLength = 4000; input.dir = 'auto';
  let M = {}, n = 0;
  const ask = async () => { if (await window.live.ask(input.value)) { input.value = ''; input.blur(); } };
  input.onkeydown = (e) => { if (e.key === 'Enter') ask(); if (e.key === 'Escape') input.blur(); };
  const chans = el('div', 'chans'); chans.hidden = true; callB.onclick = () => window.live.call();
  const hello = el('div', 't', h1, h2), talkQ = el('h1', 'm'), talkS = el('div', 'sub'), talk = el('div', 't', talkQ, talkS), out = el('pre', 'nodrag said'), field = el('div', 'field', out), board = () => (window.live.openWall ? btn('Board', '', () => window.live.openWall()) : null), two = el('div', 'two', callB, board() || '');
  const stopB = btn('Stop', '', () => window.live.askStop()), newB = btn('New chat', '', () => { window.live.askClear(); input.focus(); }), callC = btn('Call', '', () => window.live.call()), after = el('div', 'row', stopB, callC, newB, board() || ''), langB = btn('', '', () => window.live.callLang(), 'Language of the call'), onCall = el('div', 'row', btn('Hang up', 'hot', () => window.live.call()), langB); out.dir = 'auto'; out.tabIndex = 0; let A = null;
  show(el('div', 'top', sprite('bubble', 7), hello, talk), field, el('div', 'askrow', input, btn('Ask', 'hot', ask)), chans, two, after, onCall, el('div', 'status', dot, text));
  // While Claude works the card shows its steps, then the answer. Nothing opens anywhere else.
  const rows = () => { const c = !!M.lang && M.call !== 'idle'; onCall.hidden = !c; two.hidden = c || !!A; after.hidden = c || !A; langB.textContent = M.lang || ''; callC.hidden = !M.lang; };
  const chat = (a) => {
    A = a; for (const x of [talk, field]) x.hidden = !a; hello.hidden = !!a; rows(); input.placeholder = a ? 'Ask Everything' : 'What are we making?'; if (M.greeting) draw(M); if (!a) return fit();
    talkQ.textContent = a.q; talkS.textContent = 'Everything · ' + a.state + (a.next ? `, ${a.next} more waiting` : ''); stopB.hidden = !a.busy; const t = a.busy ? a.steps.map((s) => '> ' + s).join('\n') : a.text || 'No answer came back'; if (out.textContent !== t) { out.textContent = t; out.scrollTop = a.busy ? out.scrollHeight : 0; } fit();
  };
  const draw = (m) => {
    M = m; h1.textContent = m.greeting + ','; h2.textContent = m.name; rows(); text.textContent = !A || m.call !== 'idle' ? m.status : A.busy ? 'Claude Code is on it' : 'Sees all your work and channels'; const live = m.call === 'live';
    dot.className = 'dot ' + (live || (A && A.busy) ? 'on' : m.call === 'dialing' ? 'ok' : ''); callB.className = 'call' + (live ? '' : ' hot'); label.textContent = live ? 'Hang up' : m.call === 'dialing' ? 'Calling' : 'Call Claude'; callB.replaceChildren(sprite('phone', 3, live ? '#f0eee6' : '#141413'), label); fit();
  };
  setInterval(() => { if (M.call === 'dialing') label.textContent = 'Calling' + '.'.repeat(calm ? 3 : n++ % 4); }, 400);
  // One button per channel. The dot says whether it is working or something of it needs your yes.
  const channels = (l) => { l = l.slice(1); chans.hidden = !l.length; chans.replaceChildren(...l.map((c) => { const b = btn('', '', () => window.live.openChannel(c.id), `${c.name}${c.busy ? ', working' : c.fresh ? ', answered' : c.yes ? ', needs your yes' : ''}`); b.append(el('i', 'dot ' + (c.busy || c.fresh ? 'on' : c.yes ? 'ok' : '')), el('span', '', c.name + (c.fresh && !c.busy ? ' answered' : ''))); return b; })); fit(); };
  if (window.live.onChannels) { window.live.onChannels(channels); window.live.channels().then((o) => channels(o.list)); }
  chat(null); window.live.onMe(draw); if (window.live.onAsk) { window.live.onAsk(chat); window.live.askNow().then(chat); } document.fonts.ready.then(() => window.live.me()).then(draw);
}

if (CARD === 'music') {
  let m = { has: false }, got = Date.now(), n = 0, key = '';
  const draw = () => {
    const title = !m.has ? 'Nothing playing' : m.title || 'Unknown track', cover = el('div', 'cover' + (m.has && m.art ? ' art' : '')); if (m.has && m.art) { const i = el('img'); i.src = m.art; i.alt = ''; cover.append(i); } else cover.append(sprite('cassette', 8));
    const eq = el('div', 'eq'); for (let i = 0; i < 8; i++) eq.append(el('i'));
    const send = (c) => () => window.live.media(c), t = el('div', 't', el('div', 'top', el('div', 't', el('h1', 'm', title), el('div', 'sub', m.has ? m.artist : 'Start a song in any app')), eq),
      el('div', 'row', icon('', 'mprev', 2, '#f0eee6', send('prev'), 'Previous'), icon('hot', m.playing ? 'pause' : 'play', 2, '#141413', send('play'), m.playing ? 'Pause' : 'Play'), icon('', 'mnext', 2, '#f0eee6', send('next'), 'Next')));
    t.firstChild.style.minHeight = '60px'; const seg = el('div', 'seg'); for (let i = 0; i < 24; i++) seg.append(el('i')); show(el('div', 'music', cover, t), seg, window.live.closeMe ? note(m.playing ? 'on' : '', m.playing ? 'Playing' : m.has ? 'Paused' : 'Nothing playing') : null); move();
  };
  const move = () => {
    const pos = m.has ? Math.min(m.dur, m.pos + (m.playing ? (Date.now() - got) / 1000 : 0)) : 0, on = m.has && m.dur > 0 ? Math.round((pos / m.dur) * 24) : 0;
    document.querySelectorAll('.seg i').forEach((b, i) => b.classList.toggle('on', i < on));
    document.querySelectorAll('.eq i').forEach((b, i) => { const h = [30, 50, 40, 60, 30, 50, 20, 40][i]; b.style.height = (m.playing ? Math.max(10, Math.round((h * (calm ? 1 : Math.abs(Math.sin(n * 0.35 + i * 1.7)))) / 10) * 10) : 10) + 'px'; });
  };
  window.live.onMedia((d) => { m = d; got = Date.now(); const k = JSON.stringify([d.has, d.title, d.artist, d.playing, d.art]); if (k !== key) { key = k; draw(); } });
  setInterval(() => { n++; if (m.playing) move(); }, 125); document.fonts.ready.then(draw);
}

if (CARD === 'stats') {
  const fmt = (n) => (n >= 1e9 ? (n / 1e9).toFixed(1) + 'B' : n >= 1e6 ? (n / 1e6).toFixed(1) + 'M' : n >= 1e3 ? Math.round(n / 1e3) + 'k' : String(Math.round(n || 0)));
  const money = (n) => '$' + (n >= 1000 ? (n / 1000).toFixed(1) + 'k' : n >= 10 ? Math.round(n) : (n || 0).toFixed(2));
  const iso = (d) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const back = (day, n) => { const [y, m, d] = day.split('-').map(Number); return iso(new Date(y, m - 1, d - n)); };
  const pretty = (day) => { const [y, m, d] = day.split('-').map(Number); return new Date(y, m - 1, d).toLocaleDateString('en-GB', { month: 'short', day: 'numeric' }); };
  const TIERS = [[0, 'Asleep', '#6e6c64', '#4a4842'], [5e4, 'Waking up', '#a5705a', '#6e4636'], [25e4, 'Peckish', '#b85c3a', '#8a432b'], [1e6, 'Well fed', '#d97757', '#b85c3a'], [4e6, 'Getting round', '#e68a6b', '#b85c3a'], [12e6, 'Glowing', '#e8b06a', '#b9803f'], [3e7, 'Drink some water', '#cfcdbf', '#8f8c80']];
  const MIX = ['#d97757', '#f0eee6', '#8a432b', '#cfcdbf', '#6e6c64'], DICE = [['d6', () => 1 + Math.floor(Math.random() * 6)], ['d20', () => 1 + Math.floor(Math.random() * 20)], ['Coin', () => (Math.random() < 0.5 ? 'Heads' : 'Tails')], ['1 to 100', () => 1 + Math.floor(Math.random() * 100)], ['Yes or no', () => (Math.random() < 0.5 ? 'Yes' : 'No')]];
  let D = null, wait = 'Reading your chats...', p = 0, phase = 'work', end = 0, left = 25 * 60, die = 0, roll = '', by = {};
  const bars = (l, mark) => { const top = Math.max(...l, 1), b = el('div', 'bars'); l.forEach((v, i) => { const x = el('i', i === mark ? 'now' : v ? 'on' : ''); x.style.height = Math.max(5, Math.round((v / top) * 13) * 5) + 'px'; b.append(x); }); return b; };
  const axis = (...a) => el('div', 'axis', ...a.map((x) => el('span', '', x)));
  const clock = () => { const s = end ? Math.max(0, Math.ceil((end - Date.now()) / 1000)) : left; return String(Math.floor(s / 60)).padStart(2, '0') + ':' + String(s % 60).padStart(2, '0'); };
  const day = (d) => by[d] || { tokens: 0, cost: 0, msgs: 0 };
  const pages = [
    ['Today', () => { const t = day(D.today), avg = [1, 2, 3, 4, 5, 6, 7].reduce((n, i) => n + day(back(D.today, i)).tokens, 0) / 7, pc = avg ? Math.round((t.tokens / avg - 1) * 100) : null, l = []; for (let i = 13; i >= 0; i--) l.push(day(back(D.today, i)).tokens);
      return [fmt(t.tokens) + ' tokens today', join(t.msgs + ' messages', pc === null ? '' : (pc >= 0 ? '+' : '') + pc + '% on usual'), bars(l, 13), axis('14 days', 'worth ' + money(t.cost) + (D.anyUnpriced ? ' or so' : '') + ' on the API', 'today')]; }],
    ['Projects', () => { const l = (D.projects7.length ? D.projects7 : D.projects).slice(0, 3), r = el('div', 'rows'); l.forEach((x) => { const u = el('u'); u.style.width = Math.max(4, (x.tokens / l[0].tokens) * 100) + '%'; const b = el('button', '', el('b', '', x.name), u, el('small', '', fmt(x.tokens))); b.title = 'Open ' + x.path; b.onclick = () => window.live.openProject(x.path); r.append(b); });
      return [l[0] ? l[0].name : 'No projects yet', 'Most used in the last 7 days', r]; }],
    ['Activity', () => { const act = D.days.filter((d) => d.tokens > 0), v = act.map((d) => d.tokens).sort((a, b) => a - b), q = (f) => v[Math.floor((v.length - 1) * f)] || 0, t = [q(0.25), q(0.5), q(0.75)], g = el('div', 'heat'), [y, m, dd] = D.today.split('-').map(Number), start = 25 * 7 + ((new Date(y, m - 1, dd).getDay() + 6) % 7);
      for (let i = 0; i < 26 * 7; i++) { const k = back(D.today, start - i), n = day(k).tokens, c = el('i', k > D.today ? 'void' : n ? 'l' + (n <= t[0] ? 1 : n <= t[1] ? 2 : n <= t[2] ? 3 : 4) : ''); if (k <= D.today) c.title = pretty(k) + ': ' + (n ? fmt(n) + ' tokens' : 'quiet'); g.append(c); }
      const s = D.streak.current; return [s === 1 ? '1 day in a row' : s + ' days in a row', join('Best ' + D.streak.best, act.length + ' active days'), g]; }],
    ['Models', () => { const l = D.models.slice(0, 5), mix = el('div', 'mix'), key = el('div', 'key'); let sum = 0, at2 = 0; l.forEach((m, i) => { sum += m.share; const to = i === l.length - 1 && l.length === D.models.length ? 24 : Math.round(sum * 24); for (; at2 < to; at2++) { const b = el('i'); b.style.background = tone(MIX[i]); mix.append(b); } const dot = el('i'); dot.style.background = tone(MIX[i]); if (m.share >= 0.005) key.append(el('span', '', dot, nice(m) + ' ' + Math.round(m.share * 100) + '%')); });
      return [l[0] ? nice(l[0]) : 'No models yet', 'Most used, all time', mix, key]; }],
    ['Rhythm', () => { const top = D.hours.indexOf(Math.max(...D.hours)); return ['Busiest at ' + String(top).padStart(2, '0') + ':00', 'Your messages by hour, all time', bars(D.hours, top), axis('00', '06', '12', '18', '23')]; }],
    ['Focus', () => [clock(), phase === 'work' ? 'Work, then a 5 minute break' : 'Break, then back to work', el('div', 'row', btn(end ? 'Pause' : 'Start', 'hot', () => { if (end) { left = Math.ceil((end - Date.now()) / 1000); end = 0; } else end = Date.now() + left * 1000; draw(); }), btn('Reset', '', () => { end = 0; phase = 'work'; left = 25 * 60; draw(); }))]],
    ['Decide', () => [roll === '' ? DICE[die][0] : String(roll), roll === '' ? 'Let the dice choose' : 'The ' + DICE[die][0].toLowerCase() + ' has spoken', el('div', 'row', btn(DICE[die][0] === 'Coin' ? 'Flip' : 'Roll', 'hot', () => { roll = DICE[die][1](); draw(); }), btn('Change', '', () => { die = (die + 1) % DICE.length; roll = ''; draw(); }))]],
  ];
  const nice = (m) => { const s = (m.source === 'opencode' ? m.display : m.model.replace(/^claude-/, '')).replace(/-(\d+)-(\d+)$/, ' $1.$2').replace(/-/g, ' '); return s.charAt(0).toUpperCase() + s.slice(1) + (m.priced ? '' : '*'); };
  const draw = () => {
    const f = document.activeElement && document.activeElement.textContent, fl = document.activeElement && document.activeElement.getAttribute('aria-label');
    const need = p < 5, tokens = D ? day(D.today).tokens : 0, tier = TIERS.filter((t) => tokens >= t[0]).pop();
    const [a, b, ...body] = need && (!D || !D.days.length) ? [D ? 'No chats yet' : 'One moment', D ? 'Claude Code chats show up here' : wait] : pages[p][1]();
    const go = (n) => () => { p = (p + n + pages.length) % pages.length; draw(); };
    show(el('div', 'top', sprite(tokens < 5e4 ? 'lingasleep' : 'ling', 7, null, { T: tier[2], S: tier[3] }), el('div', 't', el('h1', 'm', a), el('div', 'sub', b)), el('div', 'flip', icon('sq', 'prev', 3, '#f0eee6', go(-1), 'Previous page'), icon('sq', 'next', 3, '#f0eee6', go(1), 'Next page'))),
      el('div', 'page', ...body), note(end ? 'on' : D ? 'ok' : '', join(pages[p][0], p + 1 + ' of ' + pages.length, D ? 'Tokenling: ' + tier[1].toLowerCase() : '', end && p !== 5 ? 'focus ' + clock() : '')));
    if (f || fl) { const t = [...document.querySelectorAll('button')].find((x) => (fl ? x.getAttribute('aria-label') === fl : x.textContent === f)); if (t) t.focus({ focusVisible: false }); }
  };
  setInterval(() => { if (!end) return; if (Date.now() >= end) { phase = phase === 'work' ? 'break' : 'work'; left = phase === 'work' ? 25 * 60 : 5 * 60; end = Date.now() + left * 1000; const c = document.getElementById('card'); c.classList.add('ring'); setTimeout(() => c.classList.remove('ring'), 3200); } draw(); }, 1000);
  const takeUsage = (d) => { if (!d) return; if (d.reading) { wait = d.reading.total ? `Reading your chats ${d.reading.done} of ${d.reading.total}` : wait; if (D) return; } else if (d.error) wait = d.error; else { D = d; by = Object.fromEntries(d.days.map((x) => [x.date, x])); } draw(); };
  window.live.onUsage(takeUsage); document.fonts.ready.then(() => { draw(); return window.live.usage(); }).then(takeUsage);
}
