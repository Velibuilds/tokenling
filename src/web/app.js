'use strict';
// The phone's own layout around the one window: round buttons at the top, tabs at the bottom, tasks as a list, and one card for each. It comes after window.js and uses what is in it.
Object.assign(PATHS, { list: 'M4 7h16M4 12h11M4 17h7', chat: 'M12 4a8 8 0 1 1-3.7 15.1L4 20l1-4.2A8 8 0 0 1 12 4z', make: 'M12 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-6M18 3.5 20.5 6 13 13.5l-3.5 1 1-3.5z', laptop: 'M6 6h12v9H6zM3 18h18', grid: 'M4 4h6v6H4zM4 14h6v6H4zM14 14h6v6h-6zM17 3.5v7M13.5 7h7', sort: 'M4 7h16M7 12h10M10 17h4', dots: 'M5.5 12h.01M12 12h.01M18.5 12h.01', mail: 'M4 6h16v12H4zM4 7l8 6 8-6' });
for (const [id, n] of [['unfold', 'list'], ['goback', 'back'], ['cards', 'grid'], ['dots', 'dots'], ['ok', 'check'], ['panel', 'laptop'], ['call', 'talk'], ['tchat', 'chat'], ['tboard', 'tasks'], ['tmake', 'make']]) $('#' + id).replaceChildren(icon(n));
const home = () => ({ t: 'chat', id: (L[0] || { id: 'claude' }).id }), tap = (c, fn, ...kids) => { const b = el('button', c, ...kids); b.type = 'button'; b.onclick = fn; return b; }, name1 = (t) => { t.dir = 'auto'; return t; };
let only = ''; window.only = () => only; let finding = null, closed = { Finished: true };

// ---- one line for every piece of work
const ring = (c) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('class', 'ring ' + c); s.setAttribute('aria-hidden', 'true'); for (const k of ['all', 'part']) { const o = document.createElementNS('http://www.w3.org/2000/svg', 'circle'); for (const [n, v] of [['cx', 12], ['cy', 12], ['r', 9], ['pathLength', 100], ['class', k]]) o.setAttribute(n, v); s.append(o); } return s; };
const ago = (t) => { const m = Math.round((Date.now() - (typeof t === 'number' ? t : Date.parse(t))) / 6e4); return !(m >= 0) ? '' : m < 1 ? 'now' : m < 60 ? m + 'm' : m < 1440 ? Math.floor(m / 60) + 'h' : Math.floor(m / 1440) + 'd'; };
const yesOf = (id) => arr(S && S.approvals).find((a) => a.id === id), LOOK = { work: 'Working', ready: 'Ready for review', input: 'Needs input', done: 'Done' };
const state = (s) => { const a = s.kind === 'yes' ? s.x : yesOf(s.id); return s.busy ? 'work' : s.kind === 'need' || s.x.cut || (a && (arr(a.needs).length || a.ask)) ? 'input' : 'ready'; };
const says = (s) => (s.busy ? s.x.step : s.x.cut ? s.x.step : (yesOf(s.id) || s.x).detail || s.x.step || s.x.text) || '';
const owner = (s) => s.x.project || '', mine = () => sessions().filter((s) => !only || owner(s) === only);
const row = (s) => { const k = state(s), b = tap('job', () => go({ t: 'session', id: s.id }), ring(k), el('div', '', el('b', '', s.title), name1(el('p', '', el('span', k, LOOK[k]), says(s) ? ' · ' + String(says(s)).replace(/\s+/g, ' ').slice(0, 140) : ''))), el('time', '', ago(s.x.updated || s.x.at))); return name1(b); };
const past1 = () => arr(S && S.tasks).filter((t) => (t.stage === 'done' || (t.stage === 'stopped' && !t.cut)) && (!only || t.project === only)).sort((a, b) => Date.parse(b.updated) - Date.parse(a.updated));
const old1 = (t) => name1(tap('job', () => go({ t: 'project', id: t.project }), ring(t.stage === 'done' ? 'done' : 'off'), el('div', '', el('b', '', t.title), el('p', '', el('span', '', t.stage === 'done' ? 'Done' : 'Stopped'), t.project ? ' · ' + t.project : '')), el('time', '', ago(t.updated))));
const later = () => arr(S && S.todo && S.todo.list).filter((x) => !x.done && !x.task && (!only || x.project === only));
const part = (n, l, make) => { if (!l.length) return []; const h = tap('sect', () => { closed[n] = !closed[n]; draw(); }, `${n} · ${l.length}`, icon(closed[n] ? 'next' : 'down')); h.setAttribute('aria-expanded', String(!closed[n])); return [h, ...(closed[n] ? [] : l.map(make))]; };

