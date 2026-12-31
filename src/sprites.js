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
function sprite(name, px, tint, swap = {}) {
  const rows = SPRITES[name].split('\n'), c = document.createElement('canvas'), g = c.getContext('2d');
  c.width = rows[0].length; c.height = rows.length; c.style.width = c.width * px + 'px'; c.style.height = c.height * px + 'px'; c.setAttribute('aria-hidden', 'true');
  rows.forEach((r, y) => [...r].forEach((k, x) => { const v = swap[k] || PAL[k]; if (v) { g.fillStyle = tint || v; g.fillRect(x, y, 1, 1); } }));
  return c;
}
