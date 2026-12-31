// The ears and mouth of a call. Runs in a window that is never shown. Your voice is turned into text on this computer;
// the sound is never saved or sent. Only the speech model itself is downloaded, once.
import { pipeline, env } from '/lib/transformers.min.js';
const say = (o) => window.voice.tell(o), wait = (ms) => new Promise((r) => setTimeout(r, ms));
env.allowLocalModels = false; env.backends.onnx.wasm.wasmPaths = new URL('/ort/', location.href).href;
const RATE = 16000, NAME = { en: 'english', ar: 'arabic', tr: 'turkish' }; let lang = 'en', ears = null, mic = null, ctx = null, open = false, speaking = false, run = 0, loading = null;

async function load() {
  const gpu = !!(navigator.gpu && await navigator.gpu.requestAdapter().catch(() => null)), size = {}; let shown = -1;
  const progress_callback = (p) => { if (p.status !== 'progress' || !p.total) return; size[p.file] = [p.loaded, p.total]; const l = Object.values(size), all = l.reduce((m, x) => m + x[1], 0), n = Math.floor(l.reduce((m, x) => m + x[0], 0) / all * 100); if (all > 5e7 && n !== shown && n < 100) { shown = n; say({ kind: 'loading', n }); } };
  // A graphics card runs the large model quickly. Without one, a small model keeps the wait short.
  return gpu ? pipeline('automatic-speech-recognition', 'onnx-community/whisper-large-v3-turbo', { device: 'webgpu', dtype: { encoder_model: 'q4f16', decoder_model_merged: 'q4f16' }, progress_callback })
    : pipeline('automatic-speech-recognition', 'onnx-community/whisper-base', { device: 'wasm', dtype: 'q8', progress_callback });
}
async function hear(sound) { ears = ears || await loading; const r = await ears(sound, { language: NAME[lang], task: 'transcribe' }); return String(r.text || '').replace(/\[[^\]]*\]|\([^)]*\)|♪/g, '').trim(); }

// A sentence starts when it gets clearly louder than the room and ends after a short pause.
const START = 3, PAUSE = 11, LONGEST = 280; let before = [], said = [], loud = 0, still = 0, room = 0.004, busy = false;
const reset = () => { before = []; said = []; loud = still = 0; };
async function chunk(x) { // about a tenth of a second
  if (!open || speaking || busy) return reset();
  let e = 0; for (const v of x) e += v * v; e = Math.sqrt(e / x.length); const over = e > Math.max(0.008, room * 3);
  if (!said.length) { before = [...before, x].slice(-6); if (over) { if (++loud >= START) { said = before; before = []; still = 0; say({ kind: 'hearing' }); } } else { loud = 0; room = room * 0.95 + e * 0.05; } return; }
  said.push(x); still = over ? 0 : still + 1; if (still < PAUSE && said.length < LONGEST) return;
  const all = new Float32Array(said.reduce((m, c) => m + c.length, 0)); let at = 0; for (const c of said) { all.set(c, at); at += c.length; }
  const enough = said.length - still >= START + 1; reset(); if (!enough) return say({ kind: 'nothing' }); busy = true; const mine = run; say({ kind: 'caught' });
  try { const text = await hear(all); if (open && mine === run) say(/[\p{L}\p{N}]/u.test(text) ? { kind: 'heard', text } : { kind: 'nothing' }); } catch (err) { if (open && mine === run) say({ kind: 'error', text: 'Couldn’t understand the sound: ' + err.message }); } finally { busy = false; }
}

async function start(l) {
  const mine = ++run; lang = NAME[l] ? l : 'en'; open = true; speaking = false; const off = () => !open || mine !== run;
  try {
    const m = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true, channelCount: 1 } }); if (off()) return m.getTracks().forEach((t) => t.stop());
    mic = m; const c = ctx = new AudioContext({ sampleRate: RATE }); await c.audioWorklet.addModule('mic.js'); if (off()) return; const node = new AudioWorkletNode(c, 'mic'); node.port.onmessage = (e) => { if (mine === run) chunk(e.data); }; c.createMediaStreamSource(m).connect(node); reset(); say({ kind: 'ready' });
  } catch (e) { return off() ? null : say({ kind: 'error', text: e.name === 'NotFoundError' ? 'No microphone found' : e.name === 'NotAllowedError' ? 'The microphone isn’t allowed. Check your privacy settings' : 'The microphone didn’t start: ' + e.message }); }
  if (ears) return; loading = loading || load(); // what you say meanwhile is kept and understood once this is done
  try { ears = await loading; if (!off()) say({ kind: 'loaded' }); } catch (e) { loading = null; if (!off()) say({ kind: 'error', text: 'Couldn’t load the speech model: ' + e.message.slice(0, 120) }); }
}
function hush() { open = false; speechSynthesis.cancel(); if (mic) mic.getTracks().forEach((t) => t.stop()); if (ctx) ctx.close(); mic = ctx = null; }
async function speak(text) {
  speaking = true; reset(); speechSynthesis.cancel(); for (let i = 0; i < 20 && !speechSynthesis.getVoices().length; i++) await wait(50);
  const v = speechSynthesis.getVoices().find((x) => x.localService && x.lang.toLowerCase().startsWith(lang)); if (!v) { speaking = false; return say({ kind: 'spoken', silent: true }); } // no voice for this language: the card shows the words
  for (const part of text.match(/[^.!?؟\n]+[.!?؟]*\s*/g) || [text]) { if (!open || !speaking) break; await new Promise((ok) => { const u = new SpeechSynthesisUtterance(part), k = setTimeout(ok, 5000 + part.length * 130); u.voice = v; u.lang = v.lang; u.onend = u.onerror = () => { clearTimeout(k); ok(); }; speechSynthesis.speak(u); }); }
  await wait(250); speaking = false; if (open) say({ kind: 'spoken' });
}
window.voice.on((o) => { if (o.do === 'start') start(o.lang); else if (o.do === 'speak') speak(o.text); else if (o.do === 'pause') speaking = true; else if (o.do === 'listen') speaking = false; else if (o.do === 'skip') { speaking = false; speechSynthesis.cancel(); } else if (o.do === 'lang') lang = NAME[o.lang] ? o.lang : lang; else if (o.do === 'stop') hush(); });
say({ kind: 'open' });
