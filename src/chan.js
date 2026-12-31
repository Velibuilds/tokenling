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
    if (k !== key) { key = k; said.replaceChildren(...(c.said.length || c.busy ? [] : [line('', 'Nothing said here yet.')]), ...c.said.flatMap((m) => [m.from ? line('by', 'Passed on by Claude') : null, line('you', m.q), line('', m.text)]).filter(Boolean), ...(c.busy ? [line('you', c.q), line('', c.steps.map((s) => '> ' + s).join('\n'))] : c.error ? [line('you', c.q), line('', c.error)] : [])); said.scrollTop = said.scrollHeight; }
    row.replaceChildren(...[c.busy ? btn('Stop', '', () => window.live.askStop(c.id)) : null, c.said.length && !c.busy ? btn('New chat', '', () => window.live.askClear(c.id)) : null, window.live.openDocs ? btn('Documents', '', () => window.live.openDocs(c.id)) : null].filter(Boolean)); row.hidden = !row.children.length;
    foot.replaceChildren(note(c.busy ? 'on' : c.yes ? 'ok' : '', c.next ? c.next + ' more waiting' : web ? 'Your PC does the work' : 'It keeps its own notes')); fit();
  };
  const list = (l) => { L = l.slice(1); draw(); }, go = (x) => { if (x) { id = x; key = ''; draw(); } };
  window.live.onChannels(list); window.live.onChannel(go); window.live.onData((d) => { D = d; draw(); }); document.fonts.ready.then(() => window.live.channels()).then((o) => { list(o.list); go(o.open); });
}
