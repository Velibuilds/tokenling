'use strict';
// Runs before the page is drawn: which look it is, and what that means for the colors and drawings made in code.
{
  const h = document.documentElement, q = new URLSearchParams(location.search), l = (q.get('look') === 'window' && 'window') || h.dataset.look || q.get('look') || 'pixel';
  // Inside the one window the look only changes the colors. A widget takes them from the window around it.
  if (l === 'window') { let t = ''; try { t = parent !== window ? parent.document.documentElement.dataset.tint : h.classList.contains('phone') ? h.dataset.tint : localStorage.getItem('tint'); } catch {} if (/^(glass|liquid|paper)$/.test(t || '')) h.dataset.tint = t; }
  if (/^(glass|liquid|paper|window)$/.test(l)) { h.dataset.look = l; h.classList.add('smooth'); if (q.get('frost')) h.classList.add('frost'); if (l === 'window' && q.get('card')) h.classList.add('slim'); } // slim: as narrow as on a phone
}
// The pixel colors, and what each one is in the other looks.
const TONES = {
  glass: { '#d97757': '#9ad7f5', '#b85c3a': '#5fa9cf', '#8a432b': '#3c7899', '#5d3324': '#2f5b74', '#e68a6b': '#c3e9fb', '#a5705a': '#7e9fb0', '#6e4636': '#54707e', '#cfcdbf': '#c9d6df', '#8f8c80': '#93a5b2', '#f0eee6': '#f7fafc', '#6e6c64': '#8d9ba7', '#4a4842': '#5f6c77', '#141413': '#0c1a24' },
  liquid: { '#d97757': '#2f7df6', '#b85c3a': '#1a5fd0', '#8a432b': '#12479f', '#5d3324': '#8fb4ee', '#e68a6b': '#5b9bff', '#a5705a': '#7f9cc6', '#6e4636': '#5c779f', '#cfcdbf': '#b9c9de', '#8f8c80': '#8fa3bf', '#f0eee6': '#ffffff', '#6e6c64': '#7d8a9b', '#4a4842': '#5b6777', '#141413': '#0b1830', '#e8b06a': '#f2a43a', '#b9803f': '#c47a17' },
  paper: { '#d97757': '#ffd84a', '#b85c3a': '#f0b400', '#8a432b': '#ff7e4d', '#5d3324': '#ffd0bb', '#e68a6b': '#ffe58a', '#a5705a': '#cae5f0', '#6e4636': '#9cc9db', '#cfcdbf': '#cae5f0', '#8f8c80': '#9cc9db', '#f0eee6': '#ffffff', '#6e6c64': '#c7c6c4', '#4a4842': '#9b9992', '#141413': '#000000', '#e8b06a': '#ffb0d8', '#b9803f': '#f283bd' },
};
const lookOf = (e) => ((d) => d.tint || d.look || 'pixel')((e && e.dataset ? e : document.documentElement).dataset);
const tone = (hex, l = lookOf()) => (TONES[l] && TONES[l][hex]) || hex;
// Pixel drawings made smooth: every step doubles the size and rounds the corners off (Scale2x).
function round(grid, times) {
  for (; times > 0; times--) { const H = grid.length, W = grid[0].length, at = (y, x) => (grid[y] && grid[y][x]) || '.', out = [];
    for (let y = 0; y < H; y++) { const a = [], b = []; for (let x = 0; x < W; x++) { const p = at(y, x), u = at(y - 1, x), d = at(y + 1, x), l = at(y, x - 1), r = at(y, x + 1); if (u !== d && l !== r) { a.push(l === u ? l : p, u === r ? r : p); b.push(l === d ? l : p, d === r ? r : p); } else { a.push(p, p); b.push(p, p); } } out.push(a, b); } grid = out; }
  return grid;
}
if (typeof module !== 'undefined') module.exports = { TONES, tone, round };
