'use strict';
const $ = (i) => document.getElementById(i); if (Math.min(screen.width, screen.height) >= 600) $('n').value = 'My tablet';
$('f').onsubmit = async (e) => { e.preventDefault(); $('m').textContent = ''; try { const r = await fetch('/api/pair', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: $('c').value.replace(/\D/g, ''), name: $('n').value }) }), d = await r.json(); if (d.ok) location.reload(); else $('m').textContent = d.error; } catch { $('m').textContent = 'Can’t reach your computer'; } };
