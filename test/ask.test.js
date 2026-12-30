'use strict';
const assert = require('assert'), path = require('path'), { Ask } = require('../src/ask');
const A = path.join('x', 'Shop'), B = path.join('x', 'Bus app'), made = []; let say = '', saw = null;
const runner = { claude: async (_t, job, cwd, mode, _allow, _n, prompt, resume) => { saw = { cwd, mode, prompt, resume }; job.saw({ message: { content: [{ type: 'tool_use', name: 'Read', input: { file_path: '/a/page.html' } }] } }); return { text: say, session: 's1' }; }, create: (o) => { made.push(o); return { id: 't' + made.length }; }, read: () => ({ stage: 'working', agent: 'Builder', step: 'Editing page.html' }), stop: () => true };
(async () => {
  const a = new Ask(runner); say = 'It has two pages.'; await a.ask('How many pages?', A, [A, B]);
  assert.equal(a.view().text, 'It has two pages.'); assert(a.view().steps.includes('Reading page.html')); assert.equal(saw.mode, 'dontAsk'); assert.equal(made.length, 0);
  say = 'They will fix it.\nPROJECT: Bus app\nTASK: Fix the header\nand the footer'; await a.ask('fix it', A, [A, B]);
  assert.equal(saw.resume, 's1'); assert.deepEqual(made[0], { project: 'Shop', folder: A, text: 'Fix the header\nand the footer' }); assert.equal(a.view().state, 'Building'); assert(a.view().busy); // a picked project always wins
  await a.ask('fix the bus one', 'x', [A, B]); assert.equal(saw.resume, undefined); assert.equal(made[1].folder, B);
  say = 'Sure.\nPROJECT: ../secret\nTASK: x'; await a.ask('fix', 'x', [A, B]); assert.equal(made.length, 2); assert.match(a.view().text, /Which project/);
  assert.equal(await a.ask('  ', A, [A]), false); a.clear(); assert.equal(a.view(), null); console.log('Ask checks passed');
})().catch((e) => { console.error(e); process.exit(1); });
