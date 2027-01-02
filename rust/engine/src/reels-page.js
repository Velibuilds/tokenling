'use strict';
// The cutting table. It runs in the hidden browser, reads only the clips it was given and sends the finished picture and sound back to the app.
const S = window.S = { n: 0, step: '', done: false, value: null, error: '' }, W = 1080, H = 1920, FPS = 30, RATE = 48000, at = (p) => location.pathname.replace(/page$/, p);
const go = (name, arg) => { Object.assign(S, { n: S.n + 1, step: '', done: false, value: null, error: '' }); ({ look, length, make, pictures, hear, moves, filmed, gather })[name](arg).then((v) => { S.value = v; }, (e) => { S.error = String((e && e.message) || e).slice(0, 300); }).finally(() => { S.done = true; }); return true; };
const beat = (s) => { S.n++; if (s !== undefined) S.step = s; }, soon = (p, ms, what) => Promise.race([p, new Promise((_, no) => setTimeout(() => no(new Error(what)), ms))]), once = (e, n) => new Promise((ok) => e.addEventListener(n, ok, { once: true })), sheet = (w, h) => Object.assign(document.createElement('canvas'), { width: w, height: h });
const send = async (name, body) => { const r = await fetch(at('out/' + name), { method: 'POST', body }); if (!r.ok) throw new Error('The picture couldn’t be handed over'); }, jpg = (c, q) => new Promise((ok) => c.toBlob(ok, 'image/jpeg', q));

const open = async (i) => {
  const v = document.createElement('video'); v.muted = true; v.playsInline = true; v.preload = 'auto'; v.style.cssText = 'width:64px;height:64px'; document.body.append(v);
  const shut = () => { v.pause(); v.removeAttribute('src'); v.load(); v.remove(); };
  try {
    await soon(new Promise((ok, no) => { v.onloadeddata = ok; v.onerror = () => no(new Error('unplayable')); v.src = at('clip/' + i); }), 60000, 'unplayable'); if (!v.videoWidth) throw new Error('unplayable');
    if (!Number.isFinite(v.duration)) { const d = once(v, 'durationchange'); v.currentTime = 1e7; await soon(d, 20000, 'unplayable'); if (!Number.isFinite(v.duration)) throw new Error('unplayable'); } // a clip recorded in a browser doesn't say how long it is
    return { v, shut };
  } catch (e) { shut(); throw e; }
};
// The browser says it has moved a moment before the new picture is really there, so the picture itself is waited for.
const seek = async (v, t) => { t = Math.max(0, Math.min(t, v.duration - 0.001)); if (Math.abs(v.currentTime - t) < 1e-6 && !v.seeking) return; const s = once(v, 'seeked'), p = new Promise((ok) => v.requestVideoFrameCallback(ok)); v.currentTime = t; await soon(s, 20000, 'The clip stopped answering'); await Promise.race([p, new Promise((ok) => setTimeout(ok, 400))]); beat(); };
// The sound of one piece: the app cuts it out of the clip, or hands over the whole file when it can't.
const whole = new Map();
const sound = async (i, a, b) => {
  if (!whole.has(i)) { const r = await fetch(at(`sound/${i}?a=${a}&b=${b}`)); beat(); if (r.status === 204) return null; if (!r.ok) throw new Error('no sound'); const part = r.headers.get('x-part') === '1', from = +r.headers.get('x-at') || 0, data = await r.arrayBuffer(); let buf = null; try { buf = await new OfflineAudioContext(2, 1, RATE).decodeAudioData(data); } catch { buf = null; } beat(); if (part) return buf && { buf, from }; whole.set(i, buf); }
  const buf = whole.get(i); return buf && { buf, from: 0 };
};

