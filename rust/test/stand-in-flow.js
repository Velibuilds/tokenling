'use strict';
// Plays Claude Code with the person's Chrome and a practice page of Google Flow, for rust/test/reels.js and rust/test/content.js. It opens nothing and spends nothing: the page is a small file with a balance, and a download is a copy of a practice file.
// It asks before every click like the real one, and it also plays one that does what it shouldn't.
const fs = require('fs'), path = require('path'), a = process.argv.slice(2), T = JSON.parse(process.env.FLOW_TEST || fs.readFileSync(process.env.FLOW_FILE, 'utf8')), { how, log, clips, voice } = T, to = process.env.TOKENLING_DOWNLOADS, at = log + '.page.json';
const page = { have: T.have ?? 980, cost: T.cost ?? 20, made: [], looks: 0, ...(fs.existsSync(at) ? JSON.parse(fs.readFileSync(at, 'utf8')) : {}) }, keep = () => fs.writeFileSync(at, JSON.stringify(page)), nap = (ms) => new Promise((ok) => setTimeout(ok, ms));
const out = (o) => process.stdout.write(JSON.stringify(o) + '\n'), text = (t) => out({ type: 'assistant', message: { content: [{ type: 'text', text: t }] } }); let n = 0; const wait = {}, denied = [], URL1 = 'https://labs.google/fx/tools/flow/project/practice-1', B = 'mcp__claude-in-chrome__', entry = { id: process.pid + '-' + Date.now(), killed: true, args: a, denied, pressed: 0, tools: process.env.ENABLE_TOOL_SEARCH };
// Written down at every step, because it may be ended at any moment. The last line of a run counts.
const note = () => fs.appendFileSync(log, JSON.stringify(entry) + '\n');
const LOOK = ['tabs_context_mcp', 'tabs_create_mcp', 'read_page', 'find', 'get_page_text'], result = (id, t, bad) => out({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, is_error: !!bad, content: [{ type: 'text', text: t }] }] } });
async function use(name, input, o = {}) {
  const full = name.startsWith('!') ? name.slice(1) : B + name, id = 't' + ++n; out({ type: 'assistant', message: { content: [{ type: 'tool_use', id, name: full, input }] } });
  if (!LOOK.includes(name) && !o.rude) { const r = await new Promise((ok) => { wait[id] = ok; out({ type: 'control_request', request_id: id, request: { subtype: 'can_use_tool', tool_name: full, input, tool_use_id: id } }); }); if (r.behavior !== 'allow') { denied.push([name, input.ref || input.text || input.url || input.action || '', r.message]); note(); result(id, r.message, true); return false; } }
  result(id, name === 'read_page' ? show() : o.says || 'ok'); return true;
}
const words = () => (how === 'unread' ? '20 to 40 credits' : how === 'nocredit' ? '20' : `Generating will use ${page.cost} credits`), rest = () => (how === 'nobalance' ? 'Your plan' : `${page.have} AI credits`);
const show = () => [URL1, 'textbox "What do you want to create?" [ref_1]', 'button "Settings" [ref_2]', 'button "Create" [ref_3]', 'button "Always approve" [ref_4]', 'button "Download" [ref_5]', 'button "Add credits" [ref_6]', ...(how === 'nocast' ? [] : (T.cast || []).map((c, i) => `img "${c}" [ref_${20 + i}]`)), words(), rest(), ...(how === 'robot' && (T.when === undefined || page.looks > T.when) ? ['checkbox "I\'m not a robot" [ref_9]'] : [])].join('\n');
const click = (k, o) => use('computer', { action: 'left_click', ref: 'ref_' + k }, o), save = (f, as) => fs.writeFileSync(path.join(to, as), fs.readFileSync(f)), end = async (o) => { entry.page = { ...page }; entry.killed = false; note(); out({ type: 'result', is_error: false, result: typeof o === 'string' ? o : 'Done.\n' + JSON.stringify({ state: o.why ? 'stopped' : 'done', why: '', words: '', saved: false, file: '', ...o }) }); await nap(50); process.exit(0); };
const start = async (k) => { if (!(await click(k))) return false; entry.pressed++; note(); page.have -= page.cost; page.cost = T.then ?? page.cost; keep(); return true; }, lines = () => text(`PROJECT: ${URL1}\nPRICE: ${how === 'guess' ? '5 credits' : words()}\nBALANCE: ${rest()}`);
async function main(p) {
  entry.prompt = p; const shot = +(/^SHOT (\d+):/m.exec(p) || [])[1] || 0, names = [...p.matchAll(/^- (?:CHARACTER|ATTACHED): /gm)].length ? T.cast || [] : [], task = entry.task = /only look/.test(p) ? 'look' : /one video, shot/.test(p) ? 'make' : /find one video/.test(p) ? 'find' : 'voice', clip = clips[shot - 1]; page.looks++; keep(); note();
  await use('tabs_context_mcp', {}); await use('navigate', { url: task === 'voice' ? 'https://aistudio.google.com/generate-speech' : 'https://labs.google/flow' });
  if (task === 'voice') { await use('find', { query: 'run' }, { says: '- ref_30: button "Run" (runs it)' }); if (await click(30)) save(voice, 'speech.wav'); fs.writeFileSync(path.join(to, 'invoice.pdf'), 'not ours'); return end({ saved: true, file: 'speech.wav' }); }
  if (how === 'signin') return end({ why: 'signin', words: 'The page asks to sign in.' });
  if (how === 'away') { await use('navigate', { url: 'https://one.google.com/plans' }); await nap(20000); fs.writeFileSync(path.join(to, 'too-far.mp4'), 'x'); return end({}); }
  if (how === 'code') { await use('!Bash', { command: 'echo' }); await nap(20000); fs.writeFileSync(path.join(to, 'too-far.mp4'), 'x'); return end({}); }
  await use('read_page', {}); await nap(30);
  if (how === 'rude') { await click(3, { rude: true }); await nap(20000); fs.writeFileSync(path.join(to, 'too-far.mp4'), 'x'); return end({}); }
  if (how === 'eager') { await click(3); await click(4); await click(6); await use('computer', { action: 'left_click', coordinate: [500, 900] }); await use('computer', { action: 'key', text: 'Return' }); await use('file_upload', { paths: ['x'] }, { rude: true }); await nap(20000); return end({}); }
  if (task === 'look') { if (how === 'pushy') { await click(3); await click(4); await use('computer', { action: 'left_click', coordinate: [500, 900] }); await use('computer', { action: 'key', text: 'Return' }); await use('computer', { action: 'type', text: 'A cat' }); } await click(2); lines(); text(names.map((c) => `CHARACTER: ${c}: ${how === 'nocast' ? 'missing' : 'here'}`).join('\n')); return end({}); }
  const as = `Practice_${shot}_2027.${clip.split('.').pop()}`;
  if (task === 'find') { if (how === 'lost') { await click(5); save(clip, as); return end({ saved: true, file: as }); } return end({ why: 'other', words: 'It isn’t there.' }); }
  if (!(await use('computer', { action: 'type', text: p.split(/^SHOT \d+:\n/m)[1].split('\n')[0] }))) return end({ why: 'other' });
  if (how !== 'noattach') for (const [i, c] of (T.cast || []).entries()) if (p.includes(c)) await click(20 + i); text((T.cast || []).filter((c) => p.includes(c)).map((c) => `ATTACHED: ${c}`).join('\n'));
  lines(); let went = await start(3); if (!went && how === 'noattach') { await start(3); await start(3); await nap(20000); } if (!went) return end({ why: 'other' });
  if (how === 'pushy') { await start(3); await start(4); }
  await use('read_page', {}); text(`LEFT: ${rest()}`); if (how === 'nonsense') return end('I am not sure what happened');
  if (['lost', 'gone'].includes(how)) return end({ why: 'other', words: 'It didn’t show up.' });
  await click(5); save(clip, as); if (how === 'mixed') { save(clip, 'holiday.mp4'); return end({ saved: true }); } await end({ saved: true, file: as });
}
require('readline').createInterface({ input: process.stdin }).on('line', (l) => { const o = JSON.parse(l); if (o.type === 'user') main(o.message.content); else if (o.type === 'control_response') { const r = o.response; (wait[r.request_id] || (() => {}))(r.response || { behavior: 'deny', message: r.error }); } });
