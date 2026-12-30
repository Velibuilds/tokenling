'use strict';
const assert = require('assert'), { Ask } = require('../src/ask'), { Acts } = require('../src/acts'), { pipeline, wanted, close, memory } = require('../src/board');
const state = { tasks: [], approvals: [], needs: [], chats: [] }, made = [], sent = [], seen = [], stopped = []; let say = '', saw = null;
const core = { list: [{ id: 'a', name: 'Web shop', kind: 'git', folders: ['C:\\x\\shop'] }, { id: 'b', name: 'Bus app', kind: 'git', folders: ['C:\\x\\bus'] }, { id: 'c', name: 'Notes', kind: 'folder', folders: ['C:\\x\\notes'] }, { id: 'd', name: 'Twin', kind: 'git', folders: ['C:\\1\\one'] }, { id: 'e', name: 'twin', kind: 'git', folders: ['C:\\2\\two'] }], state: () => state, task: (p, _d, text) => { made.push([p, text]); return { ok: true }; }, stopTask: (id) => { stopped.push(id); return { ok: true }; }, amend: async (id, text) => { sent.push([id, text]); return true; } };
const acts = new Acts({ core, show: (k) => seen.push('show ' + k), close: (k) => seen.push('close ' + k) });
const runner = { claude: async (_t, job, cwd, mode, _allow, _n, prompt, resume) => { saw = { cwd, mode, prompt, resume }; job.saw({ message: { content: [{ type: 'tool_use', name: 'Read', input: { file_path: '/a/page.html' } }] } }); return { text: say, session: 's1' }; } };
const job = (id, stage, o) => ({ id, stage, runner: true, project: 'Web shop', ask: 'Fix the header', step: 'Editing', updated: new Date().toISOString(), ...o });
(async () => {
  const a = new Ask({ runner, about: () => acts.about('C:\\x\\bus'), act: (o) => acts.act(o) }), go = async (q, answer, spoken) => { say = answer; assert(await a.ask(q, 'C:\\x', spoken)); return a.view().text; };
  assert.equal(await go('How many pages?', 'It has two pages.'), 'It has two pages.'); assert(a.view().steps.includes('Reading page.html')); assert.equal(saw.mode, 'dontAsk'); assert.match(saw.prompt, /Web shop \| C:\\x\\shop/); assert.match(saw.prompt, /Selected on the card: Bus app/); assert(!/voice call: the words/.test(saw.prompt));
  // Two things in one breath are two jobs.
  assert.equal(await go('do both', 'Web shop, the header. Bus app, the map.\nDO: {"do":"work","project":"web shop","task":"Fix the header"}\nDO: {"do":"work","project":"bus","task":"Fix the map"}', true), 'Web shop, the header. Bus app, the map.'); assert.deepEqual(made, [['a', 'Fix the header'], ['b', 'Fix the map']]); assert.equal(saw.resume, 's1'); assert.match(saw.prompt, /voice call: the words/);
  // Names that don't fit never start work, and the answer doesn't pretend it did.
  assert.match(await go('x', 'On it.\nDO: {"do":"work","project":"../secret","task":"x"}'), /^I couldn’t find/); assert.match(await go('x', 'On it.\nDO: {"do":"work","project":"Notes","task":"x"}'), /^Notes is a plain folder/); assert.match(await go('x', 'On it.\nDO: {"do":"work","project":"Twin","task":"x"}'), /^There is more than one/); assert.equal(made.length, 2);
  state.tasks = [job('j1', 'working'), job('j2', 'waiting'), job('j3', 'done')]; await go('shorter', 'Shorter.\nDO: {"do":"change","job":"j2","text":"Shorter"}'); assert.deepEqual(sent, [['j2', 'Shorter']]); await go('stop', 'Stopping.\nDO: {"do":"stop","job":"j1"}'); assert.deepEqual(stopped, ['j1']); assert.match(await go('stop', 'Ok.\nDO: {"do":"stop","job":"j2"}'), /Press No/);
  // Nothing Claude writes can approve.
  for (const x of ['{"do":"approve","job":"j2"}', '{"do":"answer","job":"j2","choice":"approve"}', '{"do":"show","what":"constructor"}']) assert.match(await go('approve', 'Ok.\nDO: ' + x), /^I (can’t|don’t)/);
  await go('usage', 'Here.\nDO: {"do":"show","what":"usage"}\nDO: {"do":"show","what":"pipeline"}\nDO: {"do":"close","what":"all"}'); assert.deepEqual(seen, ['show stats', 'show pipe', 'close all']); assert.match(await go('x', 'Ok.\nDO: {broken}'), /mixed up/);
  assert.equal(await a.ask('  ', 'x'), false); a.clear(); assert.equal(a.view(), null);
  // The pipeline: a bot per job, gone a little after the end. Closed stays closed until something new comes.
  const m = memory(), s = { tasks: [job('old', 'done'), job('n1', 'working')], approvals: [], needs: [], chats: [] }, look = (now) => { const p = pipeline(s, m, now); return [p.map((b) => [b.id, b.lane, b.state].join(' ')), wanted(s, m, p), p]; };
  let r = look(1e6); assert.deepEqual(r.slice(0, 2), [['n1 working busy'], ['pipe']]); close(s, m, r[2], 'pipe'); assert.deepEqual(look(1e6)[1], []);
  s.tasks.unshift(job('n2', 'heard')); assert.deepEqual(look(1e6)[1], ['pipe']); s.tasks[2].stage = 'waiting'; s.approvals = [{ id: 'n1' }]; assert.deepEqual(look(1e6).slice(0, 2), [['n1 waiting waiting', 'n2 heard busy'], ['pipe', 'yes']]);
  close(s, m, [], 'yes'); assert.deepEqual(look(1e6)[1], ['pipe']); s.needs = [{ id: 'q', project: 'Bus app', title: 'Ask' }]; assert.deepEqual(look(1e6)[1], ['pipe', 'yes']); assert.deepEqual(wanted({ approvals: [], needs: s.needs }, memory(), [{ id: 'q', state: 'waiting' }]), ['yes']);
  s.needs = []; s.approvals = []; s.tasks[0].stage = 'stopped'; s.tasks[2].stage = 'done'; assert.deepEqual(look(1e6)[0], ['n1 done done', 'n2 heard stopped']); assert.deepEqual(look(1e6 + 46e3)[0], ['n2 heard stopped']); assert.deepEqual(look(1e6 + 7e5).slice(0, 2), [[], []]);
  s.chats = [{ id: 'c', state: 'working', project: 'Bus app' }]; assert.deepEqual(look(3e6)[0], ['c working busy']); s.chats[0].state = 'idle'; assert.deepEqual(look(3e6 + 5e3)[0], ['c done done']); assert.deepEqual(look(3e6 + 25e3)[0], []);
  console.log('Ask checks passed');
})().catch((e) => { console.error(e); process.exit(1); });
