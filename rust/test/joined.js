'use strict';
// Approved work that an agent had to join with a newer main version, on the Rust engine only: when your one yes still counts, and when you are asked again. rust/test/run.js live adds these to the app's own tests.
const fs = require('fs'), path = require('path');
module.exports = ({ setup, assert, git, wait }) => {
  const clash = async (x) => { await x.job(); x.elsewhere('page.txt', 'two', 'zwei'); }, joining = (p) => /^Do this task[^]*conflict markers/.test(p), cards = (x) => { const d = path.join(x.root, 'approvals', 'waiting'); return fs.readdirSync(d); };
  // What the agents do, with something of its own for the one that joins or checks.
  const also = (x, when, what) => { const old = x.r.claude; x.r.claude = async (t, j, wd, mode, allow, n, p) => { const r = await old(t, j, wd, mode, allow, n, p); return (when(p) && (await what(wd, r))) || r; }; };
  const asks = async (x, want = ['first', 'elsewhere zwei']) => { await x.press(); const a = await x.asked(); assert.match(a.detail, /changed in the same place, so look at it once more/); assert.deepEqual(x.log(), want); assert(!('approved' in x.t(x.id))); return a; };
  return {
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