const peek = (s) => { const b = tap('peek', () => go({ t: 'session', id: s.id }, true)); b.setAttribute('aria-label', 'Show the next one'); return b; };

const pages = window.pages = {
  board() {
    if (at.who === 'cards') return null; const f = (finding || '').toLowerCase(), hit = (t) => !f || String(t).toLowerCase().includes(f), pick = tap('which', () => menu(pick, [['All channels', () => { only = ''; draw(); }, !only], ...arr(S && S.names).map((n) => [n, () => { only = n; draw(); }, only === n])]), only || 'All channels', icon('down')); pick.setAttribute('aria-haspopup', 'menu');
    const find = tap('i', () => { finding = finding === null ? '' : null; draw(); const i = view.querySelector('.seek'); if (i) i.focus(); }, icon('find')), sort = tap('i', () => menu(sort, [['Show'], ...['Important', 'Saved for later', 'Finished'].map((n) => [n, () => { closed[n] = !closed[n]; draw(); }, !closed[n]])]), icon('sort')); find.setAttribute('aria-label', 'Search tasks'); sort.setAttribute('aria-label', 'What to show');
    const l = [...part('Important', mine().filter((s) => hit(s.title)), row), ...part('Saved for later', later().filter((x) => hit(x.text || x.title)), (x) => name1(tap('job', () => { drafts['board:'] = q.value = x.text || x.title || ''; if (x.project) only = x.project; draw(); size(); q.focus(); }, ring('off'), el('div', '', el('b', '', x.title || x.text), el('p', '', x.project || 'No project yet'))))), ...part('Finished', past1().filter((t) => hit(t.title)).slice(0, 30), old1)];
    return [el('div', 'line', pick, el('span', 'gap'), find, sort), finding !== null ? finder('Search tasks', finding, (v) => { finding = v; draw(); const i = view.querySelector('.seek'); if (i) { i.focus(); i.setSelectionRange(v.length, v.length); } }) : null, ...l, l.length ? null : el('div', 'hello', el('h1', '', f ? 'Nothing found' : 'All clear'), el('p', '', f ? 'Try another word.' : 'Write a task below and an agent picks it up.'))];
  },
  make() {
    const l = past1().filter((t) => t.stage === 'done').slice(0, 12), n = arr(S && S.names);
    return [...(l.length ? [el('h2', 'sect', 'Finished'), ...l.map(old1)] : []), el('h2', 'sect', 'Start something in'), el('div', 'tiles', ...n.map((x) => name1(tap('tile', () => go({ t: 'project', id: x }), icon('folder'), el('b', '', x)))), tap('tile', () => go({ t: 'clients' }), icon('people'), el('b', '', 'Clients')))];
  },
  session() {
    const l = mine(), i = l.findIndex((s) => s.id === at.id), s = l[i] || sessions().find((x) => x.id === at.id); if (!s) return [el('div', 'hello', el('h1', '', 'This one is over'), el('p', '', 'You’ll find it under Tasks.'), acts(['Open Tasks', () => go({ t: 'board' })]))];
    const x = s.x, k = state(s), a = s.kind === 'yes' ? x : yesOf(s.id), next = l[i + 1], more1 = tap('which', () => go({ t: 'board' }), 'Important', icon('down'));
    const c = el('div', 'one', name1(el('h1', '', s.title)), !a && says(s) ? name1(el('p', '', says(s))) : null, el('p', 'st', el('span', k, LOOK[k]), owner(s) ? ' · ' + owner(s) : ''), x.ask && x.ask !== s.title && s.kind === 'task' ? name1(el('p', 'asked', x.ask)) : null, ...arr(x.notes).map((n) => bub('you', n)), !a && x.summary ? msg('', x.summary, true) : null, a ? yesCard(a) : null, s.busy ? bub('steps', x.step || 'Working') : null, x.cut ? acts(['Carry on', () => work(window.live.carryOn(x.id), 'It carries on'), true]) : null);
    return [el('div', 'line', more1, el('span', 'gap'), i >= 0 && l.length > 1 ? el('span', 'of', el('i', '', String(i + 1)), ' of ' + l.length) : null), el('div', 'deck', c, next ? peek(next) : null)];
  },
};

