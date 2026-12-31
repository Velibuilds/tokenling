'use strict';
// The channels: a Claude for each part of your work. Read what was said there, and talk to it yourself.
if (CARD === 'chan') {
  let L = [], id = '', key = '', D = null; const web = document.documentElement.classList.contains('web'), tabs = el('div', 'chans'), said = el('div', 'nodrag said2'), field = el('div', 'field', said), input = el('input'), foot = el('div'), row = el('div', 'row'), h = el('h1', 'm'), sub = el('div', 'sub'); said.tabIndex = 0;
  input.maxLength = 4000; input.dir = 'auto'; const send = async () => { const q = input.value.trim(), c = now(); if (!q || !c) return; const r = await window.live.ask(q, false, c.id); if (r === true || (r && r.ok)) { input.value = ''; input.blur(); } }; input.onkeydown = (e) => { if (e.key === 'Enter') send(); if (e.key === 'Escape') input.blur(); };
  const now = () => L.find((c) => c.id === id) || L[0], line = (c, t) => { const p = el('p', c, t); p.dir = 'auto'; return p; };
  show(el('div', 'top', sprite('bubble', 7), el('div', 't', h, sub)), tabs, field, el('div', 'askrow', input, btn('Ask', 'hot', send)), row, foot);
  const draw = () => {
    const c = now(); tabs.hidden = L.length < 2; for (const x of [field, input.parentNode]) x.hidden = !c;
    if (!c) { h.textContent = 'No channels yet'; sub.textContent = 'Ask Claude to make one, for a client or a project'; foot.replaceChildren(note('', 'Each one keeps its own notes')); return fit(); }
    h.textContent = c.name; const jobs = D ? D.tasks.filter((t) => (D.owners || {})[t.project] === c.id && ['heard', 'planned', 'working', 'qa'].includes(t.stage)).length : 0; sub.textContent = join(c.busy ? 'Thinking' : 'Ready', jobs ? jobs + (jobs === 1 ? ' job running' : ' jobs running') : '', c.yes ? c.yes + (c.yes === 1 ? ' needs' : ' need') + ' your yes' : '');
    tabs.replaceChildren(...L.map((x) => { const b = btn('', x === c ? 'pick' : '', () => { id = x.id; key = ''; draw(); }, x.name); b.setAttribute('aria-pressed', String(x === c)); b.append(el('i', 'dot ' + (x.busy ? 'on' : x.yes ? 'ok' : '')), el('span', '', x.name)); return b; }));
    input.placeholder = 'Ask ' + c.name; input.setAttribute('aria-label', 'Ask ' + c.name); const k = JSON.stringify([c.id, c.said, c.busy, c.steps, c.error, c.q]);
    if (k !== key) { key = k; said.replaceChildren(...(c.said.length || c.busy ? [] : [line('', 'Nothing said here yet.')]), ...c.said.flatMap((m) => [m.from ? line('by', 'Passed on by Claude') : null, line('you', m.q), line('', m.text)]).filter(Boolean), ...(c.busy ? [line('you', c.q), line('', c.steps.map((s) => '> ' + s).join('\n'))] : c.error && !(c.said.length && c.said[c.said.length - 1].bad) ? [line('you', c.q), line('', c.error)] : [])); said.scrollTop = said.scrollHeight; }
    row.replaceChildren(...[c.busy ? btn('Stop', '', () => window.live.askStop(c.id)) : null, c.said.length && !c.busy ? btn('New chat', '', () => window.live.askClear(c.id)) : null, window.live.openDocs ? btn('Documents', '', () => window.live.openDocs(c.id)) : null].filter(Boolean)); row.hidden = !row.children.length;
    foot.replaceChildren(note(c.busy ? 'on' : c.yes ? 'ok' : '', c.next ? c.next + ' more waiting' : web ? 'Your PC does the work' : 'It keeps its own notes')); fit();
  };
  const list = (l) => { L = l.slice(1); draw(); }, go = (x) => { if (x) { id = x; key = ''; draw(); } };
  window.live.onChannels(list); window.live.onChannel(go); window.live.onData((d) => { D = d; draw(); }); document.fonts.ready.then(() => window.live.channels()).then((o) => { list(o.list); go(o.open); });
}

if (CARD === 'clients') {
  // Everyone you work for: how far each project is, what comes next and what is still to be paid. A row opens its folder.
  let k = '', at = 0, L = [], err = ''; const N = 4, web = document.documentElement.classList.contains('web');
  const row = (c) => { const e = el(web ? 'div' : 'button', c.need ? 'need' : '', el('b', '', c.client), el('small', 'st8', c.stage), el('small', '', join(c.project, c.next)), el('small', 'money', c.open.length ? c.open.join(' + ') + ' open' : '')); if (!web) { e.onclick = () => window.live.openClient(c.client, c.project); e.setAttribute('aria-label', `Open the folder of ${c.client}${c.project ? ', ' + c.project : ''}`); } return e; };
  const paint = () => { if (at >= L.length) at = 0; const n = new Set(L.map((c) => c.business + c.client)).size, w = L.filter((c) => c.need).length, part = web ? L : L.slice(at, at + N);
    show(el('div', 'top', sprite('files', 7), el('div', 't', el('h1', 'm', n ? n + (n === 1 ? ' client' : ' clients') : 'No clients yet'), el('div', 'sub', w ? w + (w === 1 ? ' needs' : ' need') + ' you' : n ? 'Nothing waits for you' : 'They show up with the first document')), !web && L.length > N ? btn(sprite('next', 3, '#f0eee6'), 'sq', () => { at += N; paint(); }, 'Next ones') : null), part.length ? el('div', 'people', ...part.map(row)) : null, note(err ? 'on' : w ? 'ok' : '', err || (!web && L.length > N ? `${at + 1} to ${Math.min(at + N, L.length)} of ${L.length}` : 'All on this computer'))); fit(); };
  const got = (d) => { const c = d.clients || { list: [] }, x = JSON.stringify(c); if (x === k) return; k = x; L = c.list; err = c.error || ''; paint(); }; window.live.onData(got); document.fonts.ready.then(() => window.live.get()).then(got);
}
