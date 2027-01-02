// The templates. Every one turns a slide into HTML on a board 1080 wide. All words go through esc: nothing in a post can become code.
const P = JSON.parse(document.getElementById('post').textContent), W = 1080, B = 1190, R = 130;
const SIDE = { en: ['Before', 'After'], tr: ['Önce', 'Sonra'], ar: ['قبل', 'بعد'] }[P.lang];
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`), rich = (s) => esc(s).replace(/\*([^*]+)\*/g, '<em>$1</em>').replace(/\n/g, '<br>');
/* A flat ribbon along these points. At every turn it folds over, so the next leg shows its other side. */
function ribbon(pts, w = R, side = 0) {
  const dir = pts.slice(1).map((p, i) => { const x = p[0] - pts[i][0], y = p[1] - pts[i][1], l = Math.hypot(x, y); return [x / l, y / l]; });
  return dir.map((d, i) => {
    const n = [-d[1], d[0]], cut = (k) => (k === 0 ? n : k === dir.length ? n : [dir[k - 1][0] + dir[k][0], dir[k - 1][1] + dir[k][1]]);
    const at = (k, s) => { const c = cut(k), p = pts[k], o = [p[0] + n[0] * s * w / 2, p[1] + n[1] * s * w / 2], t = ((p[0] - o[0]) * c[1] - (p[1] - o[1]) * c[0]) / (d[0] * c[1] - d[1] * c[0]); return `${(o[0] + d[0] * t).toFixed(1)},${(o[1] + d[1] * t).toFixed(1)}`; };
    return `<polygon points="${at(i, -1)} ${at(i + 1, -1)} ${at(i + 1, 1)} ${at(i, 1)}" fill="var(--${(i + side) % 2 ? 'back' : 'front'})"/>`;
  }).join('');
}
const svg = (s, h = 1350) => `<svg viewBox="0 0 ${W} ${h}">${s}</svg>`, band = ribbon([[-9, B], [W + 9, B]]);
/* fit: the largest type size. It shrinks until the words are inside the box, and never below the smallest one. */
const F = (words, name, style, max, min, cls = 'h') => (words ? `<div class="${cls}" data-fit="${max}" data-min="${min}" data-name="${name}" style="${style}">${rich(words)}</div>` : '');
const name = (y = B - R / 2) => `<div class="name" style="top:${y}px">${esc(P.name)}</div>`;
/* A step's number is folded out of a piece of the same ribbon. */
function digit(c, l, r, t, b, w) {
  const m = (t + b) / 2, e = w / 2, f = (...p) => ribbon(p, w), g = (...p) => ribbon(p, w, 1), ring = () => g([l, m], [l, t], [r, t], [r, b], [l, b], [l, m]);
  return ({ 0: ring, 1: () => f([r - 200, t + 200], [r, t], [r, b + e]), 2: () => f([l - e, t], [r, t], [r, m], [l, m], [l, b], [r + e, b]), 3: () => f([l - e, t], [r, t], [r, b], [l - e, b]) + f([l + 30, m], [r - e, m]), 4: () => g([l, t - e], [l, m], [r + e, m]) + g([r - 40, t + 60], [r - 40, b + e]),
    5: () => f([r + e, t], [l, t], [l, m], [r, m], [r, b], [l - e, b]), 6: () => f([r + e, t], [l, t], [l, b], [r, b], [r, m], [l + e, m]), 7: () => f([l - e, t], [r, t], [l + 70, b + e - 22]), 8: () => ring() + f([l + e, m], [r - e, m]), 9: () => f([r - e, m], [l, m], [l, t], [r, t], [r, b + e]) })[c]();
}
/* In a right to left picture everything is mirrored, except the number itself. */
const number = (n) => `<g${P.lang === 'ar' ? ' transform="translate(1590 0) scale(-1 1)"' : ''}>${digit(n, 641, 949, 590, 1032, 110)}</g>`;
const poly = (p, c) => `<polygon points="${p}" fill="var(--${c})"/>`, photo = (s, style) => `<div class="pic" style="${style};background-image:url('${esc(s.photo)}')"></div>`;
const T = {
  cover: (s) => svg(ribbon([[-9, 800], [890, 800], [890, 995], [190, 995], [190, B]]) + band) + `<div class="a" style="top:84px">${F(s.title, 'title', 'max-height:600px', 190, 84)}</div>` + name(),
  step: (s, i) => { const n = s.n ?? P.slides.slice(0, i + 1).filter((x) => x.t === 'step').length, one = /^0?\d$/.test(n); return svg((one ? number(+n) : '') + band) + `<div class="a" style="top:84px">${F(s.title, 'title', 'max-height:440px', 132, 64)}</div><div class="a col end" style="top:560px;height:532px;width:460px">${F(s.body, 'body', 'max-height:532px', 48, 32, '')}</div>` + (one ? '' : `<div class="a" style="top:730px;inset-inline-start:560px">${F(n, 'n', 'height:400px;white-space:nowrap;text-align:end;direction:ltr', 340, 120)}</div>`) + name(); },
  /* Every line of the list lies on its own fold, and the last fold is the ribbon that goes on. */
  list: (s) => { const l = s.items, n = l.length, w = { 2: 180, 3: 176, 4: 156, 5: 130 }[n], gap = 24, top = B - R / 2 - gap - n * (w + gap) + gap + w / 2, pts = []; l.forEach((_, i) => { const y = top + i * (w + gap), right = (n - i) % 2 === 0, far = W - 30 - w / 2, near = 30 + w / 2; if (!i) pts.push([right ? -9 : W + 9, y]); pts.push([right ? far : near, y], [right ? far : near, i < n - 1 ? y + w + gap : B]); });
    return svg(ribbon(pts, w) + band) + `<div class="a" style="top:70px">${F(s.title, 'title', `max-height:${top - w / 2 - 110}px`, 120, 60)}</div>` + l.map((x, i) => `<div class="leg" data-fit="${n > 4 ? 46 : 54}" data-min="30" data-name="line ${i + 1}" data-set="items" style="top:${top - w / 2 + i * (w + gap)}px;height:${w}px;inset-inline-start:${50 + w}px;width:${W - 90 - 2 * w}px"><span>${rich(x)}</span></div>`).join('') + name(); },
  /* The same ribbon opened wide: what comes after lies on it. */
  versus: (s) => svg(band + poly('60,610 890,610 1020,740 1020,1255 60,1255', 'front') + poly('890,610 1020,740 890,740', 'back')) + `<div class="a" style="top:84px"><div class="lab">${esc(s.beforeLabel || SIDE[0])}</div>${F(s.before, 'before', 'margin-top:22px;max-height:390px', 124, 50)}</div><div class="a on" style="top:660px;inset-inline:112px"><div class="lab" style="width:740px">${esc(s.afterLabel || SIDE[1])}</div>${F(s.after, 'after', 'margin-top:22px;max-height:390px', 116, 50)}</div>` + name(),
  number: (s) => svg(band + ribbon([[950, -9], [950, 650], [-9, 650]], R, 1)) + `<div class="a" style="top:130px;inset-inline-end:236px">${F(s.number, 'number', 'max-height:440px;white-space:nowrap;line-height:1', 420, 120)}</div><div class="a" style="top:770px">${F(s.text, 'text', 'max-height:310px', 64, 38, '')}</div>` + name(),
  quote: (s) => svg(ribbon([[270, -9], [270, 150], [120, 300]], 120, 1) + ribbon([[480, -9], [480, 150], [330, 300]], 120, 1) + band) + `<div class="a col mid" style="top:370px;height:580px">${F(s.text, 'text', 'max-height:580px', 124, 56)}</div><div class="a" style="top:990px">${F(s.by, 'by', 'max-height:90px', 42, 30, '')}</div>` + name(),
  photo: (s) => { const c = s.caption || s.title, b = s.text || s.body; return svg(ribbon([[1015, -9], [1015, B]], R, 1) + band) + photo(s, `inset-inline-start:0;top:0;width:950px;height:${b ? 770 : c ? 850 : 1125}px`) + `<div class="a col" style="top:${b ? 806 : 890}px;gap:16px;inset-inline-end:180px">${F(c, 'caption', `max-height:${b ? 150 : 190}px`, 88, 46)}${F(b, 'text', 'max-height:120px', 40, 30, '')}</div>` + name(); },
  end: (s) => svg(ribbon([[-9, B], [850, B], [850, 700]]) + poly('785,701 785,610 850,675 915,610 915,701', 'back')) + `<div class="a" style="top:84px">${F(s.title, 'title', 'max-height:480px', 170, 72)}</div><div class="a col end" style="top:640px;height:430px;inset-inline-end:360px">${F(s.text, 'text', 'max-height:420px', 56, 34, '')}</div>` + name(),
  story: (s) => svg(ribbon([[-9, 1210], [880, 1210], [880, 1440], [200, 1440], [200, 1929]]), 1920) + `<div class="a" style="top:270px">${F(s.title, 'title', 'max-height:560px', 180, 80)}</div><div class="a" style="top:870px">${F(s.text, 'text', 'max-height:240px', 60, 38, '')}</div>` + name(1145),
  /* The profile shows only the middle of a reel cover, so the words stay there. */
  reel: (s) => s.photo ? photo(s, 'inset:0') + svg(poly('0,1060 890,1060 1020,1190 1020,1620 0,1620', 'front') + poly('890,1060 1020,1190 890,1190', 'back'), 1920) + `<div class="a on col mid" style="top:1090px;height:500px;inset-inline-end:130px">${F(s.title, 'title', 'max-height:490px;padding-inline-end:0', 128, 64)}</div>` : svg(ribbon([[150, -9], [150, 260], [930, 260], [930, 1350], [-9, 1350]], R, 1), 1920) + `<div class="a" style="top:420px;inset-inline-end:264px">${F(s.title, 'title', 'max-height:820px', 176, 80)}</div>` + name(1285),
};
const size = (t) => (t === 'story' || t === 'reel' ? 1920 : 1350);
/* Shrinks words to their box and says which ones are still too long at the smallest size. Lines of a list keep one size. */
function fit(el) {
  const bad = [], all = [...el.querySelectorAll('[data-fit]')], over = (e) => { const r = e.firstElementChild && e.dataset.set ? e.firstElementChild : e, room = Math.max(e.clientHeight, parseFloat(getComputedStyle(e).maxHeight) || 0); return r.scrollHeight > room + 2 || r.offsetHeight > room + 2 || e.scrollWidth > e.clientWidth + 2; };
  for (const e of all) { const min = +e.dataset.min; let z = +e.dataset.fit; e.style.fontSize = z + 'px'; while (over(e) && z > min) { z = Math.max(min, z - 2); e.style.fontSize = z + 'px'; } if (over(e)) bad.push(e.dataset.name); }
  const set = all.filter((e) => e.dataset.set), z = Math.min(...set.map((e) => parseFloat(e.style.fontSize))); set.forEach((e) => { e.style.fontSize = z + 'px'; }); return bad;
}
/* A computer without Arabic letters draws the same empty box for all of them. */
const has = (c) => { const ink = (x) => { const k = document.createElement('canvas'), g = k.getContext('2d'); k.width = k.height = 80; g.font = '50px "Segoe UI",Tahoma,Arial,sans-serif'; g.fillText(x, 10, 60); return k.toDataURL(); }; return ink(c) !== ink('\u0378'); };
window.kit = {
  show(i) { const s = P.slides[i]; document.body.innerHTML = `<div class="b${size(s.t) === 1920 ? ' tall' : ''}" lang="${P.lang}" dir="${P.lang === 'ar' ? 'rtl' : 'ltr'}">${T[s.t](s, i)}</div>`; return fit(document.body.firstElementChild); },
  async ready() { await Promise.all([...document.fonts].map((f) => f.load().catch(() => {}))); await document.fonts.ready; if (P.lang === 'ar' && !has('س')) return ['This computer has no font with Arabic letters']; const out = [];
    for (let i = 0; i < P.slides.length; i++) { const p = P.slides[i].photo; if (p) { const m = new Image(); m.src = p; try { await m.decode(); } catch { out.push(`Slide ${i + 1}: the photo can’t be opened`); } } const b = this.show(i); if (b.length) out.push(`Slide ${i + 1}: the ${b.join(' and the ')} ${b.length > 1 ? 'are' : 'is'} too long to fit`); } return out; },
};
