'use strict';
// Reads and answers the plain files in the Everything Claude folder. No model, account or network involved.
const fs = require('fs'), path = require('path');
const STAGES = ['heard', 'planned', 'working', 'qa', 'waiting', 'done'];
const okId = (s) => typeof s === 'string' && /^[a-z0-9][a-z0-9-]{0,80}$/i.test(s);
const DIRS = ['memory', 'projects', 'meetings', 'tasks', 'decisions', 'approvals/waiting', 'approvals/answered', 'skills', 'models', 'log'];

function ensure(root) { for (const d of DIRS) fs.mkdirSync(path.join(root, d), { recursive: true }); }
function readDir(dir, bad) {
  let names = []; try { names = fs.readdirSync(dir); } catch { return []; }
  const out = [];
  for (const n of names) {
    if (!n.endsWith('.json')) continue;
    try { const o = JSON.parse(fs.readFileSync(path.join(dir, n), 'utf8').replace(/^\uFEFF/, '')); if (o && okId(o.id) && n === o.id + '.json') out.push(o); else bad.push(n); }
    catch { bad.push(n); }
  }
  return out;
}
function readAll(root) {
  const bad = [];
  const byNew = (a, b) => String(b.updated || '').localeCompare(String(a.updated || ''));
  const tasks = readDir(path.join(root, 'tasks'), bad).sort(byNew);
  for (const t of tasks) if (!STAGES.includes(t.stage) && t.stage !== 'stopped') { bad.push(t.id + '.json'); t.stage = 'heard'; }
  const approvals = readDir(path.join(root, 'approvals', 'waiting'), bad).sort((a, b) => (b.urgent === true) - (a.urgent === true) || byNew(b, a));
  const decisions = readDir(path.join(root, 'decisions'), bad).sort(byNew);
  let health = []; try { health = JSON.parse(fs.readFileSync(path.join(root, 'health.json'), 'utf8')).jobs || []; } catch (e) { if (e.code !== 'ENOENT') bad.push('health.json'); }
  return { stages: STAGES, tasks, approvals, decisions, health, bad };
}
// Only records the answer. The step that sends, commits or pushes reads it later.
function answer(root, id, choice, note) {
  if (!okId(id) || !['approve', 'change', 'no'].includes(choice)) throw new Error('Not a valid answer');
  note = String(note || '').trim().slice(0, 2000);
  if (choice === 'change' && !note) throw new Error('Say what to change');
  const from = path.join(root, 'approvals', 'waiting', id + '.json'), dir = path.join(root, 'approvals', 'answered'), to = path.join(dir, id + '.json');
  const item = JSON.parse(fs.readFileSync(from, 'utf8').replace(/^\uFEFF/, ''));
  if (fs.existsSync(to)) throw new Error('Already answered');
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(to, JSON.stringify({ ...item, answer: choice, note, answeredAt: new Date().toISOString() }, null, 2), { flag: 'wx' });
  fs.unlinkSync(from);
  return true;
}
module.exports = { STAGES, ensure, readAll, answer };
