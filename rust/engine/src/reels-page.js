'use strict';
// The cutting table. It runs in the hidden browser, reads only the clips it was given and sends the finished picture and sound back to the app.
const S = window.S = { n: 0, step: '', done: false, value: null, error: '' }, W = 1080, H = 1920, FPS = 30, RATE = 48000, at = (p) => location.pathname.replace(/page$/, p);
const go = (name, arg) => { Object.assign(S, { n: S.n + 1, step: '', done: false, value: null, error: '' }); ({ look, length, make })[name](arg).then((v) => { S.value = v; }, (e) => { S.error = String((e && e.message) || e).slice(0, 300); }).finally(() => { S.done = true; }); return true; };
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
// plan: { cuts: [{ clip, from, to, x, hold, loud }], texts: [{ a, b, text }], voice: index or null, cover: { clip, at, x, text } }
async function make(plan) {
  const N = plan.cuts.map((c) => Math.round((c.to - c.from + (c.hold || 0)) * FPS)), all = N.reduce((a, b) => a + b, 0), secs = all / FPS, pics = [0, 1].map(() => sheet(W, H).getContext('2d', { alpha: false })), out = sheet(W, H), ox = out.getContext('2d', { alpha: false }); let bad = null, head = null, when = -1; const vs = [], keys = [], vd = [];
  // The encoder in software comes first: the one in the graphics card writes full-range colours, which some players and apps show too dark or too bright.
  const conf = async () => { for (const hardwareAcceleration of ['prefer-software', 'no-preference']) for (const codec of ['avc1.640028', 'avc1.4d0028', 'avc1.42e028']) { const c = { codec, width: W, height: H, framerate: FPS, bitrate: 8e6, hardwareAcceleration, avc: { format: 'avc' } }; if ((await VideoEncoder.isConfigSupported(c)).supported) return c; } throw new Error('This browser can’t make a video that Instagram takes'); };
  const enc = new VideoEncoder({ output: (c, m) => { if (m && m.decoderConfig && !head) head = m.decoderConfig; if (c.timestamp <= when) bad = new Error('The pictures came out of order'); when = c.timestamp; const b = new Uint8Array(c.byteLength); c.copyTo(b); vd.push(b); vs.push(b.length); if (c.type === 'key') keys.push(vs.length); }, error: (e) => { bad = e; } }); enc.configure(await conf());
  let f = 0, cap = ''; const put = async (v) => { if (bad) throw bad; if (enc.encodeQueueSize > 24) { const was = v && !v.paused; if (was) v.pause(); while (enc.encodeQueueSize > 6) { if (bad) throw bad; await new Promise((ok) => setTimeout(ok, 4)); } } const t = f / FPS, s = plan.texts.find((q) => t >= q.a && t < q.b); ox.drawImage(pics[0].canvas, 0, 0); if (s) write(ox, s.text, 62, 1330); const p = new VideoFrame(out, { timestamp: Math.round(f * 1e6 / FPS), duration: Math.round(1e6 / FPS) }); enc.encode(p, { keyFrame: f % 60 === 0 }); p.close(); f++; if (f % 15 === 0) beat(`${Math.floor(100 * f / all)}%`); };
  for (let j = 0; j < plan.cuts.length; j++) { const c = plan.cuts[j], { v, shut } = await open(c.clip), play = Math.min(N[j], Math.round((c.to - c.from) * FPS)); try { await run(v, pics, c, play, put); for (let k = play; k < N[j]; k++) await put(); } finally { shut(); } }
  await enc.flush(); enc.close(); if (bad) throw bad; if (vs.length !== all) throw new Error('Some pictures went missing');

  const ctx = new OfflineAudioContext(2, Math.round(secs * RATE), RATE); let t = 0, missing = 0; const lay = (s, from, len, when, loud) => { const a = Math.max(0, from - s.from); if (a >= s.buf.duration || loud <= 0) return; const n = ctx.createBufferSource(), g = ctx.createGain(), e = Math.min(len, s.buf.duration - a); n.buffer = s.buf; g.gain.setValueAtTime(0, when); g.gain.linearRampToValueAtTime(loud, when + 0.012); g.gain.setValueAtTime(loud, Math.max(when + 0.012, when + e - 0.02)); g.gain.linearRampToValueAtTime(0, when + e); n.connect(g).connect(ctx.destination); n.start(when + Math.max(0, s.from - from), a, e); };
  for (let j = 0; j < plan.cuts.length; j++) { const c = plan.cuts[j]; try { const s = await sound(c.clip, c.from, c.to); if (s) lay(s, c.from, c.to - c.from, t, c.loud ?? 1); } catch { missing++; } t += N[j] / FPS; }
  if (plan.voice != null) { const s = await sound(plan.voice, 0, secs); if (!s) throw new Error('The voice file can’t be played'); lay(s, 0, secs, 0, 1); }
  const mix = await ctx.startRendering(), L = mix.getChannelData(0), R = mix.getChannelData(1); let top = 0; for (let i = 0; i < L.length; i++) top = Math.max(top, Math.abs(L[i]), Math.abs(R[i])); const gain = top > 0.01 ? Math.min(3, 0.89 / top) : 1; // quiet recordings come up a little, loud ones never crackle
  const as = [], ad = []; let asc = null; const aenc = new AudioEncoder({ output: (c, m) => { if (m && m.decoderConfig && !asc) asc = m.decoderConfig.description; const b = new Uint8Array(c.byteLength); c.copyTo(b); ad.push(b); as.push(b.length); }, error: (e) => { bad = e; } }), ac = { codec: 'mp4a.40.2', sampleRate: RATE, numberOfChannels: 2, bitrate: 160000 };
  if (!(await AudioEncoder.isConfigSupported(ac)).supported) throw new Error('This browser can’t make the sound that Instagram takes'); const lag = await ahead(ac); aenc.configure(ac); const step = 1024, pad = lag + 2 * step;
  for (let i = 0; i < L.length + pad; i += step) { const d = new Float32Array(step * 2); for (let k = 0; k < step && i + k < L.length; k++) { d[k] = L[i + k] * gain; d[step + k] = R[i + k] * gain; } const a = new AudioData({ format: 'f32-planar', sampleRate: RATE, numberOfFrames: step, numberOfChannels: 2, timestamp: Math.round(i * 1e6 / RATE), data: d }); aenc.encode(a); a.close(); } await aenc.flush(); aenc.close(); if (bad) throw bad;
  const c = plan.cover, cv = await open(c.clip), px = pics[0]; try { await seek(cv.v, c.at); crop(px, cv.v, c.x); if (c.text) write(px, c.text, 96, 1130); await send('cover', await jpg(px.canvas, 0.92)); } finally { cv.shut(); }
  const hex = (d) => [...new Uint8Array(d.buffer || d, d.byteOffset || 0, d.byteLength)].map((b) => b.toString(16).padStart(2, '0')).join(''), cs = head.colorSpace || {}; await send('video', new Blob(vd)); await send('audio', new Blob(ad)); await send('about', JSON.stringify({ sizes: vs, keys, avcc: hex(head.description), asc: hex(asc), sounds: as, ahead: lag, matrix: cs.matrix || '', transfer: cs.transfer || '', full: !!cs.fullRange })); whole.clear(); return { seconds: secs, loud: top, missing };
}