// How big and how long a clip is, a sheet of small pictures with their times, and how loud it is: one figure from 0 to 9 for each second.
async function look({ i, name }) {
  const { v, shut } = await open(i); try {
    const d = v.duration, w = v.videoWidth, h = v.videoHeight, n = Math.max(4, Math.min(24, Math.ceil(d / 1.5))), cols = Math.min(n, w > h ? 4 : 6), tw = w > h ? 320 : 220, th = Math.round(tw * h / w), c = sheet(cols * tw, Math.ceil(n / cols) * (th + 30)), x = c.getContext('2d'); x.fillStyle = '#111'; x.fillRect(0, 0, c.width, c.height);
    for (let k = 0; k < n; k++) { const t = d * (k + 0.5) / n, px = (k % cols) * tw, py = Math.floor(k / cols) * (th + 30); await seek(v, t); x.drawImage(v, px, py + 30, tw, th); x.fillStyle = '#fff'; x.font = '600 20px sans-serif'; x.fillText(t.toFixed(1) + ' s', px + 8, py + 22); }
    await send(name, await jpg(c, 0.85)); let levels = '', has = false, heard = true;
    try { for (let a = 0; a < Math.min(d, 3600); a += 60) { const s = await sound(i, a, Math.min(d, a + 60)); if (!s) break; has = true; const ch = s.buf.getChannelData(0); for (let t = a; t < Math.min(d, a + 60); t++) { const p = Math.max(0, Math.round((t - s.from) * s.buf.sampleRate)), q = Math.min(ch.length, p + s.buf.sampleRate); let m = 0; for (let j = p; j < q; j += 4) m += ch[j] * ch[j]; const db = q > p && m ? 10 * Math.log10(m / ((q - p) / 4)) : -90; levels += Math.max(0, Math.min(9, Math.round((db + 54) / 5))); } } } catch { heard = false; }
    whole.clear(); return { width: w, height: h, seconds: d, sound: has, heard, levels };
  } finally { shut(); }
}
// Only how long something is. A voice has no picture, so it is measured by its sound.
async function length({ i, voice }) { if (voice) { const s = await sound(i, 0, 3600); if (!s) throw new Error('unplayable'); return { seconds: s.buf.duration }; } const { v, shut } = await open(i); try { return { seconds: v.duration, width: v.videoWidth, height: v.videoHeight }; } finally { shut(); } }

const FONT = '"Segoe UI","SF Pro Display","SF Arabic","Helvetica Neue","Noto Sans","Noto Sans Arabic",Arial,sans-serif';
const lines = (x, s, max) => { const out = []; let l = ''; for (const w of s.split(/\s+/).filter(Boolean)) { const t = l ? l + ' ' + w : w; if (l && x.measureText(t).width > max) { out.push(l); l = w; } else l = t; } if (l) out.push(l); return out; };
// Kept clear of the places where the apps lay their own buttons and names over the picture.
const write = (x, s, size, mid) => {
  x.direction = /[\u0590-\u08ff]/.test(s) ? 'rtl' : 'ltr'; x.textAlign = 'center'; x.textBaseline = 'middle'; let l; do { x.font = `800 ${size}px ${FONT}`; l = lines(x, s, 820); size -= 4; } while ((l.length > 3 || l.some((t) => x.measureText(t).width > 840)) && size > 30);
  const g = size * 1.45, y0 = mid - g * (l.length - 1) / 2; l.forEach((t, k) => { const w = x.measureText(t).width + size * 0.9, y = y0 + k * g; x.fillStyle = 'rgba(12,12,14,.74)'; x.beginPath(); x.roundRect((W - w) / 2, y - g / 2, w, g + 1, size * 0.28); x.fill(); }); x.fillStyle = '#fff'; l.forEach((t, k) => x.fillText(t, W / 2, y0 + k * g + size * 0.04));
};
const crop = (x, v, at) => { const w = v.videoWidth, h = v.videoHeight, k = Math.max(W / w, H / h), sw = W / k, sh = H / k, sx = Math.max(0, Math.min(w - sw, w * at - sw / 2)), sy = (h - sh) / 2; x.imageSmoothingQuality = 'high'; x.drawImage(v, sx, sy, sw, sh, 0, 0, W, H); };

