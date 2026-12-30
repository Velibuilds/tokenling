'use strict';

// Reads OpenCode usage out of its local SQLite store and folds it into the
// same aggregate shape the Claude collector uses, tagged with source
// "opencode". OpenCode must never observe us: the database is opened
// read-only, and nothing is ever written to it.
//
// The store lives at ~/.local/share/opencode/opencode.db (WAL mode, written
// live by OpenCode while it runs - a read-only connection on the same user's
// files can attach to it without disturbing the writer). Assistant messages
// carry a `tokens` block and a recorded cost in their JSON `data` column,
// which is the OpenCode counterpart of the usage block in Claude transcripts.
//
// Incremental strategy: unlike Claude's append-only .jsonl files there is no
// byte offset to resume from, so instead a time watermark is kept and only
// messages created on or after watermark - OVERLAP are re-queried. Messages
// are ingested strictly once completed (they carry `time.completed`), and a
// completed message never changes, so ids inside the overlap window are
// remembered and skipped on the next pass.

const os = require('os');
const path = require('path');
const { DatabaseSync } = require('node:sqlite');

const DB_PATH = path.join(os.homedir(), '.local', 'share', 'opencode', 'opencode.db');

// A message may sit in flight (created but not yet completed) across several
// refreshes. Re-querying this far back guarantees it is seen again after it
// completes; the `recent` id set prevents double-counting meanwhile.
const OVERLAP_MS = 6 * 60 * 60 * 1000;

/* ------------------------------------------------------------------ utils */

function localDate(d) {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

// Same layout as collector.js's emptyBucket:
// [input, output, cacheWrite, cacheWrite1h, cacheRead, messages, recordedCost]
function emptyBucket() {
  return [0, 0, 0, 0, 0, 0, 0];
}

function freshState() {
  return {
    watermark: 0,  // newest message time_created ingested so far (ms epoch)
    recent: {},    // message id -> time_created, for ids inside the overlap
    agg: {
      size: 0,
      offset: 0,
      buckets: {},   // "YYYY-MM-DD|provider/model|opencode" -> bucket
      projects: {},  // "YYYY-MM-DD|cwd|opencode"               -> [messages, tokens]
      hours: new Array(24).fill(0),
      sessions: {},  // "oc:<sessionId>" -> { d, m, s, e, p }
    },
    messages: 0,   // completed assistant messages ingested
  };
}

/* ------------------------------------------------------------- ingestion */

function ingestMessage(entry, sessionId, tc, agg) {
  const t = entry.tokens || {};
  const cache = t.cache || {};
  const inTok = t.input || 0;
  const outTok = (t.output || 0) + (t.reasoning || 0);
  const readTok = cache.read || 0;
  const writeTok = cache.write || 0;
  const cost = Number(entry.cost) || 0;

  const date = localDate(new Date(tc));
  const model = `${entry.providerID || 'unknown'}/${entry.modelID || 'unknown'}`;

  const key = `${date}|${model}|opencode`;
  const b = agg.buckets[key] || (agg.buckets[key] = emptyBucket());
  b[0] += inTok;
  b[1] += outTok;
  b[2] += writeTok;
  b[4] += readTok;
  b[5] += 1;
  b[6] += cost;

  agg.hours[new Date(tc).getHours()] += 1;

  const cwd = entry.path && entry.path.cwd;
  if (cwd) {
    const pk = `${date}|${cwd}|opencode`;
    const p = agg.projects[pk] || (agg.projects[pk] = [0, 0]);
    p[0] += 1;
    p[1] += inTok + outTok + readTok + writeTok;
  }

  if (sessionId) {
    const ts = tc;
    const s = agg.sessions['oc:' + sessionId];
    if (!s) agg.sessions['oc:' + sessionId] = { d: date, m: 1, s: ts, e: ts, p: cwd || '' };
    else {
      s.m += 1;
      if (ts < s.s) s.s = ts;
      if (ts > s.e) s.e = ts;
    }
  }
}

/* ------------------------------------------------------------- the pass */

// Mutates `state` (see freshState). Resolves with the number of newly
// ingested messages. Any failure (OpenCode not installed, store locked out
// from under us) resolves with 0 and leaves the state untouched.
async function refreshOpencode(state) {
  let db;
  try {
    db = new DatabaseSync(DB_PATH, { readOnly: true });
  } catch {
    return 0; // no OpenCode store (yet) - nothing to add
  }

  try {
    const since = Math.max(0, (state.watermark || 0) - OVERLAP_MS);
    const rows = db
      .prepare('SELECT id, session_id, time_created, data FROM message WHERE time_created >= ?')
      .all(since);

    let added = 0;
    let maxTs = state.watermark || 0;

    for (const row of rows) {
      const tc = Number(row.time_created) || 0;
      if (tc > maxTs) maxTs = tc;

      // Already ingested (completed messages never change).
      if (state.recent[row.id]) continue;

      // Cheap reject before paying for JSON.parse: only completed assistant
      // messages carry a tokens block and a completion timestamp.
      const raw = row.data;
      if (typeof raw !== 'string') continue;
      if (raw.indexOf('"tokens"') === -1) continue;
      if (raw.indexOf('"completed"') === -1) continue;

      let entry;
      try {
        entry = JSON.parse(raw);
      } catch {
        continue;
      }
      if (!entry || entry.role !== 'assistant' || !entry.tokens) continue;
      if (!entry.time || !entry.time.completed) continue;

      ingestMessage(entry, row.session_id, tc, state.agg);
      state.recent[row.id] = tc;
      state.messages += 1;
      added++;
    }

    state.watermark = maxTs;

    // Ids older than the overlap window can never be seen again by the query.
    const cutoff = state.watermark - OVERLAP_MS;
    for (const id of Object.keys(state.recent)) {
      if (state.recent[id] < cutoff) delete state.recent[id];
    }

    return added;
  } finally {
    db.close();
  }
}

module.exports = { refreshOpencode, freshState, DB_PATH };
