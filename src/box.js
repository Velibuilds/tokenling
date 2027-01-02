'use strict';
// What makes the message box smart: a suggestion you take with Tab and the arrows for what you wrote before, and in a Claude Code chat / for commands and @ for files.
const Box = (() => {
  const tips = {}, cmds = {}; let asked = '', timer = 0, want = '', list = null, sel = 0, start = 0, closed = '', seq = 0, past = null;
  const chat = () => { if (at.t !== 'session') return null; const s = sessions().find((x) => x.id === at.id); return s && s.kind === 'chat' && !s.x.orca && ((talks[s.id] || {}).d || {}).ok ? s : null; }, keyOf = (s) => s.id + ':' + s.x.at;
  // What you have open, if it can suggest something. Everything and your channels mostly do that in their answer (c.tip), so this is for the answers without.
  const current = () => { if (at.t !== 'chat') return chat(); const c = chan(at.id), l = c && arr(c.said).slice(-1)[0]; return l && !reply && !c.error && !c.tip ? { id: c.id, busy: c.busy, x: { at: l.at } } : null; };
  const tipOn = () => !$('#tab').hidden, put = (t, caret = t.length) => { q.value = t; q.setSelectionRange(caret, caret); size(); save(); };
  // Asked once for each last message, and only while you look at a finished chat with an empty box.
  function tip() {
    const s = current(); if (!s || s.busy || q.value || held(s.id).length || !can()) return ''; const k = keyOf(s); if (k in tips) return tips[k]; if (asked === k) return ''; asked = k; clearTimeout(timer); const here = () => (current() || {}).id === s.id, still = () => { const o = current(); return !!o && !o.busy && keyOf(o) === k; };
    timer = setTimeout(async () => { if (!still() || !document.hasFocus() || q.value) { asked = ''; return; } const r = await window.live.talkTip(s.id).catch(() => null); tips[k] = (r && r.ok && r.tip) || ''; if (!here()) return; if (want === k && !q.value && tips[k]) put(tips[k]); want = ''; draw(); }, 700); return '';
  }
  // ---- the list above the box
  const box = () => $('#hints'), hide = () => { list = null; box().hidden = true; q.setAttribute('aria-expanded', 'false'); q.removeAttribute('aria-activedescendant'); };
  function mark(i) { sel = (i + list.length) % list.length; [...box().children].forEach((e, n) => e.setAttribute('aria-selected', String(n === sel))); const e = box().children[sel]; q.setAttribute('aria-activedescendant', e.id); e.scrollIntoView({ block: 'nearest' }); }
  function show(l, from) {
    if (!l.length) return hide(); list = l; start = from; box().replaceChildren(...l.map((x, i) => { const e = el('div', '', x.icon ? icon(x.icon) : null, el('b', '', x.name), el('small', '', x.what || '')); e.id = 'hint' + i; e.setAttribute('role', 'option'); e.title = x.what || x.name; e.onpointerdown = (v) => { v.preventDefault(); pick(i); }; return e; })); box().hidden = false; q.setAttribute('aria-expanded', 'true'); mark(0);
  }
  function pick(i) { const x = list[i], end = q.selectionStart; hide(); put(q.value.slice(0, start) + x.put + q.value.slice(end), start + x.put.length); if (x.more) look(); }
  async function look() {
    const n = ++seq, s = chat(), t = q.value.slice(0, q.selectionStart); if (!s || t === closed) return hide(); closed = ''; const c = /^\/(\S*)$/.exec(t), f = !c && /(?:^|\s)@(\S*)$/.exec(t); if (!c && !f) return hide();
    if (c) {
      const had = cmds[s.id]; if (!had) show([{ name: 'Looking for the commands...', put: t }], 0); let all; try { all = await (cmds[s.id] = had || window.live.talkCommands(s.id).then((r) => { if (!r || !r.ok) throw new Error(); return r.list; })); } catch { delete cmds[s.id]; if (n === seq) hide(); return; }
      if (n !== seq) return; const w = c[1].toLowerCase(), rank = ({ name, what }) => { const m = name.toLowerCase(); return m === w ? 0 : m.startsWith(w) || m.split(':').pop().startsWith(w) ? 1 : m.includes(w) ? 2 : w.length > 2 && what.toLowerCase().includes(w) ? 3 : 9; };
      return show(all.map((x) => [rank(x), x]).filter((x) => x[0] < 9).sort((a, b) => a[0] - b[0]).slice(0, 200).map(([, x]) => ({ name: '/' + x.name + (x.hint ? ' ' + x.hint : ''), what: x.what, put: '/' + x.name + ' ', whole: '/' + x.name })), 0);
    }
    const w = f[1], dir = w.endsWith('/'), r = await window.live.talkFiles(s.id, dir ? w : '', dir ? '' : w).catch(() => null); if (n !== seq) return; const low = w.toLowerCase(), name = (p) => p.split('/').pop(), near = (p) => (name(p).toLowerCase().startsWith(low) ? 0 : name(p).toLowerCase().includes(low) ? 1 : 2);
    const l = (r && r.ok && r.list) || [], over = low && !dir ? [...new Set(l.flatMap((x) => x.path.split('/').slice(0, -1).map((_, i, a) => a.slice(0, i + 1).join('/'))))].filter((p) => name(p).toLowerCase().includes(low)).map((path) => ({ path, dir: true })) : []; // a search gives files only, and you may want the folder
    show([...over, ...l].map((x) => [dir ? 0 : near(x.path), x]).sort((a, b) => a[0] - b[0]).slice(0, 60).map(([, { path, dir: d }]) => ({ icon: d ? 'folder' : 'file', name: name(path) + (d ? '/' : ''), what: path.split('/').slice(0, -1).join('/'), more: d && !/\s/.test(path), put: /\s/.test(path) ? `@"${path}" ` : '@' + path + (d ? '/' : ' ') })), t.length - w.length - 1);
  }
  // ---- what you wrote before
  const mine = () => (at.t === 'chat' ? (said[at.id] || []).filter((x) => x.q && !x.talk && !x.from).map((x) => x.q) : chat() ? talks[at.id].d.turns.map((t) => t.text).filter((t) => t && t.length < 20000) : []).filter((x, i, l) => x !== l[i - 1]);
  function back(up) { const on = past && q.value === past.text && q.selectionStart === q.value.length; if (!on && (!up || q.value)) return false; const l = mine(), i = (on ? past.i : l.length) + (up ? -1 : 1); if (i < 0 || (!on && !l.length)) return on; past = i < l.length ? { i, text: l[i] } : null; put(past ? past.text : ''); if (!past) draw(); return true; }
  // ---- what you wrote while another program has Claude working on this chat. Only that program can add to it, so it waits here and goes when Claude is done.
  const line = {}, held = (id) => (line[id] ? line[id].list : []), slot = (id) => 'session:' + id;
  function hold(id, t) { (line[id] = line[id] || { list: [] }).list.push(t); return true; }
  function unhold(id, i) { const w = line[id]; if (!w || w.going) return; const [t] = w.list.splice(i, 1); if (!w.list.length) delete line[id]; if (t) put([q.value, t].filter(Boolean).join('\n\n')); draw(); q.focus(); }
  // When Tokenling closes first, it comes back as text in the box and is not sent by itself.
  const keep = (d) => Object.keys(line).reduce((o, id) => ({ ...o, [slot(id)]: [...held(id), d[slot(id)]].filter(Boolean).join('\n\n') }), { ...d });
  async function flush() {
    for (const s of sessions()) {
      const w = line[s.id]; if (!w || w.going || w.tried === s.x.at || (s.busy && !s.x.mine)) continue; w.going = true; w.tried = s.x.at; const n = w.list.length, here = () => at.t === 'session' && at.id === s.id;
      const r = await window.live.carry(s.id, w.list.join('\n\n')).catch((e) => ({ ok: false, error: e.message })); w.going = false; if (!r || !r.ok) { if (here()) tell((r && r.error) || 'That didn’t work', true); continue; } // it stays, and is tried again after Claude's next message
      const rest = w.list.slice(n); delete line[s.id]; if (rest.length) line[r.id] = { list: rest }; save(); if (here()) { if (r.copy) { go({ t: 'session', id: r.id }); tell('It carries on in this copy. The first one stays as it was.'); } else draw(); }
    }
  }
  // True when the key was for the box itself.
  function key(e) {
    if (e.isComposing || e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return false; const did = (x = true) => { if (x) e.preventDefault(); return x; }, d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (list) { if (d) { mark(sel + d); return did(); } if (e.key === 'Escape') { closed = q.value.slice(0, q.selectionStart); hide(); e.stopPropagation(); return did(); } if (e.key === 'Tab' || e.key === 'Enter') { if (e.key === 'Enter' && list[sel].whole === q.value) { hide(); return false; } pick(sel); return did(); } return false; }
    if (d) return did(back(d < 0)); if (e.key === 'Tab' && !q.value && !tipOn()) { const s = current(); if (s && asked === keyOf(s) && !(asked in tips)) { want = asked; return did(); } } return false; // Tab before the suggestion is there takes it as soon as it is
  }
  return { tip, look, key, hold, held, unhold, keep, flush, reset: () => { seq++; past = null; closed = ''; hide(); }, hide };
})();