// Plays one cut and hands over exactly 30 pictures a second. Where playing skips a picture, it goes back and fetches it, more slowly.
// pics holds the picture to hand over and the one that comes after it.
async function run(v, pics, s, n, put) {
  let k = 0, last = -1, sure = -1, rate = 1; const want = (i) => s.from + i / FPS + 1e-4, draw = (i) => crop(pics[i], v, s.x), fetch = async () => { v.pause(); await seek(v, want(k)); draw(0); last = want(k); await put(); k++; };
  await seek(v, want(0)); draw(0); v.playbackRate = rate;
  while (k < n) {
    if (v.ended) { while (k++ < n) await put(); break; } // the clip ended a little early: the last picture stays
    const got = new Promise((ok) => v.requestVideoFrameCallback((_, m) => { draw(1); ok(m.mediaTime); })); if (v.paused) { try { await v.play(); } catch { /* fetched one by one below */ } }
    const m = await Promise.race([got, once(v, 'ended').then(() => null), new Promise((ok) => setTimeout(() => ok(undefined), 1500))]);
    if (m === null) continue; if (m === undefined) { await fetch(); continue; }
    if (last >= 0 && m - last > 1.7 / FPS && m > sure && want(k) < m) { sure = m; v.playbackRate = rate = Math.max(0.3, rate * 0.8); await fetch(); continue; }
    for (; k < n && want(k) < m; k++) await put(v); pics.reverse(); last = m;
  }
  v.pause();
}
// How much silence this computer's AAC encoder puts in front. Windows and Mac differ, so it is tried out with one short tone.
const ahead = async (conf) => { try {
  const got = [], pcm = []; let head = null, k = 0; const tone = 4800, e = new AudioEncoder({ output: (c, m) => { if (m && m.decoderConfig && !head) head = m.decoderConfig; const b = new Uint8Array(c.byteLength); c.copyTo(b); got.push(b); }, error: () => {} }); e.configure(conf);
  for (let i = 0; i < 16; i++) { const d = new Float32Array(2048); for (let j = 0; j < 1024; j++, k++) if (k >= tone) d[j] = d[1024 + j] = 0.5 * Math.sin((k - tone) * 0.3); const a = new AudioData({ format: 'f32-planar', sampleRate: RATE, numberOfFrames: 1024, numberOfChannels: 2, timestamp: Math.round(i * 1024e6 / RATE), data: d }); e.encode(a); a.close(); } await e.flush(); e.close();
  const d = new AudioDecoder({ output: (a) => { const x = new Float32Array(a.numberOfFrames); a.copyTo(x, { planeIndex: 0, format: 'f32-planar' }); pcm.push(...x); a.close(); }, error: () => {} }); d.configure({ codec: conf.codec, sampleRate: RATE, numberOfChannels: 2, description: head.description }); got.forEach((b, i) => d.decode(new EncodedAudioChunk({ type: 'key', timestamp: Math.round(i * 1024e6 / RATE), data: b }))); await d.flush(); d.close();
  const at = pcm.findIndex((x) => Math.abs(x) > 0.1) - tone; return at > 64 && at < 4200 ? at : 0;
} catch { return 0; } };
// The fonts of the kit. One that holds only one weight is made bolder by the browser where that is asked for.
const WEIGHT = { light: '300', regular: '400', bold: '700', black: '900' };
const fonts = async (l) => { for (const f of l || []) { const b = await (await fetch(at('clip/' + f.i))).arrayBuffer(), one = l.filter((x) => x.family === f.family).length === 1, face = new FontFace(f.family, b, { weight: one ? 'normal' : WEIGHT[f.weight] }); try { await face.load(); } catch { throw new Error('A font of the kit can’t be used'); } document.fonts.add(face); } };
const arabic = (s) => /[\u0590-\u08ff\ufb50-\ufefc]/.test(s), serif = (s) => `${arabic(s) ? 'KitArabic,' : ''}Kit,Georgia,"Times New Roman","Sakkal Majalla","Traditional Arabic","Geeza Pro",serif`;
// What is drawn here goes into the encoder: exactly one picture after another, 30 a second.
const writer = async (all) => {
  const out = sheet(W, H), ox = out.getContext('2d', { alpha: false }); let bad = null, head = null, when = -1, f = 0; const vs = [], keys = [], vd = [];
  // The encoder in software comes first: the one in the graphics card writes full-range colours, which some players and apps show too dark or too bright.
  const conf = async () => { for (const hardwareAcceleration of ['prefer-software', 'no-preference']) for (const codec of ['avc1.640028', 'avc1.4d0028', 'avc1.42e028']) { const c = { codec, width: W, height: H, framerate: FPS, bitrate: 8e6, hardwareAcceleration, avc: { format: 'avc' } }; if ((await VideoEncoder.isConfigSupported(c)).supported) return c; } throw new Error('This browser can’t make a video that Instagram takes'); };
  const enc = new VideoEncoder({ output: (c, m) => { if (m && m.decoderConfig && !head) head = m.decoderConfig; if (c.timestamp <= when) bad = new Error('The pictures came out of order'); when = c.timestamp; const b = new Uint8Array(c.byteLength); c.copyTo(b); vd.push(b); vs.push(b.length); if (c.type === 'key') keys.push(vs.length); }, error: (e) => { bad = e; } }); enc.configure(await conf());
  const hex = (d) => [...new Uint8Array(d.buffer || d, d.byteOffset || 0, d.byteLength)].map((b) => b.toString(16).padStart(2, '0')).join('');
  return {
    ox, get at() { return f / FPS; },
    async put(v) { if (bad) throw bad; if (enc.encodeQueueSize > 24) { if (v && !v.paused) v.pause(); while (enc.encodeQueueSize > 6) { if (bad) throw bad; await new Promise((ok) => setTimeout(ok, 4)); } } const p = new VideoFrame(out, { timestamp: Math.round(f * 1e6 / FPS), duration: Math.round(1e6 / FPS) }); enc.encode(p, { keyFrame: f % 60 === 0 }); p.close(); f++; if (f % 15 === 0) { beat(`${Math.floor(100 * f / all)}%`); if (!v) await new Promise((ok) => setTimeout(ok)); } },
    async sound(mix) {
      await enc.flush(); enc.close(); if (bad) throw bad; if (vs.length !== all) throw new Error('Some pictures went missing'); const L = mix.getChannelData(0), R = mix.getChannelData(1); let top = 0; for (let i = 0; i < L.length; i++) top = Math.max(top, Math.abs(L[i]), Math.abs(R[i])); if (top > 0.001) master(L, R); // as loud as the apps play everything else, and never so loud that it crackles
      const as = [], ad = []; let asc = null; const aenc = new AudioEncoder({ output: (c, m) => { if (m && m.decoderConfig && !asc) asc = m.decoderConfig.description; const b = new Uint8Array(c.byteLength); c.copyTo(b); ad.push(b); as.push(b.length); }, error: (e) => { bad = e; } }), ac = { codec: 'mp4a.40.2', sampleRate: RATE, numberOfChannels: 2, bitrate: 160000 };
      if (!(await AudioEncoder.isConfigSupported(ac)).supported) throw new Error('This browser can’t make the sound that Instagram takes'); const lag = await ahead(ac); aenc.configure(ac); const step = 1024, pad = lag + 2 * step;
      for (let i = 0; i < L.length + pad; i += step) { const d = new Float32Array(step * 2); for (let k = 0; k < step && i + k < L.length; k++) { d[k] = L[i + k]; d[step + k] = R[i + k]; } const a = new AudioData({ format: 'f32-planar', sampleRate: RATE, numberOfFrames: step, numberOfChannels: 2, timestamp: Math.round(i * 1e6 / RATE), data: d }); aenc.encode(a); a.close(); } await aenc.flush(); aenc.close(); if (bad) throw bad;
      const cs = head.colorSpace || {}; await send('video', new Blob(vd)); await send('audio', new Blob(ad)); await send('about', JSON.stringify({ sizes: vs, keys, avcc: hex(head.description), asc: hex(asc), sounds: as, ahead: lag, matrix: cs.matrix || '', transfer: cs.transfer || '', full: !!cs.fullRange })); return top;
    },
  };
};
const mixer = (secs) => { const ctx = new OfflineAudioContext(2, Math.round(secs * RATE), RATE); return { done: () => ctx.startRendering(), lay: (s, from, len, when, loud) => { const a = Math.max(0, from - s.from); if (a >= s.buf.duration || loud <= 0) return; const n = ctx.createBufferSource(), g = ctx.createGain(), e = Math.min(len, s.buf.duration - a); n.buffer = s.buf; g.gain.setValueAtTime(0, when); g.gain.linearRampToValueAtTime(loud, when + 0.012); g.gain.setValueAtTime(loud, Math.max(when + 0.012, when + e - 0.02)); g.gain.linearRampToValueAtTime(0, when + e); n.connect(g).connect(ctx.destination); n.start(when + Math.max(0, s.from - from), a, e); } }; };

