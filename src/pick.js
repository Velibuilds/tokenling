'use strict';
const el = (t, c, ...kids) => { const e = document.createElement(t); if (c) e.className = c; e.append(...kids); return e; }, main = document.querySelector('main');
const show = ({ now, looks }) => main.replaceChildren(...Object.entries(looks).map(([id, [name, about]]) => {
  const a = el('div', 'acard' + (id === 'pixel' ? '' : ' smooth')); if (id !== 'pixel') a.dataset.look = id; a.setAttribute('aria-hidden', 'true');
  a.append(el('div', 'top', sprite('letter', 5, undefined, {}, id), el('div', 't', el('h1', '', 'One thing'), el('h1', '', 'needs your yes'))), el('div', 'field', el('p', '', 'The menu now works on phones. QA passed.')), el('div', 'row', el('span', 'b hot', 'Approve'), el('span', 'b', 'Change it')));
  const b = el('button', 'look', el('div', 'desk', a), el('span', '', el('strong', '', name), el('small', '', about))); b.type = 'button'; b.setAttribute('role', 'radio'); b.setAttribute('aria-checked', id === now); b.setAttribute('aria-label', name + '. ' + about); b.tabIndex = id === now ? 0 : -1;
  b.onclick = async () => { const r = await window.live.pickLook(id); if (r && r.looks) show(r); }; return b;
}));
main.onkeydown = (e) => { const d = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]; if (!d) return; e.preventDefault(); const l = [...main.children], n = l[(l.indexOf(document.activeElement) + d + l.length) % l.length]; l.forEach((x) => { x.tabIndex = x === n ? 0 : -1; }); n.focus(); };
window.live.looks().then(show);
