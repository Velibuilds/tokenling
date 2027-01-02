'use strict';
const CARD = new URLSearchParams(location.search).get('card') || 'yes', box = document.getElementById('in');
const NAMES = { heard: 'Heard', planned: 'Planned', working: 'Working', qa: 'QA', waiting: 'Your yes', done: 'Done' };
let S, at = 0, showing = '', mine = '', held = 0, editing = null, draft = '', picked = '', flash = '', more = '', moreText = '', busy = false, tick = 0, lastH = 0, shown = '';
const calm = matchMedia('(prefers-reduced-motion:reduce)').matches;
const el = (t, c, ...kids) => { const e = document.createElement(t); if (c) e.className = c; kids.forEach((k) => k != null && k !== '' && e.append(k)); if (/^(H1|H2|P|B|SMALL)$/.test(e.tagName) || c === 'sub') e.dir = 'auto'; return e; };
const btn = (label, c, fn, name) => { const b = el('button', c, label); b.onclick = fn; b.disabled = busy; if (name) b.setAttribute('aria-label', name); return b; };
const ago = (d) => { const m = Math.round((Date.now() - Date.parse(d)) / 6e4); return !Number.isFinite(m) ? '' : m < 1 ? 'just now' : m < 60 ? m + ' min ago' : m < 1440 ? Math.floor(m / 60) + ' h ago' : Math.floor(m / 1440) + ' d ago'; };
const arr = (x) => (Array.isArray(x) ? x : []);
const join = (...a) => a.filter(Boolean).join(' · ');
const head = (s, a, b, extra) => el('div', 'top', sprite(s, 7), el('div', 't', a, b), extra);
const note = (dot, text) => el('div', 'status', el('i', 'dot ' + dot), el('span', '', text), CARD !== 'claude' && window.live.closeMe ? btn('Close', 'tiny', () => { whyEnd(); window.live.closeMe(); }) : null);
const demoNote = () => (S.demo ? 'Demo, made-up work' : '');

