'use strict';
const ORDER = [['talk', 'Talk to Claude'], ['yes', 'Your yes'], ['work', 'Agents'], ['board', 'Tasks'], ['p1', 'Project 1'], ['p2', 'Project 2'], ['p3', 'Project 3'], ['p4', 'Project 4'], ['notes', 'Decisions'], ['music', 'Music'], ['stats', 'Tokenling']];
const main = document.getElementById('cards'), off = document.getElementById('off'), frames = {}, last = {}; let cols = [], es;
for (const [c, name] of ORDER) { const f = document.createElement('iframe'); f.src = '/index.html?card=' + c; f.title = name; f.allow = 'microphone; autoplay; screen-wake-lock'; f.style.height = '300px'; frames[c] = f; f.onload = () => { for (const ch in last) tell(f, ch); }; }
const tell = (f, ch) => f.contentWindow && f.contentWindow.postMessage({ ch, d: last[ch] }, location.origin);
// Only what is going on: a card with nothing to say steps aside until it has. It stays loaded, so it is right when it comes back.
const BUSY = ['heard', 'planned', 'working', 'qa', 'waiting'], quiet = (c, s) => (c === 'yes' ? !s.approvals.length && !(s.needs || []).length : c === 'notes' ? !s.decisions.length : /^p\d$/.test(c) ? !(s.projects[c[1] - 1] && (s.projects[c[1] - 1].tasks.some((t) => BUSY.includes(t.stage)) || s.projects[c[1] - 1].folders.some((f) => (f.chats || []).some((x) => ['working', 'waiting'].includes(x.state))))) : false);
function sift() { for (const [c] of ORDER) { const away = c === 'music' ? !(last.media && last.media.has) : last.data ? quiet(c, last.data) : !['talk', 'work', 'board'].includes(c); frames[c].classList.toggle('away', away); frames[c].inert = away; } }
// Cards never move to another column once placed: moving a frame would reload it and cut a call.
function lay() { const n = innerWidth >= 1180 ? 3 : innerWidth >= 700 ? 2 : 1; if (cols.length === n) return; cols = Array.from({ length: n }, () => document.createElement('div')); ORDER.forEach(([c], i) => cols[i % n].append(frames[c])); main.replaceChildren(...cols); }
addEventListener('message', (e) => { if (e.origin !== location.origin || !e.data) return; if (e.data.height && frames[e.data.card]) frames[e.data.card].style.height = e.data.height + 'px'; if (e.data.go && frames[e.data.go]) frames[e.data.go].scrollIntoView({ behavior: matchMedia('(prefers-reduced-motion:reduce)').matches ? 'auto' : 'smooth', block: 'start' }); });
const got = (ch, d) => { last[ch] = d; Object.values(frames).forEach((f) => tell(f, ch)); if (ch === 'data' || ch === 'media') sift(); };
// What changed while the phone was asleep is fetched each time the line comes back.
const fresh = async () => { for (const [ch, p] of [['data', 'get'], ['asked', 'asknow']]) try { const r = await fetch('/api/' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' }); if (r.ok) got(ch, await r.json()); } catch {} };
function link() { es = new EventSource('/events'); for (const ch of ['data', 'media', 'usage', 'asked']) es.addEventListener(ch, (e) => got(ch, JSON.parse(e.data))); es.onopen = () => { off.hidden = true; fresh(); }; es.onerror = () => { off.hidden = false; if (es.readyState === 2) setTimeout(link, 4000); }; }
sift(); lay(); addEventListener('resize', lay); link();
