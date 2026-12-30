'use strict';
const ORDER = [['yes', 'Your yes'], ['talk', 'Talk to Claude'], ['work', 'The work'], ['p1', 'Project 1'], ['p2', 'Project 2'], ['p3', 'Project 3'], ['p4', 'Project 4'], ['notes', 'Decisions'], ['music', 'Music'], ['stats', 'Tokenling'], ['orca', 'Orca']];
const main = document.getElementById('cards'), off = document.getElementById('off'), frames = {}, last = {}; let cols = [], es;
for (const [c, name] of ORDER) { const f = document.createElement('iframe'); f.src = '/index.html?card=' + c; f.title = name; f.allow = 'microphone; autoplay; screen-wake-lock'; f.dataset.h = 300; f.style.height = '300px'; frames[c] = f; f.onload = () => { for (const ch in last) tell(f, ch); }; }
const tell = (f, ch) => f.contentWindow && f.contentWindow.postMessage({ ch, d: last[ch] }, location.origin);
// Cards never move to another column once placed: moving a frame would reload it and cut a call.
function lay() { const n = innerWidth >= 1180 ? 3 : innerWidth >= 700 ? 2 : 1; if (cols.length === n) return; cols = Array.from({ length: n }, () => document.createElement('div')); ORDER.forEach(([c], i) => cols[i % n].append(frames[c])); main.replaceChildren(...cols); }
addEventListener('message', (e) => { if (e.origin === location.origin && e.data && e.data.height && frames[e.data.card]) frames[e.data.card].style.height = e.data.height + 'px'; });
function link() { es = new EventSource('/events'); for (const ch of ['data', 'media', 'usage']) es.addEventListener(ch, (e) => { last[ch] = JSON.parse(e.data); Object.values(frames).forEach((f) => tell(f, ch)); }); es.onopen = () => { off.hidden = true; }; es.onerror = () => { off.hidden = false; if (es.readyState === 2) setTimeout(link, 4000); }; }
lay(); addEventListener('resize', lay); link();
