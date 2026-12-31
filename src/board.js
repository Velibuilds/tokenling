'use strict';
// What is on the screen besides Claude: the pipeline while anything moves, and Your yes while something needs you.
// mem remembers what was seen and what you closed.
const BUSY = ['heard', 'planned', 'working', 'qa'], AFTER = { done: 45e3, stopped: 6e5 }, AGENT = 20e3, CUT = 864e5;
const memory = () => ({ ends: new Map(), lanes: new Map(), agents: new Map(), order: new Map(), closed: {} });
// One bot per job, in the lane it is in now. Agents you run in Orca yourself walk along with them.
function pipeline(s, mem, now = Date.now()) {
  const out = [], bot = (id, project, lane, state, step, job, cut) => out.push({ id, project, lane, state, step: String(step || '').slice(0, 160), job: !!job, cut: !!cut });
  for (const t of s.tasks.filter((x) => x.runner || s.demo).reverse()) {
    if (BUSY.includes(t.stage) || t.stage === 'waiting') { mem.ends.set(t.id, 0); mem.lanes.set(t.id, t.stage); bot(t.id, t.project, t.stage, t.stage === 'waiting' && s.approvals.some((a) => a.id === t.id) ? 'waiting' : 'busy', t.step, true); continue; }
    if (t.stage === 'stopped' && t.cut === true) { if (now - Date.parse(t.updated) < CUT) bot(t.id, t.project, mem.lanes.get(t.id) || 'working', 'stopped', t.step, true, true); continue; } // cut off by closing: it can still carry on
    if (!mem.ends.has(t.id)) continue; if (!mem.ends.get(t.id)) mem.ends.set(t.id, now); // finished before Tokenling started: old news
    if (now - mem.ends.get(t.id) < (AFTER[t.stage] || 0)) bot(t.id, t.project, t.stage === 'done' ? 'done' : mem.lanes.get(t.id) || 'working', t.stage, t.step, true);
  }
  for (const h of s.hearing || []) bot(h.id, h.title, h.lane || 'heard', h.failed ? 'stopped' : 'busy', h.step ? h.step : h.failed ? 'Couldn’t read it: ' + h.why : 'Reading the meeting');
  for (const a of s.approvals) if (!s.tasks.some((t) => t.id === a.id)) bot(a.id, a.project || 'No project yet', 'waiting', 'waiting', a.title);
  for (const c of s.chats || []) if (c.state === 'working') mem.agents.set(c.id, { project: c.project, step: c.step, at: now }); else if (c.state === 'waiting') mem.agents.delete(c.id);
  const needs = s.needs || []; for (const n of needs) { mem.agents.delete(n.id); bot(n.id, n.project, 'waiting', 'waiting', n.title); }
  for (const [id, a] of mem.agents) if (now - a.at < AGENT) bot(id, a.project, a.at === now ? 'working' : 'done', a.at === now ? 'busy' : 'done', a.step); else mem.agents.delete(id);
  for (const b of out) if (!mem.order.has(b.id)) mem.order.set(b.id, mem.order.size); return out.sort((a, b) => mem.order.get(a.id) - mem.order.get(b.id)); // bots keep their place
}
const yesIds = (s) => [...s.approvals, ...(s.needs || [])].map((x) => x.id);
// A widget you closed stays closed until something new turns up in it.
function wanted(s, mem, pipe) {
  const keep = (key, ids) => { const c = mem.closed[key]; if (c && ids.some((i) => !c.has(i))) delete mem.closed[key]; return ids.length && !mem.closed[key] ? [key] : []; };
  return [...keep('pipe', pipe.filter((b) => b.job || b.state !== 'waiting').map((b) => b.id)), // an agent that only waits for you is on Your yes already
    ...keep('yes', yesIds(s))];
}
const close = (s, mem, pipe, key) => { mem.closed[key] = new Set(key === 'pipe' ? pipe.map((b) => b.id) : yesIds(s)); };
module.exports = { pipeline, wanted, close, memory, BUSY };