// Small, bold and yellow with a black edge, for what is spoken. Low in the middle, above the place where the apps write.
const subtitle = (x, s) => { x.save(); x.direction = arabic(s) ? 'rtl' : 'ltr'; x.textAlign = 'center'; x.textBaseline = 'middle'; x.font = `800 50px ${FONT}`; const l = s.split('\n').flatMap((p) => lines(x, p, 780)); x.lineJoin = 'round'; x.lineWidth = 11; x.strokeStyle = '#000'; x.fillStyle = '#ffe11a'; l.forEach((t, k) => { const y = 1350 + (k - (l.length - 1)) * 62; x.strokeText(t, W / 2, y); x.fillText(t, W / 2, y); }); x.restore(); };
// Large words in the kit's own font. Each lands at its own moment; the last ones are the heaviest.
const kinetic = (x, s, t) => {
  const rtl = arabic(s.text), rows = []; let size = 132, gap; x.save(); x.direction = rtl ? 'rtl' : 'ltr'; x.textBaseline = 'alphabetic'; x.textAlign = 'center'; const font = (w, k) => `${k >= s.words.length - 2 ? 900 : 700} ${size}px ${serif(w)}`;
  for (; ; size -= 6) { rows.length = 0; gap = size * 0.26; let r = [], n = 0; for (const [k, w] of s.words.entries()) { x.font = font(w.w, k); const m = x.measureText(w.w).width; if (r.length && n + gap + m > 860) { rows.push({ r, n }); r = []; n = 0; } n += (r.length ? gap : 0) + m; r.push({ ...w, k, m }); } rows.push({ r, n }); if (size <= 60 || (rows.length <= 3 && rows.every((q) => q.n <= 880))) break; }
  const high = size * 1.12, y0 = 1180 - high * (rows.length - 1) / 2, gone = Math.min(1, Math.max(0, (s.b - t) / 0.16)); x.shadowColor = 'rgba(0,0,0,.6)'; x.shadowBlur = 26; x.shadowOffsetY = 4;
  rows.forEach((q, j) => { let cx = rtl ? W / 2 + q.n / 2 : W / 2 - q.n / 2; for (const w of q.r) { const mid = cx + (rtl ? -w.m / 2 : w.m / 2), u = Math.min(1, (t - w.at) / 0.24); cx += (rtl ? -1 : 1) * (w.m + gap); if (u <= 0) continue; const e = 1.4 - 0.4 * (1 - (1 - u) ** 3); x.save(); x.globalAlpha = Math.min(1, u * 2.5) * gone; x.translate(mid, y0 + j * high + size * 0.34); x.scale(e, e); x.font = font(w.w, w.k); x.fillStyle = '#fff'; x.fillText(w.w, 0, 0); x.restore(); } }); x.restore();
};
// The title stays inside the middle 3:4 of the picture, which is all the profile shows.
const title = (x, s, own) => {
  if (!s) return; if (!own || !own.length) { write(x, s, 96, 1060); return; } const g = x.createLinearGradient(0, 0, 0, H); g.addColorStop(0, 'rgba(0,0,0,.25)'); g.addColorStop(0.4, 'rgba(0,0,0,.3)'); g.addColorStop(0.62, 'rgba(0,0,0,.62)'); g.addColorStop(1, 'rgba(0,0,0,.72)'); x.fillStyle = g; x.fillRect(0, 0, W, H);
  x.save(); x.direction = arabic(s) ? 'rtl' : 'ltr'; x.textAlign = 'center'; x.textBaseline = 'middle'; let size = 144, l; do { size -= 6; x.font = `700 ${size}px ${serif(s)}`; l = lines(x, s, 860); } while ((l.length > 3 || l.some((t) => x.measureText(t).width > 880)) && size > 48); x.shadowColor = 'rgba(0,0,0,.55)'; x.shadowBlur = 30; x.fillStyle = '#fff'; l.forEach((t, k) => x.fillText(t, W / 2, 1120 + (k - (l.length - 1) / 2) * size * 1.2)); x.restore();
};
// plan: { cuts: [{ clip, from, to, x, hold, loud }], texts: [{ a, b, text, look, words }], voice: index or null, cover: { clip, at, x, text }, fonts }
async function make(plan) {
  await fonts(plan.fonts); const N = plan.cuts.map((c) => Math.round((c.to - c.from + (c.hold || 0)) * FPS)), all = N.reduce((a, b) => a + b, 0), secs = all / FPS, pics = [0, 1].map(() => sheet(W, H).getContext('2d', { alpha: false })), w = await writer(all);
  const put = async (v) => { const t = w.at, s = plan.texts.find((q) => t >= q.a - 1e-6 && t < q.b); w.ox.drawImage(pics[0].canvas, 0, 0); if (s) { if (s.look === 'subtitle') subtitle(w.ox, s.text); else if (s.look === 'kinetic') kinetic(w.ox, s, t); else write(w.ox, s.text, 62, 1330); } await w.put(v); };
  for (let j = 0; j < plan.cuts.length; j++) { const c = plan.cuts[j], { v, shut } = await open(c.clip), play = Math.min(N[j], Math.round((c.to - c.from) * FPS)); try { await run(v, pics, c, play, put); for (let k = play; k < N[j]; k++) await put(); } finally { shut(); } }
  let t = 0; const room = plan.cuts.map((c, j) => { const o = { i: c.clip, at: t, from: c.from, len: c.to - c.from, loud: c.loud ?? 1 }; t += N[j] / FPS; return o; }), voice = plan.voice != null ? [{ i: plan.voice, at: 0, must: true }] : [], mixed = await score({ secs, said: plan.talk ? [...voice, ...room] : voice, more: plan.talk ? [] : room, music: plan.music });
  const c = plan.cover, cv = await open(c.clip), px = pics[0]; try { await seek(cv.v, c.at); crop(px, cv.v, c.x); title(px, c.text, plan.fonts); await send('cover', await jpg(px.canvas, 0.92)); } finally { cv.shut(); }
  const loud = await w.sound(mixed); return { seconds: secs, loud, missing: mixed.missing };
}

