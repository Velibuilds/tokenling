'use strict';
const { contextBridge, ipcRenderer } = require('electron');
contextBridge.exposeInMainWorld('voice', { tell: (o) => ipcRenderer.send('voice', o), on: (f) => ipcRenderer.on('voice', (_e, o) => f(o)) });
