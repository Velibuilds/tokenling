'use strict';
// The same pages, talking to Rust instead of Electron. A widget inside the window talks through the window it is in.
(() => {
  const top = window === parent, T = top ? window.__TAURI__ : parent.__TAURI__; if (!T) return;
  const q = new URLSearchParams(location.search), file = location.pathname.split('/').pop(), me = file.startsWith('window') ? 'window' : file.startsWith('wall') ? 'wall' : file.startsWith('pick') ? 'pick' : q.get('card') || 'yes', mac = /Mac/.test(navigator.platform);
  const call = (f, ...a) => T.core.invoke('live', { f, a: a.map((x) => (x === undefined ? null : x)), from: me }), ask = (f) => (...a) => call(f, ...a), tell = (f) => (...a) => { call(f, ...a).catch((e) => console.error(f + ':', e)); };
  // News comes in once for each window, and goes to every page in it that wants it.
  const mine = new Map(), news = (o) => { if (o.to.includes(me) || (me === 'window' && o.to.includes('claude'))) for (const cb of mine.get(o.ch) || []) cb(o.d); }, on = (ch) => (cb) => { mine.set(ch, [...(mine.get(ch) || []), cb]); };
  if (top) { window.__pages = new Set([news]); T.webviewWindow.getCurrentWebviewWindow().listen('live', (e) => { for (const f of [...window.__pages]) try { f(e.payload); } catch (x) { console.error(x); } }); } else { const l = parent.__pages; l.add(news); addEventListener('pagehide', () => l.delete(news)); }
  const b64 = (f) => new Promise((ok, no) => { const r = new FileReader(); r.onload = () => ok(String(r.result).split(',')[1] || ''); r.onerror = () => no(r.error); r.readAsDataURL(f); });
  const live = { addFile: async (to, f) => { if (typeof f === 'string') return call('addFile', to, f); if (f.size > 50 << 20) return { ok: false, error: 'That file is over 50 MB' }; let d; try { d = await b64(f); } catch { return { ok: false, error: 'Drop a file, not a folder' }; } return call('addFile', to, f.name || 'picture.png', d); } };
  for (const f of ['get', 'answer', 'reason', 'demo', 'me', 'usage', 'ask', 'pickFiles', 'dictate', 'askNow', 'channels', 'oldChats', 'oldChat', 'oldNotes', 'oldNote', 'talk', 'talkPicture', 'talkChange', 'talkFiles', 'talkFile', 'talkOpen', 'talkTip', 'talkCommands', 'carry', 'bringChats', 'unfinished', 'bring', 'newProject', 'addProject', 'ready', 'picture', 'task', 'stopTask', 'amend', 'carryOn', 'reopen', 'undo', 'forget', 'lessons', 'login', 'readAgain', 'channelDo', 'projectDo', 'phone', 'wall', 'docs', 'openDoc', 'looks', 'pickLook', 'said', 'askClear', 'askBack', 'drafts', 'team', 'meetings', 'meeting', 'newChannel', 'widgets', 'content', 'contentDo', 'contentPicture', 'contentResults', 'grow', 'growDo', 'repeats', 'repeatDo']) live[f] = ask(f);
  for (const f of ['openFolder', 'height', 'dropWaiting', 'openWeb', 'askStop', 'carryStop', 'openDocs', 'openClient', 'openChannel', 'call', 'openPaper', 'closeMe', 'openYes', 'media', 'openProject', 'openLink', 'phoneStep', 'removeDevice', 'openWall', 'seenChannel', 'widget', 'openMenu']) live[f] = tell(f);
  for (const [f, ch] of Object.entries({ onAsk: 'asked', onChannels: 'channels', onChannel: 'chan', onOld: 'old-news', onPhone: 'phone', onWidgets: 'widgets', onSize: 'size', onLook: 'look', onGo: 'go', onData: 'data', onMe: 'me', onMedia: 'media', onUsage: 'usage' })) live[f] = on(ch);
  for (const f of ['openOrca', 'orcaLater', 'orcaShow']) live[f] = () => {}; live.orcaReply = () => Promise.resolve({ ok: false, error: 'Not in this version' }); window.live = live;

  // A right-click opens Tokening's own menu. On text you can copy, the usual one.
  const text = (e) => /^(INPUT|TEXTAREA)$/.test(e.target.tagName) || (['window', 'wall'].includes(me) && String(getSelection()));
  addEventListener('contextmenu', (e) => { if (text(e) || e.defaultPrevented) return; e.preventDefault(); if (me !== 'pick') live.openMenu(); });
  // Keys that belong to a browser and not to an app.
  addEventListener('keydown', (e) => { const k = e.key.toLowerCase(), c = e.ctrlKey || e.metaKey; if (/^f(3|5|7)$/.test(k) || (c && ['r', 'p', 'g', 'j', 'u', 's', '+', '-', '=', '0'].includes(k)) || (c && k === 'f' && me !== 'window')) e.preventDefault(); });
  addEventListener('wheel', (e) => { if (e.ctrlKey) e.preventDefault(); }, { passive: false }); for (const x of ['dragover', 'drop']) addEventListener(x, (e) => e.preventDefault());
  // Links and pictures aren't dragged out of the window, and a card moves when you drag it by any quiet spot.
  if (!top || me === 'wall' || me === 'pick') return;
  const quiet = (t) => !t.closest('button,input,textarea,select,a,pre,label,summary,[role=button],[tabindex],.nodrag'), grip = (t) => t instanceof Element && quiet(t) && (me === 'window' ? t.closest('.bar,header') : t.closest('#card'));
  addEventListener('mousedown', (e) => { if (e.button || !grip(e.target)) return; e.preventDefault(); if (document.activeElement) document.activeElement.blur(); if (me === 'window' && e.detail === 2) tell('full')(); else tell('drag')(); });
  if (me !== 'window' || mac) return;
  // Windows leaves the window's own buttons to the page here, so they fit the header.
  addEventListener('DOMContentLoaded', () => {
    const P = { small: 'M0 5h10', full: 'M.5.5h9v9h-9z', back: 'M.5 2.5h7v7h-7zM2.5 2.5v-2h7v7h-2', shut: 'M0 0l10 10M10 0L0 10' }, box = document.createElement('div'); box.id = 'own'; box.setAttribute('role', 'group'); box.setAttribute('aria-label', 'Window');
    const draw = (b, k) => { b.innerHTML = '<svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" aria-hidden="true"><path d="' + P[k] + '"/></svg>'; }, max = (f) => { draw(box.children[1], f ? 'back' : 'full'); box.children[1].setAttribute('aria-label', f ? 'Restore' : 'Maximize'); };
    for (const [k, n] of [['small', 'Minimize'], ['full', 'Maximize'], ['shut', 'Close']]) { const b = document.createElement('button'); b.type = 'button'; b.tabIndex = -1; b.className = k; b.setAttribute('aria-label', n); draw(b, k); b.onclick = tell(k); box.append(b); }
    const css = document.createElement('style'); css.textContent = '#own{position:fixed;top:0;right:0;z-index:50;display:flex}#own button{all:unset;width:46px;height:46px;display:grid;place-items:center;color:#b4b2a8}#own svg{width:10px;height:10px;stroke-width:1}#own button:hover{background:#ffffff14;color:#f0eee6}#own button.shut:hover{background:#c42b1c;color:#fff}'; document.head.append(css); document.body.append(box);
    on('full')(max); call('isFull').then(max);
  });
})();
