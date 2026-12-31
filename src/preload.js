'use strict';
const { contextBridge, ipcRenderer } = require('electron');
const on = (ch) => (cb) => ipcRenderer.on(ch, (_e, d) => cb(d));
contextBridge.exposeInMainWorld('live', {
  get: () => ipcRenderer.invoke('get'), answer: (id, choice, note) => ipcRenderer.invoke('answer', id, choice, note),
  demo: (v) => ipcRenderer.invoke('demo', v), openFolder: () => ipcRenderer.send('open'), height: (h) => ipcRenderer.send('height', h),
  me: () => ipcRenderer.invoke('me'), usage: () => ipcRenderer.invoke('usage'),
  ask: (q, _spoken, to) => ipcRenderer.invoke('ask', q, to), askNow: () => ipcRenderer.invoke('ask-now'), askStop: (to) => ipcRenderer.send('ask-stop', to), askClear: (to) => ipcRenderer.send('ask-clear', to), onAsk: on('asked'), channels: () => ipcRenderer.invoke('channels'), openDocs: (id) => ipcRenderer.send('open-docs', id), openClient: (c, p) => ipcRenderer.send('open-client', c, p), openChannel: (id) => ipcRenderer.send('open-channel', id), onChannels: on('channels'), onChannel: on('chan'), call: () => ipcRenderer.send('call'),
  picture: (id) => ipcRenderer.invoke('picture', id), openPaper: (id, what) => ipcRenderer.send('open-paper', id, what), closeMe: () => ipcRenderer.send('close-me'), openYes: () => ipcRenderer.send('open-yes'),
  media: (c) => ipcRenderer.send('media', c), openProject: (p) => ipcRenderer.send('open-project', p),
  task: (p, d, t) => ipcRenderer.invoke('task', p, d, t), stopTask: (id) => ipcRenderer.invoke('stop-task', id), amend: (id, t) => ipcRenderer.invoke('amend', id, t), carryOn: (id) => ipcRenderer.invoke('carry-on', id), openLink: (u) => ipcRenderer.send('open-link', u), openOrca: () => ipcRenderer.send('open-orca'), orcaReply: (id, text) => ipcRenderer.invoke('orca-reply', id, text), orcaLater: (id) => ipcRenderer.send('orca-later', id), orcaShow: (id) => ipcRenderer.send('orca-show', id), callLang: () => ipcRenderer.send('call-lang'),
  phone: () => ipcRenderer.invoke('phone'), phoneStep: () => ipcRenderer.send('phone-step'), removeDevice: (id) => ipcRenderer.send('remove-device', id), onPhone: on('phone'),
  wall: (o) => ipcRenderer.invoke('wall', o), docs: () => ipcRenderer.invoke('docs'), openDoc: (f, what) => ipcRenderer.invoke('open-doc', f, what), looks: () => ipcRenderer.invoke('looks'), pickLook: (l) => ipcRenderer.invoke('pick-look', l), openWall: () => ipcRenderer.send('open-wall'),
  said: (id) => ipcRenderer.invoke('said', id), meetings: (q) => ipcRenderer.invoke('meetings', q), meeting: (id) => ipcRenderer.invoke('meeting', id), newChannel: (n) => ipcRenderer.invoke('new-channel', n), seenChannel: (id) => ipcRenderer.send('seen-channel', id), widgets: () => ipcRenderer.invoke('widgets'), widget: (c, on) => ipcRenderer.send('widget', c, on), openMenu: () => ipcRenderer.send('open-menu'), onWidgets: on('widgets'), onSize: on('size'), onGo: on('go'),
  onData: on('data'), onMe: on('me'), onMedia: on('media'), onUsage: on('usage'),
});