// How loud a voice is, fifty times a second, in decibels. Only the tones a voice is made of count, so a room or a street underneath matters less.
async function hear({ i, a, b }) {
  const s = await sound(i, a, b); if (!s) return { seconds: 0, db: [] }; const skip = Math.max(0, a - s.from), len = Math.min(b - a, s.buf.duration - skip), ctx = new OfflineAudioContext(1, Math.max(1, Math.ceil(len * 16000)), 16000), n = ctx.createBufferSource(), hp = ctx.createBiquadFilter(), lp = ctx.createBiquadFilter(); n.buffer = s.buf; hp.type = 'highpass'; hp.frequency.value = 180; lp.type = 'lowpass'; lp.frequency.value = 3600; n.connect(hp).connect(lp).connect(ctx.destination); n.start(Math.max(0, s.from - a), skip);
  const d = (await ctx.startRendering()).getChannelData(0), db = []; for (let p = 0; p + 320 <= d.length; p += 320) { let m = 0; for (let k = p; k < p + 320; k++) m += d[k] * d[k]; db.push(Math.round(Math.max(-90, 10 * Math.log10(m / 320 + 1e-9)) * 10) / 10); } whole.clear(); return { seconds: len, db };
}
// How much the picture moves, ten times a second, so that large words can land on a movement.
async function moves({ i, a, b }) { const { v, shut } = await open(i); try { const c = sheet(36, 64), x = c.getContext('2d', { willReadFrequently: true }), o = []; let was = null; for (let t = a; t < b; t += 0.1) { await seek(v, t); x.drawImage(v, 0, 0, 36, 64); const d = x.getImageData(0, 0, 36, 64).data; let m = 0; if (was) for (let k = 0; k < d.length; k += 4) m += Math.abs(d[k] - was[k]) + Math.abs(d[k + 1] - was[k + 1]) + Math.abs(d[k + 2] - was[k + 2]); o.push(Math.round(m / 69.12) / 100); was = d.slice(); } return o; } finally { shut(); } }
