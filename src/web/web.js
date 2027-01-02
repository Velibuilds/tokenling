'use strict';
// On a phone or tablet the cards talk to the PC through this instead of the desktop app.
if (!window.live) {
  document.documentElement.classList.add('web'); const subs = {}, last = {};
  const post = async (p, a) => { const r = await fetch('/api/' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(a || {}) }); if (r.status === 401) { top.location.reload(); throw new Error('Pair first'); } return r.json(); };
  const on = (ch) => (cb) => { (subs[ch] = subs[ch] || []).push(cb); if (last[ch]) cb(last[ch]); };
  window.addEventListener('message', (e) => { if (e.origin !== location.origin || !e.data || !e.data.ch) return; last[e.data.ch] = e.data.d; (subs[e.data.ch] || []).forEach((f) => f(e.data.d)); });
  window.live = { get: () => post('get'), answer: (id, choice, text) => post('answer', { id, choice, note: text }), demo: () => Promise.resolve(), openFolder: () => {}, height: (h) => parent.postMessage({ height: h, card: new URLSearchParams(location.search).get('card') }, location.origin),
    me: () => post('me'), usage: () => post('usage'), ask: (q, spoken, to) => post('ask', { q, spoken, to }), askNow: () => post('asknow'), askStop: (to) => post('askstop', { to }), askClear: (to) => post('askclear', { to }), channels: () => post('channels').then((list) => ({ list, open: '' })), openChannel: (id) => parent.postMessage({ go: 'chan', open: id }, location.origin), onChannels: on('channels'), onChannel: on('chan'), onAsk: on('asked'), go: (card) => parent.postMessage({ go: card }, location.origin), call: () => {}, media: (c) => post('media', { c }), openProject: () => {},
    picture: (id) => post('picture', { id }), contentPicture: (id, n) => post('contentpicture', { id, n }), task: (project, dir, text) => post('task', { project, dir, text }), stopTask: (id) => post('stop', { id }), carryOn: (id) => post('carryon', { id }), reopen: (id) => post('reopen', { id }), openLink: (u) => window.open(u, '_blank', 'noopener'), openOrca: () => post('orca'), orcaReply: (id, text) => post('orcareply', { id, text }), orcaLater: (id) => post('orcalater', { id }), 
    phone: () => Promise.resolve({}), phoneStep: () => {}, removeDevice: () => {}, onData: on('data'), onMe: on('me'), onMedia: on('media'), onUsage: on('usage'), onPhone: on('phone') };
  if (parent !== window && parent.live && parent.live.reason) window.live.reason = (id, note) => post('reason', { id, note }); // only the Rust version can add a reason to a No
}
