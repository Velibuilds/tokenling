'use strict';
// Approved work that an agent had to join with a newer main version, on the Rust engine only: when your one yes still counts, and when you are asked again. rust/test/run.js live adds these to the app's own tests.
const fs = require('fs'), path = require('path');
module.exports = ({ setup, assert, git, wait }) => {
  const clash = async (x) => { await x.job(); x.elsewhere('page.txt', 'two', 'zwei'); }, joining = (p) => /^Do this task[^]*conflict markers/.test(p), cards = (x) => { const d = path.join(x.root, 'approvals', 'waiting'); return fs.readdirSync(d); };
  // What the agents do, with something of its own for the one that joins or checks.
  const also = (x, when, what) => { const old = x.r.claude; x.r.claude = async (t, j, wd, mode, allow, n, p) => { const r = await old(t, j, wd, mode, allow, n, p); return (when(p) && (await what(wd, r))) || r; }; };
  const asks = async (x, want = ['first', 'elsewhere zwei']) => { await x.press(); const a = await x.asked(); assert.match(a.detail, /changed in the same place, so look at it once more/); assert.deepEqual(x.log(), want); assert(!('approved' in x.t(x.id))); return a; };
  const own = (x, f = 'page.txt') => fs.readFileSync(path.join(x.repo, f), 'utf8'), done = async (x) => { await x.press(); const t = await x.over(); assert.equal(t.live, true, t.step); return t; };
  return {
    async 'an error stops a job: Carry on picks it up in the same copy'() {
      const x = setup(); let broken = true; const old = x.r.claude; x.r.claude = async (...a) => (broken && a[3] === 'acceptEdits' ? { error: 'You have hit your limit' } : old(...a)); x.id = x.r.create({ project: 'P', folder: x.repo, text: 'Shout' }).id;
      const t = await x.till(() => x.t(x.id).stage === 'stopped' && x.t(x.id), 'the error'); assert.match(t.step, /^Stopped: .*limit/); assert.equal(t.cut, true); broken = false; assert.equal(x.r.carryOn(x.id), true); await x.asked(); await done(x); assert.deepEqual(x.log(), ['first', 'Shout']);
    },
    async 'GitHub can’t be reached: that is not a pass, and the build is still looked at later'() {
      const x = setup(); let n = 0; x.checks = (sha) => (n++ < 20 ? { off: true } : [{ name: 'build', state: sha === git(x.far, 'rev-parse', 'main') ? 'bad' : 'ok' }]); await x.job(); await x.press(); await x.till(() => /can’t be reached/.test(x.t(x.id).step), 'saying so'); assert(x.t(x.id).check); await x.till(() => !x.t(x.id).check, 'the answer'); assert(n > 20); assert.equal(x.t(x.id).live, false, x.t(x.id).step); assert(x.card('undo-' + x.id));
    },
    async 'Undo for work that went well, once'() {
      const x = setup(); await x.job(); await done(x); assert.match(own(x), /TWO/); assert.equal(x.r.undo(x.id), true); await x.till(() => x.t(x.id).undone, 'the undo'); assert.equal(x.log().length, 3); assert.doesNotMatch(x.main(), /TWO/); assert.doesNotMatch(own(x), /TWO/); assert.throws(() => x.r.undo(x.id), /nothing to take back/);
    },
    async 'Undo without an online copy goes into your own folder'() { const x = setup({ remote: false }); await x.job(); await done(x); assert.match(own(x), /TWO/); x.r.undo(x.id); await x.till(() => x.t(x.id).undone, 'the undo'); assert.doesNotMatch(own(x), /TWO/); assert.equal(git(x.repo, 'status', '--porcelain', '-uno'), ''); },
    async 'closed in the middle of Undo: it is done at the next start'() {
      const x = setup(); await x.job(); await done(x); x.r.stopAll(); const u = 'undo-' + x.id, f = path.join(x.root, 'tasks', x.id + '.json'); fs.writeFileSync(f, JSON.stringify({ ...x.t(x.id), step: 'Taking it back out' })); fs.writeFileSync(path.join(x.root, 'approvals', 'answered', u + '.json'), JSON.stringify({ id: u, kind: 'Live', bad: [], answer: 'approve', answeredAt: new Date().toISOString() })); x.make().recover(); await x.till(() => x.t(x.id).undone, 'the undo'); assert.equal(x.log().length, 3); assert.doesNotMatch(x.main(), /TWO/);
    },
    async 'no online copy and unsaved work in your folder: not live yet, and it goes in once it can'() {
      const x = setup({ remote: false }); await x.job(); fs.appendFileSync(path.join(x.repo, 'info.txt'), 'mine\n'); await x.press(); let t = await x.over(); assert.equal(t.live, false); assert.doesNotMatch(own(x), /TWO/); x.r.already(); await wait(100); assert.equal(x.t(x.id).live, false); git(x.repo, 'commit', '-qam', 'mine'); x.r.already(); await x.till(() => x.t(x.id).live === true, 'going in'); assert.match(own(x), /TWO/); assert.match(own(x, 'info.txt'), /mine/);
    },
    async 'a project without a first version is refused with what to do'() { const x = setup(); const d = path.join(x.root, '..', 'bare'); fs.mkdirSync(d); git(d, 'init', '-q'); assert.throws(() => x.r.create({ project: 'P', folder: d, text: 'Go' }), /no first version yet/); },
    async 'the same line changed elsewhere: an agent joins both, QA passes it, and it goes out on your one yes'() {
      const x = setup(); await clash(x); const n = x.prompts.length; await x.press(); const t = await x.over(); assert.equal(t.live, true, t.step); assert.equal(x.prompts.length, n + 2); assert.match(x.prompts.at(-2), /conflict markers[^]*page\.txt/); assert.match(x.prompts.at(-1), /^You are QA[^]*only joined with a newer main version/); assert.equal(x.main().split('\n')[1], 'both'); assert.deepEqual(x.log(), ['first', 'elsewhere zwei', 'Shout']); assert(!('approved' in t)); assert.deepEqual(cards(x), []);
    },
    async 'main changes in the same place once more while it is joined: joined again, still one yes'() {
      const x = setup(); await clash(x); let once = true; also(x, (p) => /^You are QA/.test(p) && once, () => { once = false; x.elsewhere('page.txt', 'zwei', 'deux'); }); await x.press(); const t = await x.over(); assert.equal(t.live, true, t.step); assert.equal(x.prompts.filter(joining).length, 2); assert.deepEqual(x.log(), ['first', 'elsewhere zwei', 'elsewhere deux', 'Shout']); assert.deepEqual(cards(x), []);
    },
    async 'two jobs on the same line, approved together: both go out, each on one yes'() {
      const x = setup(); await x.job('One'); const a = x.id; x.line = 'ZWO'; await x.job('Two'); const b = x.id; await Promise.all([x.press(a), x.press(b)]); for (const id of [a, b]) { x.id = id; const t = await x.over(); assert.equal(t.live, true, t.step); } assert.equal(x.log().length, 3); assert.deepEqual(cards(x), []);
    },
    async 'QA finds a problem after joining: nothing goes out, you are asked again'() { const x = setup(); await clash(x); x.verdict = 'FAIL'; const a = await asks(x); assert.equal(a.urgent, true); x.verdict = 'PASS'; await x.press(); assert.equal((await x.over()).live, true); },
    async 'it only passed after another fix: you are asked again'() { const x = setup(); await clash(x); let n = 0; also(x, (p) => /^You are QA/.test(p), () => ({ text: 'VERDICT: ' + (n++ ? 'PASS' : 'FAIL') })); assert.equal((await asks(x)).urgent, false); },
    async 'the agent changed a file you never said yes to: you are asked again'() { const x = setup(); await clash(x); also(x, joining, (wd) => fs.writeFileSync(path.join(wd, 'info.txt'), 'more\n')); assert.deepEqual((await asks(x)).files.sort(), ['info.txt', 'page.txt']); },
    async 'a conflict marker is left: you are asked again'() { const x = setup(); await clash(x); also(x, joining, (wd) => fs.appendFileSync(path.join(wd, 'page.txt'), '>>>>>>> left over\n')); await asks(x); },
    async 'the check leaves files behind and edits one: that is taken out again, and your yes sends only the work'() {
      const mess = (wd) => { fs.writeFileSync(path.join(wd, 'left [1].lock'), 'x'); fs.appendFileSync(path.join(wd, 'page.txt'), 'eight\n'); fs.rmSync(path.join(wd, 'info.txt')); };
      for (const how of ['plain', 'moved', 'joined']) { const x = setup(); also(x, (p) => /^You are QA/.test(p), mess); await x.job(); assert.deepEqual(x.card(x.id).files, ['page.txt']); if (how === 'moved') x.elsewhere('info.txt', 'info', 'news'); if (how === 'joined') x.elsewhere('page.txt', 'two', 'zwei'); await x.press(); const t = await x.over(); assert.equal(t.live, true, how + ': ' + t.step); assert(!/eight/.test(x.main())); assert.equal(x.main('info.txt'), how === 'moved' ? 'news' : 'info'); assert.equal(git(x.far, 'ls-tree', '--name-only', 'main'), 'info.txt\npage.txt'); assert.deepEqual(cards(x), []); }
    },
    async 'you asked for something else while it was joined: you are asked again'() { const x = setup(); await clash(x); also(x, joining, () => { assert.equal(x.r.add(x.id, 'Make it blue'), true); }); await asks(x); },
    async 'closed while it is joined: Carry on finishes it, and you are asked again'() {
      const x = setup(); await clash(x); let hit = false; also(x, joining, async () => { hit = true; await wait(1500); }); await x.press(); await x.till(() => hit, 'joining'); x.r.stopAll(); await wait(200); x.make().recover(); const t = await x.till(() => x.t(x.id).stage === 'stopped' && x.t(x.id), 'the cut'); assert.equal(t.cut, true); assert.equal(x.r.carryOn(x.id), true); await x.asked(); assert.deepEqual(x.log(), ['first', 'elsewhere zwei']);
    },
  };
};