// ---- what waits for a yes: what it is, what is in it, and two big buttons
yesCard = function (one) {
  const l = arr(S && S.approvals); if (!l.length) return null; if (yesAt >= l.length) yesAt = 0; const a = one || l[yesAt], hard = (a.ask && !a.project) || arr(a.needs).length, shown = yesOpen === a.id, words = [a.more, arr(a.files).length ? '**Files**\n' + a.files.slice(0, 40).map((f) => '- ' + f).join('\n') : ''].filter(Boolean).join('\n\n');
  const next = !one && l.length > 1 ? tap('nx', () => { yesAt = (yesAt + 1) % l.length; yesOpen = ''; draw(); }, `${yesAt + 1} of ${l.length}`, icon('next')) : null; if (next) next.setAttribute('aria-label', 'Show the next one');
  const inn = el('div', 'in'); inn.dir = 'auto'; inn.append(...(shown && words ? MD.blocks(words) : [el('p', '', a.detail || 'Nothing goes out until you say yes.')]));
  const change = () => { reply = { id: a.id, title: a.title }; extra(); draw(); q.focus(); }, show = () => callYes(), big = (t, fn, hot) => tap(hot ? 'hot' : '', fn, t);
  const e = el('div', 'box ask', el('div', 'top', el('span', '', icon(/mail/i.test(a.kind) ? 'mail' : 'file'), a.kind || 'Needs your yes'), next), one ? null : name1(el('h3', '', a.title)), one ? null : el('p', '', a.project ? 'For ' + a.project : 'Needs your yes'), Pipe.place(a), Pipe.pictures(a), inn, ...Pipe.unseen(a), el('div', 'pair', hard || a.ask ? big('No', () => sayYes(a, 'no')) : big('Change it', change), hard ? big('Answer it', show, true) : big(a.ask ? 'Start it' : a.yes || 'Approve', () => sayYes(a, 'approve'), true)),
    el('div', 'small', words ? tap('', () => { yesOpen = shown ? '' : a.id; draw(); }, shown ? 'Hide the details' : 'Read the details') : null, a.picture && !hard ? tap('', show, 'See the picture') : null, hard || a.ask ? null : tap('', () => sayYes(a, 'no'), 'No'), /^content-/.test(a.id) && Pipe.known() ? tap('', () => Pipe.open(Pipe.cardId(a)), 'Open it in Content') : null)); e.dataset.id = a.id; return e;
};

