'use strict';
// One window with everything in it: the chat with the main Claude, the channels, projects and sessions, and the real widgets beside it.
const $ = (s) => document.querySelector(s), arr = (x) => (Array.isArray(x) ? x : []), BUSY = ['heard', 'planned', 'working', 'qa'];
const el = (t, c, ...kids) => { const e = document.createElement(t); if (c) e.className = c; e.append(...kids.filter((k) => k != null && k !== '' && k !== false)); return e; };
const PATHS = { stack: 'M12 3 3 8l9 5 9-5zM3 12.5l9 5 9-5M3 16.5l9 5 9-5', tasks: 'M4 6l1.5 1.5L8 5M4 12l1.5 1.5L8 11M4 18h3M11 6h9M11 12h9M11 18h9', file: 'M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6', plus: 'M12 5v14M5 12h14', hash: 'M9 4 7 20M17 4l-2 16M4 9h16M4 15h16', folder: 'M3 6h6l2 2h10v11H3z', code: 'M8 7l-5 5 5 5M16 7l5 5-5 5', bars: 'M4 5h16v14H4zM9 5v14', find: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13M15.5 15.5 20 20', back: 'M15 5l-7 7 7 7', next: 'M9 5l7 7-7 7', down: 'M6 9l6 6 6-6', phone: 'M7 3h10v18H7zM11 18h2', gear: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0', stop: 'M7 7h10v10H7z', wave: 'M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4', check: 'M5 12l5 5 9-10' };
const icon = (n) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), p = document.createElementNS('http://www.w3.org/2000/svg', 'path'); s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('aria-hidden', 'true'); p.setAttribute('d', PATHS[n]); s.append(p); return s; };
const q = $('#q'), view = $('#view'), root = document.documentElement; root.classList.add(/Mac/.test(navigator.platform) ? 'mac' : 'win');
let S = null, L = [], M = {}, W = { list: [], all: {} }, at = { t: 'chat', id: 'claude' }, past = [], ahead = [], said = {}, sent = {}, drafts = {}, more = {}, making = false, drawn = '', sideK = '', told = 0;
for (const [id, n] of [['fold', 'bars'], ['unfold', 'bars'], ['seek', 'find'], ['back', 'back'], ['next', 'next'], ['phone', 'phone'], ['menu', 'gear'], ['panel', 'tasks'], ['plus', 'plus'], ['stop', 'stop'], ['call', 'wave']]) $('#' + id).append(icon(n));
$('#mark').append(sprite('bubble', 2));
const tell = (t, bad) => { const p = $('#told'); p.textContent = t || ''; p.classList.toggle('bad', !!bad); clearTimeout(told); if (t) told = setTimeout(() => { p.textContent = ''; status(); }, 6000); };
const work = async (p, good) => { let r; try { r = await p; } catch (e) { r = { ok: false, error: e.message }; } const ok = r !== false && !(r && r.ok === false); tell(ok ? good : (r && r.error) || 'That didn’t work', !ok); return ok; };
const chan = (id) => L.find((c) => c.id === id), same = (a, b) => a.t === b.t && a.id === b.id, key = () => at.t + ':' + (at.id || '');

// ---- going somewhere, and back again
function go(to, how) { if (same(to, at) && !how) return q.focus(); drafts[key()] = q.value; if (!how) { past.push(at); ahead = []; } at = to; q.value = drafts[key()] || ''; tell(''); drawn = ''; size(); if (at.t === 'chat') { const c = chan(at.id); if (c && c.fresh) window.live.seenChannel(at.id); load(at.id); } draw(); side(); if (!$('#say').hidden) q.focus(); }
$('#back').onclick = () => { if (past.length) { ahead.push(at); go(past.pop(), true); } }; $('#next').onclick = () => { if (ahead.length) { past.push(at); go(ahead.pop(), true); } };

