'use strict';
// Letters map to the PixelWidgets palette. Drawn for these cards, same style as its bubble and cassette.
const PAL = { c: '#d97757', r: '#8a432b', b: '#cfcdbf', w: '#f0eee6', g: '#6e6c64', k: '#141413', d: '#b85c3a' };
const SPRITES = {
  // an envelope that is waiting for an answer
  letter: `cccccccccccccc
cwwwwwwwwwwwwc
cbwwwwwwwwwwbc
cwbwwwwwwwwbwc
cwwbwwwwwwbwwc
cwkwbbwwbbwkwc
cwkwwwbbwwwkwc
cwwwwwwwwwwwwc
cwwwwkwwkwwwwc
cwwwwwkkwwwwwc
cccccccccccccc
dddddddddddddd`,
  // the same letter, happy and asleep
  calm: `cccccccccccccc
cwwwwwwwwwwwwc
cbwwwwwwwwwwbc
cwbwwwwwwwwbwc
cwwbwwwwwwbwwc
cwwwbbwwbbwwwc
cwkkwwbbwwkkwc
cwwwwwwwwwwwwc
cwwwwkwwkwwwwc
cwwwwwkkwwwwwc
cccccccccccccc
dddddddddddddd`,
  // a small worker
  bot: `......cc......
......dd......
..cccccccccc..
.cccccccccccc.
.ccwwccccwwcc.
.ccwkccccwkcc.
ccccccccccccccc
.cccckkkkcccc.
.dddddddddddd.
...bb....bb...
..rrr....rrr..
..rrr....rrr..`.replace('ccccccccccccccc', 'cccccccccccccc'),
  // a notebook with a ribbon
  book: `.cccccccccccc.
rcwwwwwwwwwwwc
rcwrrrrrrwccwc
rcwwwwwwwwccwc
rcwrrrrrrwccwc
rcwwwwwwwwcwwc
rcwkkwwwkkwwwc
rcwkkwwwkkwwwc
rcwwwkkkwwwwwc
rcwwwwwwwwwwwc
rcccccccccccc.
.dddddddddddd.`,
  // a folder with papers in it
  files: `..wwwwwwwwww..
..wbbbbbbbbw..
.wwwwwwwwwwww.
.wbbbbbbbbbbw.
cccccc........
ccccccccccccccc
cccccccccccccc
cccckccccckccc
cccckccccckccc
cccccccccccccc
ccccckcccckccc
cccccckkkkcccc
dddddddddddddd`.replace('ccccccccccccccc', 'cccccccccccccc').replace('cccccc........', 'ccccccwwwwwww.'),
  bubble: `..cccccccccc..
.cccccccccccc.
cccccccccccccc
ccckkccccckkcc
ccckkccccckkcc
cccccccccccccc
cccckcccckcccc
ccccckkkkccccc
.dddddddddddd.
..dddddddddd..
...ddd........
...dd.........
...d..........`,
  cassette: `cccccccccccccccccc
cwwwwwwwwwwwwwwwwc
cwrrrrrrrrrrrrrrwc
cwwwwwwwwwwwwwwwwc
cwkkkkkkkkkkkkkkwc
cwkkwwkkkkkkwwkkwc
cwkwkkwkbbkwkkwkwc
cwkwkkwkbbkwkkwkwc
cwkkwwkkkkkkwwkkwc
cwkkkkkkkkkkkkkkwc
cccdddddddddddddcc
ccdkddddkkddddkdcc`,
  phone: `.kkk........
kkkkk.......
kkkkk.......
kkkk........
.kkk........
.kkkk.......
..kkkk...kk.
...kkkkkkkkk
....kkkkkkkk
.....kkkkkkk
.......kkkk.`,
  mprev: `kk....kk
kk...kkk
kk..kkkk
kk.kkkkk
kk.kkkkk
kk..kkkk
kk...kkk
kk....kk`,
  mnext: `kk....kk
kkk...kk
kkkk..kk
kkkkk.kk
kkkkk.kk
kkkk..kk
kkk...kk
kk....kk`,
  pause: `kk..kk
kk..kk
kk..kk
kk..kk
kk..kk
kk..kk
kk..kk
kk..kk`,
  play: `kk....
kkk...
kkkk..
kkkkkk
kkkkkk
kkkk..
kkk...
kk....`,
  down: `kkkkkkk
.kkkkk.
..kkk..
...k...`,
  // project cards
  pack: `....cccccc....
..cccrrrrccc..
cccrrrrrrrrccc
crcccrrrrcccrc
crrrcccccrrrrc
crrrrcwcrrrrrc
ckkrrcwcrrkkrc
ckkrrcwcrrkkrc
crrrrcwcrrrrrc
crrkkkkkkkrrrc
.cccrrrrrrccc.
...cccccccc...`,
  bus: `..............
.cccccccccccc.
cccccccccccccc
cwwwcwwwcwwwwc
cwkwcwwwcwkwwc
cwkwcwwwcwkwwc
cwwwcwwwcwwwwc
cccckkkkcccccc
wccccccccccccw
dddddddddddddd
.gkkg....gkkg.
..gg......gg..`,
  shoe: `..............
.ccc..........
.cccc.........
.cccccc.......
.cckcckcc.....
.cckcckcccc...
.cccccccccccc.
.cckkkkcwcwccc
cccccccccccccc
wwwwwwwwwwwwww
.bbb.bbb.bbbb.
..............`,
  nut: `.....cccc.....
...cccddccc...
..ccccddcccc..
.cccdccddcccc.
.ccccddccdccc.
cckkccddcckkcc
cckkccddcckkcc
ccccccddcccccc
.ccckkkkkkccc.
.ccccdccddccc.
..rrrrrrrrrr..
....rrrrrr....`,
  whale: `...w..w.......
....ww........
....ww......c.
..kkkkkk..c.cc
.kkkkkkkkk.cc.
kkwwkkkkkkkkk.
kkkwkkkkkkkkk.
kkkkkkkkkkkkk.
kwwwwkkkkkkk..
.wwwwwwkkkk...
..wwww.gg.....
.......g......`,
  phonepad: `..cccccccccc..
..cwwwwwwwwc..
..cwwwwwwwwc..
..cwkwwwwkwc..
..cwkwwwwkwc..
..cwwwwwwwwc..
..cwwkwwkwwc..
..cwwwkkwwwc..
..cwwwwwwwwc..
..cwwwwwwwwc..
..ccccrrcccc..
..dddddddddd..`,
  mic: `.....cccc.....
....cccccc....
....ckcckc....
....ckcckc....
..c.cccccc.c..
..c.cckkcc.c..
..c.cccccc.c..
..cc.cccc.cc..
...cc....cc...
....cccccc....
......dd......
....rrrrrr....`,
  // Tokenling: T is its body (color grows with the day), S its shade
  ling: `......S.......
.....TTT......
...TTTTTTTT...
..TTTTTTTTTT..
.TTTTTTTTTTTT.
.TTTkTTTTkTTT.
TTTTkTTTTkTTTT
TTTTTTTTTTTTTT
TTTTTkTTkTTTTT
.TTTTTkkTTTTT.
..SSSSSSSSSS..
...SS....SS...`,
  lingasleep: `..............
..............
..............
......S.......
...TTTTTTTT...
..TTTTTTTTTT..
.TTTTTTTTTTTT.
TTkkkTTTTkkkTT
TTTTTTTTTTTTTT
TTTTTTkkTTTTTT
.SSSSSSSSSSSS.
..............`,
  prev: `..kk\n.kkk\nkkkk\nkkkk\n.kkk\n..kk`,
  next: `kk..\nkkk.\nkkkk\nkkkk\nkkk.\nkk..`,
};
// A one color drawing takes the color of the text around it in the smooth looks, so it is right on any button.
function sprite(name, px, tint, swap = {}, look = lookOf()) {
  const rows = SPRITES[name].split('\n'), c = document.createElement('canvas'), g = c.getContext('2d');
  if (look !== 'pixel') {
    const one = !/[^k.\n]/.test(SPRITES[name]), pens = one || name === 'cassette' ? '' : /^(letter|calm)$/.test(name) ? 'bk' : 'k', raw = rows.map((r) => [...r]), under = raw.map((r, y) => r.map((k, x) => (pens.includes(k) ? [1, 2, 3, 4, 5, 6, 7, 8].flatMap((n) => [r[x - n], r[x + n], (raw[y - n] || [])[x], (raw[y + n] || [])[x]]).find((v) => v && v !== '.' && !pens.includes(v)) || k : k))), grid = round(under, 4); c.width = grid[0].length; c.height = grid.length; grid.forEach((r, y) => r.forEach((k, x) => { const v = swap[k] || PAL[k]; if (v) { g.fillStyle = one ? '#000' : tone(v, look); g.fillRect(x, y, 1, 1); } }));
    // Faces and fine lines are drawn over it as round strokes, or a smile turns into teeth.
    g.lineCap = g.lineJoin = 'round'; g.lineWidth = 16; for (const p of pens) { g.fillStyle = g.strokeStyle = tone(swap[p] || PAL[p], look); const is = (y, x) => (raw[y] || [])[x] === p; raw.forEach((r, y) => r.forEach((k, x) => { if (k !== p) return; const X = x * 16 + 8, Y = y * 16 + 8, to = (y2, x2) => { g.beginPath(); g.moveTo(X, Y); g.lineTo(x2 * 16 + 8 + (x2 === x && y2 === y ? 0.01 : 0), y2 * 16 + 8); g.stroke(); }; to(y, x); if (is(y, x + 1)) to(y, x + 1); if (is(y + 1, x)) to(y + 1, x); if (is(y, x + 1) && is(y + 1, x) && is(y + 1, x + 1)) g.fillRect(X, Y, 16, 16); for (const d of [-1, 1]) if (is(y + 1, x + d) && !is(y, x + d) && !is(y + 1, x)) to(y + 1, x + d); })); }
    const e = one ? document.createElement('i') : c; if (one) { e.className = 'glyph'; e.style.webkitMaskImage = `url(${c.toDataURL()})`; } e.style.width = rows[0].length * px + 'px'; e.style.height = rows.length * px + 'px'; e.setAttribute('aria-hidden', 'true'); return e;
  }
  c.width = rows[0].length; c.height = rows.length; c.style.width = c.width * px + 'px'; c.style.height = c.height * px + 'px'; c.setAttribute('aria-hidden', 'true');
  rows.forEach((r, y) => [...r].forEach((k, x) => { const v = swap[k] || PAL[k]; if (v) { g.fillStyle = tint || v; g.fillRect(x, y, 1, 1); } }));
  return c;
}
// A QR code of an address, for the phone card and for test builds.
function qrPic(url) { const q = qrcode(0, 'M'); q.addData(url); q.make(); const n = q.getModuleCount(), c = document.createElement('canvas'); c.width = c.height = n + 4; const g = c.getContext('2d'); g.fillStyle = '#f0eee6'; g.fillRect(0, 0, n + 4, n + 4); g.fillStyle = '#141413'; for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (q.isDark(y, x)) g.fillRect(x + 2, y + 2, 1, 1); c.setAttribute('role', 'img'); c.setAttribute('aria-label', 'QR code for ' + url); c.className = 'qr'; return c; }