// Your approvals first, then agents in Orca that need you.
const items = (s) => [...s.approvals, ...(s.needs || []).map((n) => { const p = n.text.trim().split(/\n\s*\n/).pop(); return { ...n, orca: true, detail: p || 'It is waiting for you', more: n.text.trim() !== p ? n.text : '', kind: n.stuck ? 'Needs you in Orca' : 'Asked you something' }; })];
// The item on show was swapped for another: its answer buttons rest a moment, so a press meant for the old one can't land on the new one.
const free = () => { clearTimeout(held); held = 0; }, hold = () => { free(); held = setTimeout(() => { held = 0; render(); }, 700); };
// After a No to a job or an idea: a line that asks why, and goes away by itself. What you pick is only kept and shown.
const WHYS = ['Not needed', 'Looks wrong', 'Doesn’t work'], keepMe = (on) => { if (parent !== window) parent.postMessage({ why: on }, '*'); }; // in the one window this card would go with its last question
let whyNo = null;
const whyEnd = () => { if (!whyNo) return; clearTimeout(whyNo.timer); whyNo = null; keepMe(false); render(); };
const whyRun = () => { const w = whyNo; if (!w) return; clearTimeout(w.timer); w.timer = setTimeout(() => { const i = document.activeElement; if (w.text.trim() && i && i.id === 'why') whyRun(); else whyEnd(); }, 20000); };
async function whySay(text) {
  const w = whyNo; text = text.trim(); if (!w || w.busy || !text) return; w.busy = true; clearTimeout(w.timer); render();
  let r; try { r = await window.live.reason(w.id, text); } catch (e) { r = { ok: false, error: e.message }; } if (w !== whyNo) return; w.busy = false;
  if (r && r.ok) { flash = 'Reason saved'; setTimeout(() => { flash = ''; render(); }, 5000); whyEnd(); } else { w.error = (r && r.error) || 'That didn’t work'; whyRun(); render(); }
}
function whyLine() {
  const w = whyNo; if (!w) return null; const i = el('input'), b = (t, fn) => { const x = btn(t, '', fn); x.type = 'button'; x.disabled = busy || w.busy; return x; };
  i.id = 'why'; i.dir = 'auto'; i.maxLength = 2000; i.enterKeyHint = 'send'; i.autocomplete = 'off'; i.value = w.text; i.placeholder = 'Or type it and press Enter'; i.setAttribute('aria-label', 'Why you said no'); i.oninput = () => { w.text = i.value; whyRun(); }; i.onfocus = whyRun;
  i.onkeydown = (e) => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); whySay(i.value); } else if (e.key === 'Escape') whyEnd(); };
  const l = el('div', 'why', el('p', '', 'Want to say why?'), el('div', 'row', ...WHYS.map((t) => b(t, () => whySay(t))), b('Not now', whyEnd)), i, w.error ? el('p', 'bad', w.error) : null); l.setAttribute('role', 'group'); l.setAttribute('aria-label', 'Why you said no to: ' + w.title); return l;
}
async function reply(id, choice, note, orca) {
  if (busy) return; whyEnd(); const a = items(S).find((x) => x.id === id), ask = choice === 'no' && !orca && !!window.live.reason && !!a && (a.kind === 'Code' || !!a.idea); if (ask) keepMe(true); busy = true; mine = id; render();
  let r; try { r = await (orca ? window.live.orcaReply(id, note) : window.live.answer(id, choice, note, choice === 'approve' && a ? a.updated : '')); } catch (e) { r = { ok: false, error: e.message }; } busy = false;
  if (ask && r.ok) { whyNo = { id, title: a.title, text: '' }; whyRun(); } else if (ask) keepMe(false);
  if (r.ok) { editing = null; draft = ''; flash = S.demo ? 'Demo answer saved, nothing real happened' : 'Answer saved'; } else { flash = r.error; mine = ''; if (showing && showing !== id) hold(); } // someone else was first
  setTimeout(() => { flash = ''; render(); }, 5000); S = await window.live.get(); render();
}
// Agents we started, plus every Claude Code chat that is busy on this computer.
const busyNow = (s) => [...(s.hearing || []).filter((h) => h.agent).map((h) => ({ title: h.title, step: h.step, project: h.project, updated: new Date().toISOString() })), ...s.tasks.filter((t) => t.stage === 'working' || t.stage === 'qa' || (t.runner && t.stage === 'planned')), ...(s.chats || []).filter((c) => c.state === 'working').map((c) => ({ title: c.title, step: c.step, project: c.project, agent: c.orca ? 'Orca' : 'your chat', model: c.orca ? '' : 'Claude Code', updated: new Date(c.at).toISOString() }))];
const photos = {}, photo = (id) => { const i = el('img', 'photo'); i.alt = 'How it looks now'; i.onload = () => fit(); if (photos[id]) i.src = photos[id]; else window.live.picture(id).then((d) => { if (typeof d === 'string' && d.startsWith('data:image/')) i.src = photos[id] = d; else i.remove(); }, () => i.remove()); return i; };
// The pictures of a post, one at a time, with where it goes. What you approve is what you see here.
const shots = {}, shotAt = {}, shotOf = (a, i) => { const k = [a.id, a.updated, i].join(), p = el('img', 'shot'); p.alt = `Picture ${i + 1} of ${a.pictures.length}`; const put = (d) => { if (d) p.src = d; else p.replaceWith(el('p', '', 'This picture can’t be shown')); fit(); }; p.onload = () => fit(); if (shots[k]) p.src = shots[k]; else window.live.contentPicture(a.id.replace(/^content-/, ''), i + 1).then((d) => put(typeof d === 'string' && d.startsWith('data:image/') ? (shots[k] = d) : ''), () => put('')); return p; };
const post = (a) => { const n = window.live.contentPicture ? arr(a.pictures).length : 0, i = Math.min(shotAt[a.id] || 0, n - 1), go = (by, name) => { const b = btn(sprite(by > 0 ? 'next' : 'prev', 3, '#f0eee6'), 'sq', () => { shotAt[a.id] = (i + by + n) % n; render(); document.querySelector(`.shots [aria-label="${name}"]`).focus(); }, name); return b; }; if (i >= 0) for (const k of [i + 1]) if (k < n && !shots[[a.id, a.updated, k].join()]) window.live.contentPicture(a.id.replace(/^content-/, ''), k + 1).then((d) => { if (typeof d === 'string' && d.startsWith('data:image/')) shots[[a.id, a.updated, k].join()] = d; }, () => {}); return [a.place ? el('p', 'goes', a.place) : null, n > 0 ? el('div', 'shots', n > 1 ? go(-1, 'Picture before') : null, el('div', 'frame', shotOf(a, i), n > 1 ? el('small', '', `${i + 1} of ${n}`) : null), n > 1 ? go(1, 'Next picture') : null) : null]; };
const views = {
  yes() {
    const l = items(S), n = l.length, p = place(l, showing, at), a = l[p.at]; if (!a) free(); else if (p.gone && showing !== mine) hold();
    at = p.at; showing = p.id; if (!l.some((x) => x.id === mine)) mine = '';
    if (!a) return [head('calm', el('h1', '', 'All clear,'), el('h1', '', 'nothing to sign')), document.documentElement.classList.contains('web') ? null : el('div', 'row', btn('Open folder', '', () => window.live.openFolder()), btn(S.demo ? 'Leave demo' : 'See demo', 'hot', () => { flash = ''; window.live.demo(!S.demo); })), whyLine(), note('', flash || demoNote() || 'Your yes will be asked for here')];
    const out = [head('letter', el('h1', '', n === 1 ? 'One thing' : (['', '', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine'][n] || n) + ' things'), el('h1', '', n === 1 ? 'needs your yes' : 'need your yes')),
      el('div', 'field', el('h2', '', a.title), editing === a.id ? null : more === a.id ? el('pre', 'nodrag', moreText) : el('p', '', a.detail || ''), a.picture && more === a.id && editing !== a.id ? photo(a.id) : null), ...post(a), /^content-/.test(a.id) && / (reel|video)$/i.test(a.kind) && document.documentElement.classList.contains('web') ? el('p', 'goes', 'Watch it on your computer first') : null];
    if (editing === a.id) {
      const t = el('textarea', ''); t.id = 'note'; t.dir = 'auto'; t.value = draft; t.placeholder = a.orca || a.ask ? 'Your answer' : 'What should change?'; t.setAttribute('aria-label', t.placeholder); t.oninput = () => { draft = t.value; };
      t.onkeydown = (e) => { if (e.key === 'Escape') { editing = null; render(); } };
      // A question about which project: pick it, and add words only if you want to.
      const names = a.ask && !a.project ? arr(S.names) : [], s = names.length ? el('select', 'which') : null; if (s) { s.id = 'which'; s.setAttribute('aria-label', 'Which project?'); s.append(new Option('Which project?', ''), ...names.map((x) => new Option(x, x))); s.value = names.includes(picked) ? picked : ''; s.onchange = () => { picked = s.value; }; t.placeholder = 'Anything to add?'; t.setAttribute('aria-label', t.placeholder); }
      const send = () => { const p = s && s.value; reply(a.id, 'change', [p, draft.trim()].filter(Boolean).join('\n'), a.orca); };
      out.push(s, t, el('div', 'row', btn(a.orca || a.ask ? 'Send' : 'Send change', 'hot', send), btn('Cancel', '', () => { editing = null; draft = ''; render(); })));
    } else {
      const write = () => { editing = a.id; draft = ''; picked = ''; render(); (document.getElementById('which') || document.getElementById('note')).focus(); }, r = a.orca ? el('div', 'row', a.stuck || a.asleep ? null : btn('Answer', 'hot', write), window.live.orcaShow ? btn('Open in Orca', a.stuck || a.asleep ? 'hot' : '', () => window.live.orcaShow(a.id)) : null, btn('Later', '', () => { mine = a.id; window.live.orcaLater(a.id); })) : el('div', 'row', a.ask && !a.project ? null : arr(a.needs).length ? null : btn(a.ask ? 'Start it' : a.yes || 'Approve', 'hot', () => reply(a.id, 'approve', '')), btn(a.ask && !a.project && arr(S.names).length ? 'Pick the project' : a.ask ? 'Answer' : 'Change it', (a.ask && !a.project) || arr(a.needs).length ? 'hot' : '', write), btn('No', '', () => reply(a.id, 'no', '')));
      if (a.more) out.push(el('div', 'row', a.pdf && window.live.openPaper ? btn('See PDF', '', () => window.live.openPaper(a.id)) : null, a.pdf && a.email && window.live.openPaper ? btn('See email', '', () => window.live.openPaper(a.id, 'email')) : null, btn(more === a.id ? 'Close details' : a.email ? 'Details' : 'Read the details', '', () => { more = more === a.id ? '' : a.id; moreText = a.more; render(); })));
      if (held) r.querySelectorAll('button').forEach((b) => { b.disabled = true; });
      if (n > 1) r.append(btn(sprite('next', 3, '#f0eee6'), 'sq', () => { free(); ({ at, id: showing } = after(items(S), showing, at)); render(); }, 'Next one')); out.push(r);
    }
    out.push(whyLine(), note(a.urgent ? 'on' : 'ok', flash || join(n > 1 ? `${at + 1} of ${n}` : '', a.project, a.kind, a.urgent ? 'urgent' : '', S.demo ? 'demo' : ''))); return out;
  },
  work() {
    const w = busyNow(S), eq = el('div', 'eq'); for (let i = 0; i < 8; i++) eq.append(el('i'));
    const f = w[0], out = [head('bot', el('h1', 'm', f ? f.title : 'Nobody working'), el('div', 'sub', f ? f.step || '' : 'Agents show up here'), eq)];
    if (f) out[0].querySelector('.t').append(el('div', 'sub', join(f.project, f.agent, f.model)));
    const web = document.documentElement.classList.contains('web'), many = web ? 8 : 2; // the phone has its own board
    if (!web) out.push(el('div', 'line', ...S.stages.map((k) => { const n = S.tasks.filter((t) => t.stage === k).length, b = el('div', 'bar'); for (let i = 0; i < 4; i++) b.append(el('i')); return el('div', 'st' + (n ? ' has' : ''), b, el('b', '', String(n)), el('span', '', NAMES[k])); })));
    if (f && f.runner) out.push(el('div', 'row', btn('Stop this one', '', () => window.live.stopTask(f.id)))); const cut = !f && S.tasks.find((t) => t.stage === 'stopped' && Date.now() - Date.parse(t.updated) < 864e5); if (cut) out.push(el('div', 'field', el('h2', '', cut.title), el('p', '', cut.step)));
    if (w.length > 1) out.push(el('div', 'list', ...w.slice(1, many).map((t) => el('div', 'li one', el('b', '', t.title), el('small', '', join(t.project, t.agent))))));
    out.push(note(w.length ? 'on' : '', join(!w.length ? 'Waiting for work' : w.length === 1 ? '1 agent working' : w.length + ' agents working', w.length > many ? w.length - many + ' not shown' : '', f && ago(f.updated), S.demo ? 'demo' : ''))); return out;
  },
  notes() {
    const W = { active: 'in force', trial: 'trying first', next: 'next to try' }, d = S.decisions.filter((x) => x.status !== 'replaced');
    const jobs = S.health.map((j) => [j.ok, join(j.name + (j.ok ? ' ran' : ' needs a look'), !j.ok && j.note ? j.note : ago(j.last))]); if (S.bad.length) jobs.unshift([false, 'Can’t read: ' + S.bad.join(', ')]); jobs.sort((x, y) => x[0] - y[0]);
    const out = [head('book', el('h1', 'm', d.length ? 'What we decided' : 'No decisions yet'), el('div', 'sub', d.length > 2 ? 'Latest 2 of ' + d.length : d.length ? 'Newest first' : 'They land here after a meeting'))];
    if (d.length) out.push(el('div', 'list', ...d.slice(0, 2).map((x) => el('div', 'li one', el('b', '', x.text), el('small', '', W[x.status] || x.status)))));
    const bad = jobs.filter((j) => !j[0]); out.push(note(!jobs.length ? '' : bad.length ? 'on' : 'ok', !jobs.length ? 'No jobs have reported yet' : bad.length ? join(bad[0][1], bad.length > 1 ? '+' + (bad.length - 1) + ' more' : '') : jobs.length + ' jobs running fine')); return out;
  },
};
function bars() { const on = S && busyNow(S).length > 0; document.querySelectorAll('.eq i').forEach((b, i) => { const h = [30, 50, 40, 60, 30, 50, 20, 40][i]; b.style.height = (on ? Math.max(10, Math.round((h * (calm ? 1 : Math.abs(Math.sin(tick * 0.35 + i * 1.7)))) / 10) * 10) : 10) + 'px'; }); }
function render() {
  if (!S) return; if (editing && !items(S).some((a) => a.id === editing)) { editing = null; draft = ''; }
  const n = document.activeElement, sel = n && ['note', 'why'].includes(n.id) ? [n.id, n.selectionStart, n.selectionEnd] : null;
  const pre = box.querySelector('pre'), sc = pre ? pre.scrollTop : 0; box.replaceChildren(...views[CARD]().filter(Boolean)); if (sc && box.querySelector('pre')) box.querySelector('pre').scrollTop = sc; bars(); const m = sel && document.getElementById(sel[0]); if (m) { m.focus(); m.setSelectionRange(sel[1], sel[2]); }
  fit();
}
const take = (d) => { S = d; const k = JSON.stringify({ ...d, at: 0 }); const w = document.activeElement; if (k !== shown && !(w && w.id === 'which' && items(S).some((x) => x.id === editing))) { shown = k; render(); } }; // an open list stays open
function fit() { const h = document.getElementById('card').offsetHeight + 10; if (h !== lastH) { lastH = h; window.live.height(h); } }
if (document.documentElement.classList.contains('web')) new ResizeObserver(() => fit()).observe(document.getElementById('card')); // turning the phone, or letters that load late
if (views[CARD]) {
  window.live.onData(take); document.fonts.ready.then(() => window.live.get()).then(take);
  if (CARD === 'work') setInterval(() => { tick++; bars(); }, 100); setInterval(() => { if (!editing) render(); }, 30000);
}