// ---- everything that is a session: asked you something, being built, or busy somewhere else
const sessions = () => !S ? [] : [...arr(S.needs).map((n) => ({ id: n.id, title: n.title, ask: true, kind: 'need', x: n })), ...arr(S.tasks).filter((t) => BUSY.includes(t.stage) || t.stage === 'waiting' || t.cut).map((t) => ({ id: t.id, title: t.title, ask: t.stage === 'waiting', busy: BUSY.includes(t.stage), kind: 'task', x: t })), ...arr(S.chats).filter((c) => c.state === 'working').map((c) => ({ id: c.id, title: c.title, busy: true, kind: 'chat', x: c }))];
function side() {
  const f = $('#find').hidden ? '' : $('#find').value.trim().toLowerCase(), hit = (s) => !f || String(s).toLowerCase().includes(f), ses = sessions(), names = S ? arr(S.names) : [];
  const k = JSON.stringify([at, f, more, making, names, ses.map((s) => [s.id, s.title, s.ask, s.busy]), L.map((c) => [c.id, c.name, c.busy, c.yes, c.fresh]), past.length, ahead.length]); if (k === sideK) return; if (making && document.activeElement && document.activeElement.id === 'newchan' && sideK) return; sideK = k;
  $('#back').disabled = !past.length; $('#next').disabled = !ahead.length;
  const it = (ic, name, to, dot, sub, quiet) => { const b = el('button', 'it' + (quiet ? ' quiet' : ''), icon(ic), el('span', '', name, sub ? el('small', '', sub) : null), dot ? (typeof dot === 'number' ? el('em', '', String(dot)) : el('i', dot)) : null); b.type = 'button'; b.title = name; if (same(to, at)) b.setAttribute('aria-current', 'page'); b.onclick = () => go(to); return b; };
  const part = (id, l, row) => { const all = more[id] || f, x = el('button', 'it more', all ? 'Show less' : 'Show all'); x.type = 'button'; x.onclick = () => { more[id] = !more[id]; side(); }; return [...(all ? l : l.slice(0, 5)).map(row), l.length > 5 && !f ? x : null]; };
  const main = L[0] || { id: 'claude' }, out = [hit('Everything') && it('stack', 'Everything', { t: 'chat', id: main.id }, main.busy ? 'busy' : ''), hit('Tasks') && it('tasks', 'Tasks', { t: 'board' }), hit('Documents') && it('file', 'Documents', { t: 'docs' })];
  const add = el('button', 'it quiet', icon('plus'), el('span', '', 'New channel')); add.type = 'button'; add.onclick = () => { making = true; sideK = ''; side(); $('#newchan').focus(); };
  let form = null; if (making) { const i = el('input'); i.id = 'newchan'; i.maxLength = 40; i.dir = 'auto'; i.placeholder = 'Name of the channel'; i.setAttribute('aria-label', i.placeholder); form = el('form', '', i); const shut = () => { making = false; sideK = ''; i.blur(); side(); }; form.onsubmit = async (e) => { e.preventDefault(); const r = await window.live.newChannel(i.value); if (r && r.ok) { shut(); go({ t: 'chat', id: r.id }); } else tell((r && r.error) || 'That didn’t work', true); }; i.onkeydown = (e) => { if (e.key === 'Escape') shut(); }; i.onblur = () => { if (!i.value.trim()) setTimeout(() => { if (making) shut(); }, 0); }; }
  out.push(el('h2', '', 'Channels'), form, !making && !f && add, ...part('chan', L.slice(1).filter((c) => hit(c.name)), (c) => it('hash', c.name, { t: 'chat', id: c.id }, c.yes || (c.busy ? 'busy' : c.fresh ? 'new' : ''))));
  const pr = names.filter(hit); if (pr.length) out.push(el('h2', '', 'Projects'), ...part('proj', pr, (n) => it('folder', n, { t: 'project', id: n })));
  const se = ses.filter((s) => hit(s.title)); if (se.length) out.push(el('h2', '', 'Sessions'), ...part('ses', se, (s) => it('code', s.title, { t: 'session', id: s.id }, s.ask ? 'new' : s.busy ? 'busy' : '', s.ask ? 'Needs input' : '', true)));
  const y = $('#side').scrollTop; $('#side').replaceChildren(...out.filter(Boolean)); $('#side').scrollTop = y;
}

