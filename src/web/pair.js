'use strict';
const $ = (i) => document.getElementById(i); if (Math.min(screen.width, screen.height) >= 600) $('n').value = 'My tablet';
// Opened from the home screen or from another app, some phones hold the key back the first time. Asking once from here brings it out.
let once = ''; try { once = sessionStorage.getItem('asked'); sessionStorage.setItem('asked', '1'); } catch { once = '1'; }
if (!once) fetch('/api/me', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{}' }).then((r) => { if (r.ok) location.replace('/'); }).catch(() => {});
$('f').onsubmit = async (e) => { e.preventDefault(); $('m').textContent = ''; try { const r = await fetch('/api/pair', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: $('c').value.replace(/\D/g, ''), name: $('n').value }) }), d = await r.json(); if (d.ok) location.reload(); else $('m').textContent = d.error; } catch { $('m').textContent = 'Can’t reach your computer'; } };
