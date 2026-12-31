'use strict';
// The little formatting Claude uses in an answer: bold, lists, headings, code and links. Built from text nodes, so nothing in an answer can become a page of its own.
const MD = (() => {
  const make = (t, ...kids) => { const e = document.createElement(t); e.append(...kids); return e; }, IN = /(`[^`\n]+`)|(\*\*[^*\n][^\n]*?\*\*)|\[([^\]\n]{1,200})\]\(([^\s)]+)\)|(https?:\/\/[^\s<>"']+)/g;
  const link = (t, u) => { const b = make('button', t); b.type = 'button'; b.className = 'a'; b.title = u; b.dataset.u = u; return b; };
  function inline(s) { const out = []; let i = 0; for (const m of s.matchAll(IN)) { out.push(s.slice(i, m.index)); i = m.index + m[0].length; if (m[1]) out.push(make('code', m[1].slice(1, -1))); else if (m[2]) out.push(make('b', ...inline(m[2].slice(2, -2)))); else if (m[4]) out.push(/^https?:/.test(m[4]) ? link(m[3], m[4]) : make('code', m[3])); else { const u = m[5].replace(/[.,;:!?)]+$/, ''); i -= m[5].length - u.length; out.push(link(u, u)); } } out.push(s.slice(i)); return out.filter((x) => x !== ''); }
  function blocks(text) {
    const out = [], l = String(text || '').split('\n'); let p = [];
    const flush = () => { if (p.length) { const e = make('p', ...inline(p.join('\n'))); e.dir = 'auto'; out.push(e); p = []; } };
    for (let i = 0; i < l.length; i++) {
      const s = l[i], f = /^\s*```/.test(s), h = /^#{1,4}\s+(.*)$/.exec(s), li = /^\s*(?:[-*•]|(\d{1,3})[.)])\s+(.*)$/.exec(s);
      if (/^\s*\|.*\|\s*$/.test(s) && /^\s*\|[\s:|-]+\|\s*$/.test(l[i + 1] || '')) { flush(); const row = (x, t) => make('tr', ...x.trim().slice(1, -1).split(/(?<!\\)\|/).map((y) => { const c = make(t, ...inline(y.trim().replace(/\\\|/g, '|'))); c.dir = 'auto'; return c; })), e = make('table', row(s, 'th')); for (i++; /^\s*\|.*\|\s*$/.test(l[i + 1] || '');) e.append(row(l[++i], 'td')); const w = make('div', e); w.className = 'wide'; out.push(w); }
      else if (f) { flush(); const c = []; while (++i < l.length && !/^\s*```/.test(l[i])) c.push(l[i]); const e = make('pre', c.join('\n')); e.dir = 'ltr'; out.push(e); }
      else if (h) { flush(); const e = make('h4', ...inline(h[1])); e.dir = 'auto'; out.push(e); }
      else if (li) { flush(); const kind = li[1] ? 'OL' : 'UL'; let u = out[out.length - 1]; if (!u || u.tagName !== kind || u.shut) { u = make(kind); u.dir = 'auto'; if (li[1]) u.start = +li[1]; out.push(u); } u.append(make('li', ...inline(li[2]))); }
      else if (!s.trim()) { flush(); const u = out[out.length - 1]; if (u && /L$/.test(u.tagName) && !/^\s*(?:[-*•]|\d{1,3}[.)])\s/.test(l[i + 1] || '')) u.shut = true; }
      else p.push(s);
    }
    flush(); return out;
  }
  return { blocks };
})();