// ---- the middle
async function load(id) { try { said[id] = await window.live.said(id); } catch { said[id] = said[id] || []; } if (at.t === 'chat' && at.id === id) draw(); }
const day = (t) => { const d = new Date(t); return d.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short' }) + ' at ' + d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' }); };
const bub = (c, t) => { const b = el('div', 'b ' + c, t); b.dir = 'auto'; return b; };
function chat() {
  const c = chan(at.id) || { id: at.id, name: 'Everything', said: [], steps: [] }, l = said[c.id] || arr(c.said), out = []; let was = 0;
  for (const m of l) { if (m.at - was > 36e5) out.push(el('p', 'when', day(m.at))); was = m.at; if (m.from) out.push(el('p', 'by', 'Passed on by Everything')); out.push(bub('you', m.q), bub('', m.text)); }
  if (c.busy) { if (c.q) out.push(bub('you', c.q)); out.push(bub('steps', arr(c.steps).slice(-1)[0] || 'Thinking')); if (c.next) out.push(el('p', 'when', c.next + ' more waiting')); }
  else if (c.error && !(l.length && l[l.length - 1].q === c.q && l[l.length - 1].text === c.error)) out.push(bub('you', c.q), bub('bad', c.error));
  if (!out.length) out.push(el('div', 'hello', el('h1', '', c === L[0] || at.id === 'claude' ? `${M.greeting || 'Hello'}, ${M.name || ''}`.replace(/, $/, '') : c.name), el('p', '', c === L[0] || at.id === 'claude' ? 'Tell me what to work on. I see all your work and channels.' : 'This channel knows one part of your work and keeps its own notes.')));
  return out;
}
const acts = (...l) => el('div', 'acts', ...l.filter(Boolean).map(([t, fn, hot]) => { const b = el('button', hot ? 'hot' : '', t); b.type = 'button'; b.onclick = fn; return b; })), box = (t, p, a) => { const h = el('h3', '', t), x = el('p', '', p); h.dir = x.dir = 'auto'; return el('div', 'box', h, x, a); };
function project() { const l = arr(S && S.tasks).filter((t) => t.project === at.id), W2 = { heard: 'Waiting for an agent', planned: 'Planned', working: 'Working', qa: 'In QA', waiting: 'Needs your yes', done: 'Done', stopped: 'Stopped' };
  return l.length ? l.map((t) => box(t.title, [W2[t.stage] || t.stage, t.step].filter(Boolean).join(' · '), BUSY.includes(t.stage) || t.stage === 'waiting' ? acts(['Open', () => go({ t: 'session', id: t.id })]) : null)).reverse() : [el('div', 'hello', el('h1', '', at.id), el('p', '', 'Write what you want done. An agent works on a separate copy and asks before anything goes out.'))]; }
function session() {
  const s = sessions().find((x) => x.id === at.id); if (!s) return [el('div', 'hello', el('h1', '', 'This one is over'), el('p', '', 'You’ll find it under Tasks.'))]; const x = s.x;
  if (s.kind === 'need') return [bub('', x.text || 'It is waiting for you'), acts(x.stuck || x.asleep ? null : null, ['Open in Orca', () => window.live.orcaShow(x.id)], ['Later', () => { window.live.orcaLater(x.id); go({ t: 'chat', id: 'claude' }); }])];
  if (s.kind === 'chat') return [box(x.title, [x.project, x.orca ? 'Orca' : 'Your own chat'].filter(Boolean).join(' · ')), bub('steps', x.step || 'Working'), x.orca ? acts(['Open in Orca', () => window.live.orcaShow(x.id)]) : null].filter(Boolean);
  return [bub('you', x.ask || x.title), x.summary ? bub('', x.summary) : null, s.busy ? bub('steps', x.step || 'Working') : box(x.stage === 'waiting' ? 'Ready for you' : 'It was cut off', x.stage === 'waiting' ? 'Approve it, change it or say no on Your yes.' : x.step || ''), acts(x.stage === 'waiting' && ['Open Your yes', () => { open(true); window.live.widget('yes', true); }, true], s.busy && x.runner && ['Stop', () => work(window.live.stopTask(x.id), 'It stops')], x.cut && ['Carry on', () => work(window.live.carryOn(x.id), 'It carries on'), true])].filter(Boolean);
}
const can = () => { if (at.t !== 'session') return at.t === 'chat' || at.t === 'project'; const s = sessions().find((x) => x.id === at.id); return !!s && s.kind === 'need' && !s.x.stuck && !s.x.asleep; };
function draw() {
  const c = at.t === 'chat' ? chan(at.id) : null, ses = at.t === 'session' && sessions().find((s) => s.id === at.id), name = at.t === 'chat' ? (c ? c.name : 'Everything') : at.t === 'board' ? 'Tasks' : at.t === 'docs' ? 'Documents' : at.t === 'project' ? at.id : ses ? ses.title : 'Session';
  if ($('#title').dataset.n !== name) { $('#title').dataset.n = name; $('#title').replaceChildren(el('span', '', name), icon('down')); } const talk = at.t === 'chat'; $('#title').disabled = !talk; $('#title').lastChild.style.display = talk ? '' : 'none';
  $('#say').hidden = !can(); $('#stop').hidden = !(c && c.busy); $('#call').hidden = !(talk && at.id === (L[0] || { id: 'claude' }).id); q.placeholder = at.t === 'project' ? 'What should an agent do on ' + at.id + '?' : at.t === 'session' ? 'Your answer' : 'Message ' + name; q.setAttribute('aria-label', q.placeholder); status();
  if (at.t === 'board' || at.t === 'docs') { if (drawn !== at.t) { drawn = at.t; view.className = 'board'; const f = el('iframe'); f.title = name; f.src = 'wall.html?look=window' + (at.t === 'docs' ? '&tab=docs' : ''); view.replaceChildren(f); } return; }
  const out = at.t === 'chat' ? chat() : at.t === 'project' ? project() : session(), k = key() + out.map((e) => e.outerHTML).join(''); if (k === drawn) return; const low = !drawn || !drawn.startsWith(key()) || view.scrollHeight - view.scrollTop - view.clientHeight < 90, y = view.scrollTop; drawn = k; view.className = ''; view.replaceChildren(el('div', 'flow', ...out)); view.scrollTop = low ? view.scrollHeight : y;
}
const status = () => { if ($('#told').textContent && !$('#told').dataset.call) return; const on = M.call && M.call !== 'idle'; $('#told').dataset.call = on ? '1' : ''; $('#told').textContent = on ? M.status || 'On a call' : ''; $('#call').classList.toggle('live', !!on); $('#call').setAttribute('aria-label', on ? 'Hang up' : 'Call Everything'); $('#call').title = on ? 'Hang up' : 'Call Everything'; };

