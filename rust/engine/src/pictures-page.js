// Words over still pictures. Every frame is worked out from its own time, never from a clock, so the movement is the same on every computer.
const smooth = (u) => { u = Math.min(1, Math.max(0, u)); return u * u * (3 - 2 * u); }, span = (t, a, b) => Math.min(1, Math.max(0, (t - a) / (b - a))), out5 = (u) => 1 - (1 - u) ** 5, mix = (a, b, u) => a + (b - a) * u;
const DIVE = 0.56, OPEN = 0.56, LOOKS = { soft: { size: 90, weight: 400, alpha: 0.84 }, strong: { size: 102, weight: 700, alpha: 1 }, big: { size: 122, weight: 900, alpha: 1 } };
const layer = (f) => { const c = sheet(W, H); f(c.getContext('2d')); return c; };
// Darker all over, darker still at the edges and a little behind the words, wherever they stand.
const LOWEST = 1540; // below it the apps write
const shade = (mid) => layer((x) => {
  x.fillStyle = 'rgba(3,3,6,.41)'; x.fillRect(0, 0, W, H); let g = x.createRadialGradient(W / 2, H * 0.47, H * 0.16, W / 2, H * 0.5, H * 0.62); g.addColorStop(0, 'rgba(0,0,0,0)'); g.addColorStop(0.55, 'rgba(0,0,0,.3)'); g.addColorStop(1, 'rgba(0,0,0,.84)'); x.fillStyle = g; x.fillRect(0, 0, W, H);
  g = x.createRadialGradient(0, 0, 0, 0, 0, 1); g.addColorStop(0, 'rgba(0,0,0,.34)'); g.addColorStop(1, 'rgba(0,0,0,0)'); x.translate(W / 2, H * mid); x.scale(W * 0.62, H * (mid > 0.56 ? 0.21 : 0.17)); x.fillStyle = g; x.fillRect(-1, -1, 2, 2);
});
// Each row is set once, large, and then only moved as a picture. Letters that are set again in every frame would tremble.
const setRow = (s, k, scale) => {
  const l = LOOKS[k], size = l.size * scale, z = 1.5, m = sheet(8, 8).getContext('2d'); m.direction = arabic(s) ? 'rtl' : 'ltr'; m.font = `${l.weight} ${size * z}px ${serif(s)}`; const q = m.measureText(s), up = Math.max(q.actualBoundingBoxAscent, size * z * 0.8), down = Math.max(q.actualBoundingBoxDescent, size * z * 0.24), side = 40 * z, c = sheet(Math.ceil(q.width + 2 * side), Math.ceil(up + down + 2 * side)), x = c.getContext('2d');
  x.direction = m.direction; x.font = m.font; x.textAlign = 'center'; x.shadowColor = 'rgba(0,0,0,.55)'; x.shadowBlur = 20 * z; x.fillStyle = k === 'soft' ? '#fbf4e9' : '#fff'; x.fillText(s, c.width / 2, side + up); return { c, z, wide: q.width / z, up: up / z, down: down / z, side: side / z, size, alpha: l.alpha, lead: Math.max(size, 100 * scale) * (arabic(s) ? 1.3 : 1.15) };
};
// plan: { seconds, scenes: [{ picture, x, y, a, b, gone, hole, rows: [{ t, k, at }] }], voice, late, fonts, cover: { scene, text }, sign: { lines, at } }
async function pictures(plan) {
  await fonts(plan.fonts); const all = Math.round(plan.seconds * FPS), w = await writer(all), darks = new Map(), S = [];
  for (const s of plan.scenes) {
    let img; try { img = await createImageBitmap(await (await fetch(at('clip/' + s.picture))).blob()); } catch { throw new Error('A picture can’t be opened'); }
    let scale = 1, rows; for (;;) { rows = s.rows.map((r) => ({ ...r, ...setRow(r.t, r.k, scale) })); const wide = Math.max(1, ...rows.map((r) => r.wide)); if (wide <= 902) break; scale *= 900 / wide; } S.push({ ...s, img, fit: Math.max(W / img.width, H / img.height), rows }); const mid = s.words ?? 0.5; if (!darks.has(mid)) darks.set(mid, shade(mid)); S[S.length - 1].dark = darks.get(mid); S[S.length - 1].mid = Math.min(H * mid - 10, LOWEST - rows.reduce((n, r) => n + r.lead, 0) / 2); beat();
  }
  // The still, as large as the screen and a little larger, cut around its subject. zoom and the point it dives into come on top.
  const still = (x, s, t, zoom, clean) => {
    const u = (t - s.a) / (s.b - s.a + DIVE), k = s.fit * (1.08 + 0.08 * mix(u, smooth(u), 0.5)), iw = s.img.width * k, ih = s.img.height * k, drift = (s.turn ? -1 : 1) * 14 * (u - 0.5), cx = Math.min(iw - W, Math.max(0, iw * s.x - W / 2 + drift)), cy = Math.min(ih - H, Math.max(0, ih * s.y - H * 0.37)), [px, py] = s.point;
    x.drawImage(s.img, px + (-cx - px) * zoom, py + (-cy - py) * zoom, iw * zoom, ih * zoom); if (!clean) x.drawImage(s.dark, 0, 0);
  };
  // Where it dives: near the subject, and never so close to an edge that the next picture would open half outside.
  for (const [i, s] of S.entries()) { s.turn = i % 2; const k = s.fit * 1.16, iw = s.img.width * k, ih = s.img.height * k, cx = Math.min(iw - W, Math.max(0, iw * s.x - W / 2)), cy = Math.min(ih - H, Math.max(0, ih * s.y - H * 0.37)); s.point = [Math.min(W * 0.7, Math.max(W * 0.3, iw * s.x - cx + (i % 2 ? 90 : -90))), Math.min(H * 0.66, Math.max(H * 0.3, ih * s.y - cy + (i % 3 - 1) * 170))]; }
  // Each row rises from behind an edge below it, and the rows above make room. They all leave before the picture changes.
  const words = (x, s, t) => {
    if (!s.rows.length || t < s.rows[0].at - 0.05) return; const e = s.rows.map((r) => smooth(span(t, r.at - 0.14, r.at + 0.34))), high = s.rows.reduce((n, r, i) => n + r.lead * e[i], 0), off = span(t, s.gone, s.gone + 0.3), grow = 1 + 0.16 * off * off; let y = s.mid - high / 2; x.save(); x.translate(W / 2, s.mid); x.scale(grow, grow); x.translate(-W / 2, -s.mid);
    s.rows.forEach((r, i) => {
      const u = span(t, r.at, r.at + 0.46), base = y + r.lead * 0.8, a = r.alpha * (1 - smooth(span(t, s.gone + 0.03 * (s.rows.length - 1 - i), s.gone + 0.3))); y += r.lead * e[i]; if (u <= 0 || a <= 0) return; const edge = base + r.down + 2, lift = (1 - out5(u)) * (r.up + r.down + 6), cw = r.c.width / r.z, ch = r.c.height / r.z;
      x.save(); if (u < 1) { x.beginPath(); x.rect(0, base - r.up - 60, W, edge - (base - r.up - 60)); x.clip(); } x.globalAlpha = a; x.drawImage(r.c, (W - cw) / 2, base - r.up - r.side + lift, cw, ch); x.restore();
    }); x.restore();
  };
  const front = layer(() => {}), fx = front.getContext('2d'), x = w.ox, blur = (r, f) => { x.filter = r > 0.4 ? `blur(${r.toFixed(2)}px)` : 'none'; f(); x.filter = 'none'; }, signs = (plan.sign ? plan.sign.lines : []).map((s, i) => setRow(s, i ? 'soft' : 'strong', i ? 0.4 : 0.46));
  const frame = (t) => {
    let i = S.findIndex((s) => t < s.b); if (i < 0) i = S.length - 1; const s = S[i], was = S[i - 1], d = i + 1 < S.length ? span(t, s.b - DIVE, s.b) : 0, v = was ? span(t, s.a, s.a + OPEN) : 1;
    if (v < 1) { // the next picture opens out of the point the last one dived into, which goes on moving underneath
      const z = 7 * Math.exp(1.5 * v); blur(30, () => still(x, was, t, z, true)); x.drawImage(was.dark, 0, 0);
      if (s.hole) {
        const k = v < 0.1 ? mix(0.07, 0.15, v / 0.1) : mix(0.15, 1, out5((v - 0.1) / 0.9)), cw = W * k, ch = H * k, p = (1 - k) ** 1.5, cx = mix(W / 2, was.point[0], p), cy = mix(H / 2, was.point[1], p), tall = mix(cw, ch, smooth(span(v, 0.08, 0.28))), r = mix(cw / 2, 0, smooth(span(v, 0.08, 0.32))), soft = mix(9, 1.2, smooth(span(v, 0, 0.35)));
        fx.globalCompositeOperation = 'source-over'; fx.clearRect(0, 0, W, H); fx.filter = k < 0.995 ? `blur(${soft.toFixed(2)}px)` : 'none'; fx.fillStyle = '#000'; fx.beginPath(); fx.roundRect(cx - cw / 2, cy - tall / 2, cw, tall, r); fx.fill(); fx.filter = 'none'; fx.globalCompositeOperation = 'source-atop'; fx.save(); fx.translate(cx - cw / 2, cy - ch / 2); fx.scale(k, k); still(fx, s, t, 1); fx.restore(); x.drawImage(front, 0, 0);
      } else { x.globalAlpha = smooth(v / 0.5); blur(26 * (1 - v) ** 2.4, () => still(x, s, t, mix(1.5, 1, out5(v)), true)); x.drawImage(s.dark, 0, 0); x.globalAlpha = 1; }
    } else if (d > 0) { blur(30 * span(d, 0.45, 1) ** 1.7, () => still(x, s, t, Math.exp(Math.log(7) * d ** 2.7), true)); x.drawImage(s.dark, 0, 0); } else still(x, s, t, 1);
    words(x, s, t); if (signs.length && t > plan.sign.at) { let y = H * 0.725; const a = smooth(span(t, plan.sign.at, plan.sign.at + 0.5)); for (const q of signs) { const cw = q.c.width / q.z; x.globalAlpha = a * q.alpha; x.drawImage(q.c, (W - cw) / 2, y - q.up - q.side, cw, q.c.height / q.z); y += q.size * 1.75; } x.globalAlpha = 1; }
    const wake = span(t, 0, 0.36); if (wake < 1) { x.fillStyle = `rgba(0,0,0,${(1 - smooth(wake)).toFixed(3)})`; x.fillRect(0, 0, W, H); }
  };
  for (let f = 0; f < all; f++) { frame(f / FPS); await w.put(); }
  const secs = all / FPS, mixed = await score({ secs, said: plan.voice != null ? [{ i: plan.voice, at: plan.late, must: true }] : [], music: plan.music });
  const c = plan.cover, s = S[c.scene]; still(x, s, (s.a + s.b) / 2, 1); title(x, c.text, [1]); await send('cover', await jpg(x.canvas, 0.92)); const loud = await w.sound(mixed); return { seconds: secs, loud, missing: 0 };
}
