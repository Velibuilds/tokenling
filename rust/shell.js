'use strict';
// The same cards, talking to Rust instead of Electron.
if (window.__TAURI__) {
  const { invoke } = window.__TAURI__.core, on = (ch) => (cb) => window.__TAURI__.event.listen(ch, (e) => cb(e.payload)), soon = () => Promise.resolve({ ok: false, error: 'Not in the Rust version yet' });
  window.live = { get: () => invoke('get'), answer: (id, choice, note) => invoke('answer', { id, choice, note: note || '' }), demo: (on2) => invoke('demo', { on: !!on2 }), openFolder: () => invoke('open_folder'), height: (h) => invoke('height', { h }),
    me: () => invoke('me'), usage: () => Promise.resolve({ error: 'Not in the Rust version yet' }), ask: (q) => invoke('ask', { q }), project: () => invoke('project_menu'), call: () => invoke('call'), media: (c) => invoke('media', { c }), openProject: () => {},
    task: soon, stopTask: soon, openLink: () => {}, openOrca: () => invoke('open_orca'), phone: () => Promise.resolve({ tail: 'ready', devices: [], error: 'Not in the Rust version yet' }), phoneStep: () => {}, removeDevice: () => {}, talk: soon, endTalk: soon,
    onData: on('data'), onMe: on('me'), onMedia: on('media'), onUsage: on('usage'), onPhone: on('phone') };
  addEventListener('mousedown', (e) => { if (e.button === 0 && !e.target.closest('button,input,textarea,select,pre,.nodrag')) invoke('drag'); });
  addEventListener('contextmenu', (e) => { e.preventDefault(); invoke('card_menu'); });
}