// ---- writing
function size() { q.style.height = 'auto'; q.style.height = Math.min(q.scrollHeight, 170) + 'px'; }
async function send() {
  const t = q.value.trim(), from = key(); if (!t || sent[from]) return; sent[from] = true; let ok = false;
  try {
    if (at.t === 'chat') { ok = (await window.live.ask(t, false, at.id)) !== false; if (!ok) tell('That didn’t work', true); }
    else if (at.t === 'project') { const id = at.id, r = await window.live.wall({ do: 'add', project: id, text: t }); if (!r.ok) tell(r.error, true); else { const s = await window.live.wall({ do: 'start', id: r.id, project: id }); ok = true; tell(s.ok ? 'An agent has it. You’ll be asked before anything goes out.' : s.error + '. It’s on your list under Tasks.', !s.ok); } }
    else ok = await work(window.live.orcaReply(at.id, t), 'Sent');
  } catch (e) { tell(e.message, true); } finally { delete sent[from]; }
  if (ok) { drafts[from] = ''; if (key() === from) { q.value = ''; size(); view.scrollTop = view.scrollHeight; } }
}
q.oninput = size; q.onkeydown = (e) => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } }; $('#say').onsubmit = (e) => { e.preventDefault(); send(); };
$('#stop').onclick = () => window.live.askStop(at.id); $('#call').onclick = () => window.live.call(); $('#menu').onclick = () => window.live.openMenu();

// ---- small menus
const pop = $('#pop'); let from = null;
function menu(b, items, up) { if (from === b) return shut(); from = b; pop.replaceChildren(...items.map(([t, fn, on]) => { if (!fn) return el('h3', '', t); const x = el('button', '', t, on ? icon('check') : null); x.type = 'button'; x.setAttribute('role', on === undefined ? 'menuitem' : 'menuitemcheckbox'); if (on !== undefined) x.setAttribute('aria-checked', String(!!on)); x.onclick = () => { shut(); fn(); }; return x; })); pop.hidden = false; const r = b.getBoundingClientRect(), p = pop.getBoundingClientRect(); pop.style.left = Math.max(8, Math.min(r.left, innerWidth - p.width - 8)) + 'px'; pop.style.top = (up ? r.top - p.height - 8 : r.bottom + 6) + 'px'; pop.querySelector('button').focus(); }
function shut() { pop.hidden = true; const b = from; from = null; if (b && pop.contains(document.activeElement)) b.focus(); }
addEventListener('pointerdown', (e) => { if (!pop.hidden && !pop.contains(e.target) && !(from && from.contains(e.target))) shut(); }); addEventListener('blur', () => { if (!pop.hidden) shut(); });
pop.onkeydown = (e) => { const l = [...pop.querySelectorAll('button')], d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (e.key === 'Escape') { const b = from; shut(); if (b) b.focus(); } else if (d) { e.preventDefault(); l[(l.indexOf(document.activeElement) + d + l.length) % l.length].focus(); } };
const picks = () => Object.entries(W.all).map(([c, n]) => [n, () => { const on = !W.list.includes(c); if (on) open(true); window.live.widget(c, on); }, W.list.includes(c)]);
const fresh = () => ['New chat', () => { window.live.askClear(at.id); said[at.id] = []; drawn = ''; draw(); }];
$('#title').onclick = () => menu($('#title'), [fresh(), ['Open its documents', () => window.live.openDocs(at.id)]]); $('#plus').onclick = () => menu($('#plus'), [...(at.t === 'chat' ? [fresh()] : []), ['Widgets'], ...picks()], true);

