'use strict';
// The pipeline: every job is a bot that walks from Heard to Done. It shows the flow, not the details of each task.
if (CARD === 'pipe') {
  const LANES = [['heard', 'Heard'], ['planned', 'Planned'], ['working', 'Working'], ['qa', 'QA'], ['waiting', 'Your yes'], ['done', 'Done']], ROWS = 3, WIDE = 100 / 6, TALL = 62;
  const COLOR = { busy: null, waiting: { c: '#f0eee6', d: '#cfcdbf', w: '#d97757' }, done: { c: '#8a432b', d: '#5d3324' }, stopped: { c: '#6e6c64', d: '#4a4842', b: '#4a4842', r: '#4a4842' } };
  const h = el('h1', 'm'), sub = el('div', 'sub'), track = el('div', 'track', el('div', 'belt')), lanes = el('div', 'lanes', ...LANES.map((l) => el('div', '', l[1]))), foot = el('div'), bots = new Map(); let L = [], pick = '';
  box.replaceChildren(el('div', 'top', sprite('bot', 7), el('div', 't', h, sub)), track, lanes, foot);
  const draw = () => {
    const rows = {}, n = (s) => L.filter((b) => b.state === s).length, busy = n('busy'), yes = n('waiting'), off = n('stopped'), names = [...new Set(L.map((b) => b.project).filter(Boolean))]; track.querySelectorAll('.more').forEach((x) => x.remove());
    for (const [id, e] of bots) if (!L.some((b) => b.id === id)) { e.remove(); bots.delete(id); }
    for (const b of L) {
      const i = LANES.findIndex((l) => l[0] === b.lane), row = rows[b.lane] = (rows[b.lane] || 0) + 1; let e = bots.get(b.id);
      if (!e) { e = el('button', 'bot'); e.style.left = -TALL + 'px'; e.onclick = () => { if (e.dataset.s === 'waiting') window.live.openYes(); pick = pick === b.id ? '' : b.id; draw(); }; bots.set(b.id, e); track.append(e); void e.offsetWidth; } // walks in from the left
      if (e.dataset.s !== b.state) { e.dataset.s = b.state; e.replaceChildren(sprite('bot', 4, null, COLOR[b.state] || {})); } e.className = 'bot ' + b.state + (pick === b.id ? ' pick' : ''); e.title = b.project; e.setAttribute('aria-label', b.project + ', ' + LANES[i][1]);
      e.hidden = row > ROWS; e.style.left = `calc(${(i + 0.5) * WIDE}% - 30px)`; /* above its own stage, however wide the card is */ e.style.bottom = 15 + (Math.min(row, ROWS) - 1) * TALL + 'px';
    }
    LANES.forEach(([k], i) => { lanes.children[i].className = rows[k] ? 'has' + (k === 'waiting' ? ' you' : '') : ''; if (rows[k] > ROWS) { const m = el('div', 'more', '+' + (rows[k] - ROWS)); m.style.left = i * WIDE + '%'; track.append(m); } });
    const most = Math.max(1, ...Object.values(rows)); track.style.height = 15 + Math.min(most, ROWS) * TALL + (most > ROWS ? 34 : 14) + 'px'; track.classList.toggle('on', busy > 0);
    h.textContent = busy ? busy + ' on the move' : yes ? 'Waiting for you' : L.length ? (off ? 'Stopped' : 'All done') : 'Nothing running'; sub.textContent = names.join(', ') || 'Tell Claude what to work on';
    const p = L.find((b) => b.id === pick), f = note(busy ? 'on' : yes ? 'ok' : '', p ? join(p.project, p.step) : join(yes ? yes + (yes === 1 ? ' needs' : ' need') + ' your yes' : '', off ? off + ' stopped' : '') || (L.length ? 'Nothing is sent without your yes' : 'Work shows up here'));
    if (p && p.job && p.state === 'busy') f.lastChild.before(btn('Stop it', 'tiny', () => { window.live.stopTask(p.id); pick = ''; }));
    if (p && p.job && p.state === 'stopped' && p.cut) f.lastChild.before(btn('Carry on', 'tiny', () => { window.live.carryOn(p.id); pick = ''; })); foot.replaceChildren(f); fit(); setTimeout(fit, 600);
  };
  const t4 = (d) => { S = d; const k = JSON.stringify(d.pipe || []); if (k !== shown) { shown = k; L = d.pipe || []; draw(); } }; window.live.onData(t4); document.fonts.ready.then(() => window.live.get()).then(t4);
}