// ---- the buttons around it
window.painted = () => {
  const main = same(at, home()), s = at.t === 'session' && sessions().find((x) => x.id === at.id); root.dataset.at = main ? 'home' : at.t; $('#who').textContent = String(M.name || '').split(/\s+/).map((x) => x.charAt(0)).join('').slice(0, 2).toUpperCase();
  for (const [id, on] of [['tchat', at.t === 'chat'], ['tboard', at.t === 'board'], ['tmake', ['make', 'project', 'clients'].includes(at.t)]]) if (on) $('#' + id).setAttribute('aria-current', 'page'); else $('#' + id).removeAttribute('aria-current');
  $('#cards').setAttribute('aria-pressed', String(at.who === 'cards')); $('#ok').hidden = !(s && yesOf(s.id)); $('#dots').hidden = !s; $('#mark').classList.toggle('busy', !!(L[0] && L[0].busy));
};
$('#tchat').onclick = () => { open(false); go(home()); }; $('#tboard').onclick = () => { open(false); go({ t: 'board' }); }; $('#tmake').onclick = () => { open(false); go({ t: 'make' }); };
$('#goback').onclick = () => { if (past.length) history.back(); else go({ t: 'board' }); }; $('#cards').onclick = () => go({ t: 'board', who: at.who ? '' : 'cards' });
$('#who').onclick = () => menu($('#who'), [[M.name || 'You'], ['New chat', () => { go(home()); fresh()[1](); }], ['Clients', () => go({ t: 'clients' })], ['Widgets', () => open(true)], ['Change the look', () => pickLook($('#who'))]]);
$('#ok').onclick = () => { const a = yesOf(at.id); if (!a) return; if (arr(a.needs).length || (a.ask && !a.project)) return callYes(); menu($('#ok'), [['Are you sure?'], [a.ask ? 'Start it' : a.yes || 'Approve', () => sayYes(a, 'approve')], ['No', () => sayYes(a, 'no')]]); };
$('#dots').onclick = () => { const s = sessions().find((x) => x.id === at.id); if (s) menu($('#dots'), [s.busy && s.x.runner && ['Stop', () => work(window.live.stopTask(s.id), 'It stops')], s.x.cut && ['Carry on', () => work(window.live.carryOn(s.id), 'It carries on')], owner(s) && ['Open ' + owner(s), () => go({ t: 'project', id: owner(s) })], ['All tasks', () => go({ t: 'board' })]].filter(Boolean)); };
// Going back, a page is where you left it. Who was at the newest message comes back to the newest one.
const spots = {}, spot = () => key() + ':' + (at.who || ''), go0 = go; go = function (to, how) {
  const low = view.scrollHeight - view.scrollTop - view.clientHeight < 60 && !!view.querySelector('.flow:not(.top)'); spots[spot()] = low ? 0 : view.scrollTop; go0(to, how); const k = spot(), y = how && at === to && to.t !== 'session' && !Pipe.on(to) ? spots[k] : 0; if (!y) return;
  let n = 0; const put = () => { if (spot() !== k || view.scrollTop >= y - 1) return; view.scrollTop = y; if (n++ < 8) setTimeout(put, 80); }; if (view.querySelector('.flow:not(.top)')) view.scrollTop = y; else put(); // a page with a widget in it grows a moment later
};
// With big text the top bar gets taller, and a page with two tabs in it starts below.
new ResizeObserver(() => root.style.setProperty('--bar', $('#mid header').offsetHeight + 'px')).observe($('#mid header'));
// A swipe goes to the next card.
let x0 = null, y0 = 0; view.addEventListener('touchstart', (e) => { x0 = e.touches.length === 1 && at.t === 'session' && !e.target.closest('pre') ? e.touches[0].clientX : null; y0 = e.touches[0].clientY; }, { passive: true });
view.addEventListener('touchend', (e) => { if (x0 === null) return; const t = e.changedTouches[0], d = t.clientX - x0, l = mine(), n = l[l.findIndex((s) => s.id === at.id) + (d < 0 ? 1 : -1)]; x0 = null; if (n && Math.abs(d) > 60 && Math.abs(d) > 2 * Math.abs(t.clientY - y0)) go({ t: 'session', id: n.id }, true); });