// ---- the widgets: the same cards as on the desktop, each in its own frame. A frame that moves reloads, so they stay where they are.
const frames = {}, open = (on) => { root.classList.toggle('shut', !on); $('#panel').setAttribute('aria-pressed', String(on)); try { localStorage.setItem('panel', on ? '1' : ''); } catch {} };
const plus = el('button', 'i', icon('plus')), none = el('p', 'none', 'Nothing here yet. Add a widget with the plus. The pipeline and Your yes come by themselves.'); plus.type = 'button'; plus.setAttribute('aria-label', 'Add a widget'); plus.onclick = () => menu(plus, picks()); $('#widgets').append(el('div', 'head', el('h2', '', 'Widgets'), plus), none);
function widgets(w) { W = w; for (const c in frames) if (!w.list.includes(c)) { frames[c].remove(); delete frames[c]; } for (const c of w.list) if (!frames[c]) { const f = frames[c] = el('iframe'); f.title = w.all[c] || c; f.src = 'index.html?look=window&card=' + encodeURIComponent(c); f.style.height = '240px'; if (c === 'yes') none.after(f); else $('#widgets').append(f); } none.hidden = w.list.length > 0; }
$('#panel').onclick = () => open(root.classList.contains('shut')); $('#phone').onclick = () => { open(true); window.live.widget('phone', !W.list.includes('phone')); };
$('#fold').onclick = $('#unfold').onclick = () => { const f = document.body.classList.toggle('folded'); $('#unfold').hidden = !f; }; $('#seek').onclick = () => { const f = $('#find'); f.hidden = !f.hidden; if (f.hidden) f.value = ''; else f.focus(); side(); }; $('#find').oninput = side; $('#find').onkeydown = (e) => { if (e.key === 'Escape') $('#seek').click(); };

// ---- the news
const data = (d) => { S = d; const n = arr(d.approvals).length + arr(d.needs).length, p = $('#panel'), o = p.querySelector('em'); if (o) o.remove(); if (n) p.append(el('em', '', String(n))); p.setAttribute('aria-label', n ? `Widgets, ${n} waiting for you` : 'Widgets'); side(); if (at.t === 'project' || at.t === 'session') draw(); };
const list = (l) => { const old = L; L = l; for (const c of l) { const o = old.find((x) => x.id === c.id), end = (x) => (x && x.said.length ? x.said[x.said.length - 1].at : 0); if (!o || end(o) !== end(c) || (said[c.id] && !c.said.length)) { if (at.t === 'chat' && at.id === c.id) load(c.id); else delete said[c.id]; } if (c.fresh && at.t === 'chat' && at.id === c.id && document.hasFocus()) window.live.seenChannel(c.id); } side(); if (at.t === 'chat') draw(); };
const me = (m) => { M = m; $('#name').textContent = m.name; $('#face').textContent = m.name.charAt(0); status(); if (at.t === 'chat') draw(); };
window.live.onData(data); window.live.onChannels(list); window.live.onMe(me); window.live.onWidgets(widgets); window.live.onSize(({ card, h }) => { if (frames[card]) frames[card].style.height = h - 10 + 'px'; }); window.live.onGo((x) => { if (x.t === 'widget') { open(true); const f = frames[x.id]; if (f) f.scrollIntoView({ block: 'nearest' }); } else go(x); });
let was = '1'; try { was = localStorage.getItem('panel') ?? '1'; } catch {} open(!!was);
Promise.all([window.live.get(), window.live.channels(), window.live.me(), window.live.widgets()]).then(([d, c, m, w]) => { L = c.list; at.id = (L[0] || at).id; me(m); data(d); widgets(w); load(at.id); draw(); q.focus(); });
