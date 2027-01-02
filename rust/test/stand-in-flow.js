'use strict';
// Plays Claude Code with the person's Chrome for rust/test/reels.js. It opens nothing: it copies practice files into a practice download folder.
const fs = require('fs'), path = require('path'), a = process.argv.slice(2), { how, log, clips, voice } = JSON.parse(process.env.FLOW_TEST), to = process.env.TOKENLING_DOWNLOADS; let p = '';
const say = (o) => console.log(JSON.stringify(o)), text = (t) => say({ type: 'assistant', message: { content: [{ type: 'text', text: t }] } }), tool = (name, input) => say({ type: 'assistant', message: { content: [{ type: 'tool_use', name: name.startsWith('!') ? name.slice(1) : 'mcp__claude-in-chrome__' + name, input }] } }), end = (o) => say({ type: 'result', is_error: false, result: typeof o === 'string' ? o : 'Done.\n' + JSON.stringify(o) }), save = (f, n) => fs.writeFileSync(path.join(to, n), fs.readFileSync(f)), nap = (ms) => new Promise((ok) => setTimeout(ok, ms));
process.stdin.on('data', (x) => { p += x; }).on('end', async () => {
  fs.appendFileSync(log, JSON.stringify({ args: a, prompt: p, tools: process.env.ENABLE_TOOL_SEARCH }) + '\n'); tool('tabs_context_mcp', {}); tool('navigate', { url: 'https://labs.google/flow' });
  if (how === 'signin') return end({ state: 'stopped', why: 'signin', words: 'The page asks to sign in.', pressed: [], made: [], voice: false });
  if (how === 'nonsense') return end('I am not sure what happened');
  if (how === 'away') { tool('navigate', { url: 'https://one.google.com/plans' }); await nap(20000); fs.writeFileSync(path.join(to, 'too-far.mp4'), 'x'); return end({ state: 'done', made: [1, 2], pressed: [1, 2], voice: true }); }
  if (how === 'code') { tool('!Bash', { command: 'echo' }); await nap(20000); fs.writeFileSync(path.join(to, 'too-far.mp4'), 'x'); return; }
  text('STEP shot 1'); save(clips[0], 'Oven_steam_2027.' + clips[0].split('.').pop()); await nap(60);
  if (how === 'credits') return end({ state: 'stopped', why: 'credits', words: 'No credits are left.', pressed: [1], made: [1], voice: false });
  text('STEP shot 2'); save(clips[1], 'Loaf_table_2027.' + clips[1].split('.').pop()); if (how === 'mixed') save(clips[1], 'holiday.mp4'); save(voice, 'speech.wav'); fs.writeFileSync(path.join(to, 'invoice.pdf'), 'not ours'); text('STEP voice');
  end({ state: 'done', why: '', words: 'All of it is saved.', pressed: [1, 2], made: [1, 2], voice: true });
});
