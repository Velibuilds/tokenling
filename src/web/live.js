'use strict';
// The one window on a phone or tablet: the same page as on the computer, talking to it over the phone link. It runs before the page is drawn.
{
  const root = document.documentElement; root.classList.add('phone'); try { sessionStorage.removeItem('asked'); } catch {} if (/^(glass|liquid|paper)$/.test(root.dataset.look || '')) root.dataset.tint = root.dataset.look; root.dataset.look = 'window'; const last = {}, subs = {}, ALL = { yes: 'Your yes', work: 'Agents', talk: 'Talk', clients: 'Clients', notes: 'Decisions', music: 'Music', stats: 'Usage' };
  const GONE = 'Can’t reach your computer', on = (ch) => (cb) => { (subs[ch] = subs[ch] || []).push(cb); }, say = (ch, d) => (subs[ch] || []).forEach((f) => f(d)), keep = (k, v) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch {} }, kept = (k, or) => { try { return JSON.parse(localStorage.getItem(k)) || or; } catch { return or; } };
  const post = async (p, a) => { let r; try { r = await fetch('/api/' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(a || {}) }); } catch { throw new Error(GONE); } if (r.status === 401) { location.reload(); throw new Error('Pair first'); } const v = await r.json(); if (!r.ok) throw new Error((v && v.error) || GONE); return v; }, quiet = (p, a) => { post(p, a).catch(() => {}); };
  const me = (m) => ({ ...m, call: 'idle', status: '', fix: '' });
  // The widgets. Your yes, decisions and music come and go by themselves, the rest is your choice and stays on this device.
  let mine = kept('widgets', { work: true, talk: true }), auto = {}, was = '';
  const widgets = () => ({ all: ALL, list: Object.keys(ALL).filter((c) => (c in mine ? mine[c] : auto[c])) }), shift = () => { const w = widgets(), k = w.list.join(); if (k !== was) { was = k; say('widgets', w); } };
  const pick = () => new Promise((ok) => { const i = document.createElement('input'); i.type = 'file'; i.multiple = true; i.onchange = () => ok({ ok: true, list: [...i.files] }); i.oncancel = () => ok({ ok: true, list: [] }); i.click(); });
  const b64 = (f) => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(String(r.result).split(',')[1] || ''); r.onerror = () => no(new Error('That file can’t be read')); r.readAsDataURL(f); });
  window.live = {
    looks: () => post('looks'), pickLook: (l) => post('picklook', { look: l }), onLook: on('look'),
    get: () => post('get'), me: () => post('me').then(me), usage: () => post('usage'), channels: () => post('channels').then((list) => ({ list, open: '' })), widgets: () => Promise.resolve(widgets()), said: (id, n) => post('said', { id, n }), answer: (id, choice, note) => post('answer', { id, choice, note }), reason: (id, note) => post('reason', { id, note }), picture: (id) => post('picture', { id }),
    ask: async (q, spoken, to, files) => { const r = await post('ask', { q, spoken, to, files }); if (r.ok === false) throw new Error(r.error); return true; }, askNow: () => post('asknow'), askStop: (to) => quiet('askstop', { to }), askClear: (to) => post('askclear', { to }), askBack: (id) => post('askback', { id }).then((r) => !!r.ok), dropWaiting: (id, i, q) => quiet('drop', { id, i, q }), seenChannel: (id) => quiet('seen', { id }),
    newChannel: (name) => post('newchannel', { name }), newProject: (name) => post('newproject', { name }), ready: (name) => post('ready', { name }), stopTask: (id) => post('stop', { id }), carryOn: (id) => post('carryon', { id }), reopen: (id) => post('reopen', { id }), undo: (id) => post('undo', { id }), amend: (id, text) => post('amend', { id, text }),
    // A job for a project goes straight to an agent, so putting it on the list first is not needed.
    wall: async (o) => (o.do === 'add' ? { ok: true, id: o.text } : post('task', { project: o.project, dir: '', text: o.id })), unfinished: () => Promise.resolve({ ok: true, list: [] }),
    pickFiles: pick, addFile: async (to, f) => { if (f.size > 15 << 20) return { ok: false, error: 'From here a file can be up to 15 MB' }; return post('addfile', { to, name: f.name || 'picture.png', data: await b64(f) }); },
    drafts: async (d) => { if (!d) return kept('drafts', {}); keep('drafts', d); }, widget: (c, up) => { if (!(c in ALL)) return; if (c in auto && up === !!auto[c]) delete mine[c]; else mine[c] = !!up; keep('widgets', mine); shift(); },
    call: () => { window.live.widget('talk', true); say('go', { t: 'widget', id: 'talk' }); }, openWeb: (u) => { if (/^https?:/i.test(u)) window.open(u, '_blank', 'noopener'); }, orcaReply: () => Promise.resolve({ ok: false, error: 'Not in this version' }), orcaLater: () => {}, orcaShow: () => {}, openMenu: () => {},
    onData: on('data'), onChannels: on('channels'), onMe: on('me'), onWidgets: on('widgets'), onSize: on('size'), onGo: on('go'), onOld: on('old'),
  };
  // The side panel and the lists in the message box belong to Claude Code chats, and those open only on the computer.
  const not = () => {}; window.Side = { about: not, state: { off: {}, named: {}, pins: {} } }; window.Box = { flush: not, held: () => [], keep: (d) => d, tip: () => '', key: () => false, look: not, hide: not, reset: not };
  // The news goes to the page and to every widget in it.
  const frames = () => [...document.querySelectorAll('iframe')], tell = (f, ch) => f.contentWindow && f.contentWindow.postMessage({ ch, d: last[ch] }, location.origin);
  const got = (ch, d) => { last[ch] = d; frames().forEach((f) => tell(f, ch)); if (ch === 'data') auto = { ...auto, yes: !!((d.approvals || []).length + (d.needs || []).length), notes: !!(d.decisions || []).length }; if (ch === 'media') auto = { ...auto, music: !!(d && d.has) }; say(ch, d); if (ch === 'data' || ch === 'media') shift(); };
  addEventListener('load', (e) => { if (e.target instanceof HTMLIFrameElement) for (const ch in last) tell(e.target, ch); }, true);
  addEventListener('message', (e) => { const d = e.data; if (e.origin !== location.origin || !d) return; if (d.height && d.card) say('size', { card: d.card, h: d.height + 10 }); if (d.open) say('go', { t: 'chat', id: String(d.open) }); else if (d.go) say('go', { t: 'widget', id: String(d.go) }); });
  const off = (x) => { const p = document.getElementById('off'); if (p) p.hidden = !x; };
  // What changed while the phone was asleep is fetched each time the line comes back.
  const fresh = async () => { for (const [ch, p] of [['data', 'get'], ['asked', 'asknow'], ['channels', 'channels']]) try { got(ch, await post(p)); } catch {} };
  let es; const link = () => { if (es) es.close(); es = new EventSource('/events'); for (const ch of ['data', 'media', 'usage', 'asked', 'channels']) es.addEventListener(ch, (e) => got(ch, JSON.parse(e.data))); es.addEventListener('look', (e) => say('look', JSON.parse(e.data))); es.onopen = () => { off(false); fresh(); window.live.looks().then((r) => say('look', r.now)).catch(() => {}); }; es.onerror = () => { off(true); if (es.readyState === 2) setTimeout(() => { quiet('me'); link(); }, 4000); }; }; addEventListener('DOMContentLoaded', () => setTimeout(link, 0));
  // On an iPhone the keyboard lies over the page. The page gets as tall as what is left.
  const v = window.visualViewport; if (v) { const fit = () => { root.style.setProperty('--h', v.height + 'px'); root.classList.toggle('kb', v.height < 520 && innerWidth <= 820 && screen.height > 600 && v.height < screen.height * .75); scrollTo(0, 0); }; v.addEventListener('resize', fit); fit(); }
}
