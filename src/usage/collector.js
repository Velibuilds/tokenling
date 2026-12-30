'use strict';

// Reads ~/.claude/projects/**/*.jsonl (Claude Code) plus OpenCode's SQLite
// store (see opencode-collector.js) and turns both into the aggregates the
// widgets render. Every bucket is tagged with its source so the UI can split
// the two apart.
//
// The corpus is ~870 MB across ~430 files, so a naive
// full re-parse on every refresh would be unusable. Two things make it cheap:
//
//   1. Per-file aggregates are cached with the file's size and a byte offset.
//      Transcripts are append-only, so an unchanged file is skipped entirely
//      and a grown file is read from the offset forward - never re-parsed.
//   2. Only lines containing "usage" are JSON.parsed. That field appears on
//      assistant messages only, which are a small minority of lines; the
//      substring test rejects the rest for the cost of a memchr.

const fs = require('fs');
const fsp = require('fs/promises');
const path = require('path');
const os = require('os');
const { StringDecoder } = require('string_decoder');
const { normalizeModel, costOf, rateFor } = require('./pricing');
const { refreshOpencode, freshState: freshOpencodeState } = require('./opencode-collector');

const PROJECTS_DIR = path.join(os.homedir(), '.claude', 'projects');
const CACHE_VERSION = 4;

/* ------------------------------------------------------------------ utils */

function localDate(d) {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

function addDays(iso, n) {
  const [y, m, d] = iso.split('-').map(Number);
  const dt = new Date(y, m - 1, d + n);
  return localDate(dt);
}

function emptyBucket() {
  // [input, output, cacheWrite5m, cacheWrite1h, cacheRead, messages, recordedCost]
  // recordedCost is only used by the "opencode" source, whose messages carry
  // an actual billed cost; the "claude" source derives cost from the rate
  // table at merge time instead.
  return [0, 0, 0, 0, 0, 0, 0];
}

function emptyFileAgg(size) {
  return {
    size,
    offset: 0,
    buckets: {},   // "YYYY-MM-DD|model" -> bucket
    projects: {},  // "YYYY-MM-DD|cwd"   -> [messages, tokens]
    hours: new Array(24).fill(0),
    sessions: {},  // sessionId -> { d, m, s, e, p }
  };
}

/* ------------------------------------------------------- transcript walk */

async function listTranscripts(dir) {
  const out = [];
  let entries;
  try {
    entries = await fsp.readdir(dir, { withFileTypes: true });
  } catch {
    return out;
  }
  for (const e of entries) {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) out.push(...(await listTranscripts(full)));
    else if (e.isFile() && e.name.endsWith('.jsonl')) out.push(full);
  }
  return out;
}

// Streams from `start` to EOF, handing complete lines to onLine. Resolves with
// the byte offset of the last newline seen, so a trailing partial line is left
// to be re-read on the next pass rather than silently dropped.
function streamLines(file, start, onLine) {
  return new Promise((resolve, reject) => {
    const decoder = new StringDecoder('utf8');
    let buf = '';
    let consumed = start;
    const stream = fs.createReadStream(file, { start });

    stream.on('data', (chunk) => {
      buf += decoder.write(chunk);
      let nl;
      while ((nl = buf.indexOf('\n')) !== -1) {
        const line = buf.slice(0, nl);
        buf = buf.slice(nl + 1);
        consumed += Buffer.byteLength(line, 'utf8') + 1;
        if (line.length) onLine(line);
      }
    });
    stream.on('end', () => {
      decoder.end();
      resolve(consumed);
    });
    stream.on('error', reject);
  });
}

/* ------------------------------------------------------------- ingestion */

function ingestLine(line, agg, fallbackProject) {
  // Cheap reject before paying for JSON.parse.
  if (line.indexOf('"usage"') === -1) return;

  let entry;
  try {
    entry = JSON.parse(line);
  } catch {
    return;
  }

  const msg = entry.message;
  const u = msg && msg.usage;
  if (!u) return;

  const ts = entry.timestamp ? new Date(entry.timestamp) : null;
  if (!ts || Number.isNaN(ts.getTime())) return;

  const date = localDate(ts);
  const model = normalizeModel(msg.model);

  // The 5m/1h split lives under cache_creation when present; older lines only
  // carry the flat total, which we attribute to the 5-minute rate.
  const cc = u.cache_creation || {};
  let w1h = cc.ephemeral_1h_input_tokens || 0;
  let w5 = cc.ephemeral_5m_input_tokens || 0;
  if (w1h === 0 && w5 === 0) w5 = u.cache_creation_input_tokens || 0;

  const inTok = u.input_tokens || 0;
  const outTok = u.output_tokens || 0;
  const readTok = u.cache_read_input_tokens || 0;

  const key = `${date}|${model}|claude`;
  const b = agg.buckets[key] || (agg.buckets[key] = emptyBucket());
  b[0] += inTok;
  b[1] += outTok;
  b[2] += w5;
  b[3] += w1h;
  b[4] += readTok;
  b[5] += 1;

  agg.hours[ts.getHours()] += 1;

  const cwd = entry.cwd || fallbackProject;
  if (cwd) {
    const pk = `${date}|${cwd}|claude`;
    const p = agg.projects[pk] || (agg.projects[pk] = [0, 0]);
    p[0] += 1;
    p[1] += inTok + outTok + w5 + w1h + readTok;
  }

  const sid = entry.sessionId || entry.session_id;
  if (sid) {
    const t = ts.getTime();
    const s = agg.sessions['cc:' + sid];
    if (!s) agg.sessions['cc:' + sid] = { d: date, m: 1, s: t, e: t, p: cwd || '' };
    else {
      s.m += 1;
      if (t < s.s) s.s = t;
      if (t > s.e) s.e = t;
    }
  }
}

/* ------------------------------------------------------------- the index */

class Collector {
  constructor(cachePath) {
    this.cachePath = cachePath;
    this.cache = { version: CACHE_VERSION, files: {} };
    this.busy = false;
  }

  async load() {
    try {
      const raw = await fsp.readFile(this.cachePath, 'utf8');
      const parsed = JSON.parse(raw);
      if (parsed && parsed.version === CACHE_VERSION && parsed.files) this.cache = parsed;
    } catch {
      /* first run, or a cache from an older schema - rebuild from scratch */
    }
  }

  async save() {
    await fsp.mkdir(path.dirname(this.cachePath), { recursive: true });
    await fsp.writeFile(this.cachePath, JSON.stringify(this.cache), 'utf8');
  }

  reset() {
    this.cache = { version: CACHE_VERSION, files: {} };
  }

  // onProgress({ done, total, phase })
  async refresh(onProgress = () => {}) {
    if (this.busy) return null;
    this.busy = true;
    try {
      const files = await listTranscripts(PROJECTS_DIR);
      const seen = new Set();
      let done = 0;
      let bytes = 0;

      onProgress({ done: 0, total: files.length, phase: 'scanning' });

      for (const file of files) {
        seen.add(file);
        let st;
        try {
          st = await fsp.stat(file);
        } catch {
          done++;
          continue;
        }
        bytes += st.size;

        const prev = this.cache.files[file];
        let agg;

        if (prev && prev.size === st.size) {
          // Untouched since the last pass - reuse wholesale.
          done++;
          if (done % 25 === 0) onProgress({ done, total: files.length, phase: 'reading' });
          continue;
        } else if (prev && st.size > prev.size && prev.offset <= st.size) {
          agg = prev;          // append-only growth: resume from the offset
          agg.size = st.size;
        } else {
          agg = emptyFileAgg(st.size); // truncated or rewritten: start over
        }

        // ~/.claude/projects/<encoded-cwd>/<session>.jsonl - the directory name
        // is a fallback for lines that carry no cwd of their own.
        const fallbackProject = decodeProjectDir(path.basename(path.dirname(file)));

        agg.offset = await streamLines(file, agg.offset, (line) =>
          ingestLine(line, agg, fallbackProject)
        );
        this.cache.files[file] = agg;

        done++;
        if (done % 5 === 0 || done === files.length) {
          onProgress({ done, total: files.length, phase: 'reading' });
        }
      }

      // Forget transcripts that have been deleted.
      for (const known of Object.keys(this.cache.files)) {
        if (!seen.has(known)) delete this.cache.files[known];
      }

      // OpenCode usage lives in its own SQLite store; fold it into the same
      // cache under the "opencode" source tag.
      if (!this.cache.opencode) this.cache.opencode = freshOpencodeState();
      try {
        await refreshOpencode(this.cache.opencode);
      } catch (err) {
        console.warn('[board] opencode store unavailable:', (err && err.message) || err);
      }

      onProgress({ done: files.length, total: files.length, phase: 'merging' });
      await this.save();
      return this.merge(files.length, bytes);
    } finally {
      this.busy = false;
    }
  }

  merge(fileCount, bytes) {
    const byDayModel = {};
    const byProjectDay = {};
    const hours = new Array(24).fill(0);
    const sessions = {};

    const aggs = Object.values(this.cache.files);
    if (this.cache.opencode && this.cache.opencode.agg) aggs.push(this.cache.opencode.agg);

    for (const agg of aggs) {
      for (const [k, b] of Object.entries(agg.buckets)) {
        const t = byDayModel[k] || (byDayModel[k] = emptyBucket());
        for (let i = 0; i < 7; i++) t[i] += b[i] || 0;
      }
      for (const [k, p] of Object.entries(agg.projects)) {
        const t = byProjectDay[k] || (byProjectDay[k] = [0, 0]);
        t[0] += p[0];
        t[1] += p[1];
      }
      for (let i = 0; i < 24; i++) hours[i] += agg.hours[i] || 0;
      for (const [id, s] of Object.entries(agg.sessions)) {
        const cur = sessions[id];
        if (!cur) sessions[id] = { ...s };
        else {
          cur.m += s.m;
          cur.s = Math.min(cur.s, s.s);
          cur.e = Math.max(cur.e, s.e);
        }
      }
    }

    /* --- days ------------------------------------------------------- */
    const dayMap = {};
    const modelMap = {};

    // Bucket keys are "date|model|source". The model segment may itself
    // contain a "/" (opencode provider/model ids) but never a "|".
    for (const [key, b] of Object.entries(byDayModel)) {
      const sep = key.indexOf('|');
      const last = key.lastIndexOf('|');
      const date = key.slice(0, sep);
      const source = sep === last ? 'claude' : key.slice(last + 1);
      const model = sep === last ? key.slice(sep + 1) : key.slice(sep + 1, last);
      const u = { in: b[0], out: b[1], w5: b[2], w1h: b[3], read: b[4] };
      const isOC = source === 'opencode';
      // OpenCode messages carry what the provider actually charged; Claude
      // transcripts carry only token counts, priced at API rates.
      const cost = isOC ? b[6] || 0 : costOf(model, u);
      const tokens = b[0] + b[1] + b[2] + b[3] + b[4];

      const d = dayMap[date] || (dayMap[date] = {
        date,
        tokens: 0, cost: 0, msgs: 0, in: 0, out: 0, cacheRead: 0, cacheWrite: 0,
        src: {
          claude:   { tokens: 0, cost: 0 },
          opencode: { tokens: 0, cost: 0 },
        },
      });
      d.tokens += tokens;
      d.cost += cost;
      d.msgs += b[5];
      d.in += b[0];
      d.out += b[1];
      d.cacheRead += b[4];
      d.cacheWrite += b[2] + b[3];
      d.src[source].tokens += tokens;
      d.src[source].cost += cost;

      const m = modelMap[`${model}|${source}`] || (modelMap[`${model}|${source}`] = {
        model,
        source,
        display: isOC ? model.slice(model.indexOf('/') + 1) || model : model,
        provider: isOC ? model.slice(0, model.indexOf('/')) || 'unknown' : 'anthropic',
        tokens: 0, cost: 0, msgs: 0, out: 0,
        priced: isOC ? true : rateFor(model).known,
      });
      m.tokens += tokens;
      m.cost += cost;
      m.msgs += b[5];
      m.out += b[1];
    }

    const days = Object.values(dayMap).sort((a, b) => (a.date < b.date ? -1 : 1));

    // Claude Code emits bookkeeping rows under a "<synthetic>" model that carry
    // no tokens. They are not a real model and must not reach the mix chart, nor
    // trip the "unpriced model" warning.
    const models = Object.values(modelMap)
      .filter((m) => m.tokens > 0)
      .sort((a, b) => b.tokens - a.tokens);
    const totalTokens = models.reduce((s, m) => s + m.tokens, 0) || 1;
    models.forEach((m) => (m.share = m.tokens / totalTokens));
    const anyUnpriced = models.some((m) => !m.priced);

    /* --- projects --------------------------------------------------- */
    const today = localDate(new Date());
    const weekStart = addDays(today, -6);
    const projAll = {};
    const proj7 = {};

    for (const [key, v] of Object.entries(byProjectDay)) {
      const sep = key.indexOf('|');
      const last = key.lastIndexOf('|');
      const date = key.slice(0, sep);
      const source = sep === last ? 'claude' : key.slice(last + 1);
      const cwd = sep === last ? key.slice(sep + 1) : key.slice(sep + 1, last);

      const a = projAll[cwd] || (projAll[cwd] = {
        path: cwd,
        name: shortName(cwd),
        msgs: 0, tokens: 0, lastDate: date,
        src: { claude: 0, opencode: 0 },
      });
      a.msgs += v[0];
      a.tokens += v[1];
      a.src[source] += v[1];
      if (date > a.lastDate) a.lastDate = date;

      if (date >= weekStart) {
        const w = proj7[cwd] || (proj7[cwd] = {
          path: cwd,
          name: shortName(cwd),
          msgs: 0, tokens: 0, lastDate: date,
          src: { claude: 0, opencode: 0 },
        });
        w.msgs += v[0];
        w.tokens += v[1];
        w.src[source] += v[1];
        if (date > w.lastDate) w.lastDate = date;
      }
    }

    const projects = Object.values(projAll).sort((a, b) => b.tokens - a.tokens);
    const projects7 = Object.values(proj7).sort((a, b) => b.tokens - a.tokens);

    /* --- sessions & streak ------------------------------------------ */
    const sessList = Object.values(sessions);
    let longestMs = 0;
    let longestId = null;
    for (const s of sessList) {
      const dur = s.e - s.s;
      if (dur > longestMs) {
        longestMs = dur;
        longestId = s;
      }
    }

    const activeDays = new Set(days.filter((d) => d.msgs > 0).map((d) => d.date));
    let streak = 0;
    // A streak that ended yesterday still counts as live until today is used.
    let cursor = activeDays.has(today) ? today : addDays(today, -1);
    while (activeDays.has(cursor)) {
      streak++;
      cursor = addDays(cursor, -1);
    }

    let best = 0;
    let run = 0;
    let prevDate = null;
    for (const d of days) {
      if (d.msgs === 0) continue;
      run = prevDate && addDays(prevDate, 1) === d.date ? run + 1 : 1;
      if (run > best) best = run;
      prevDate = d.date;
    }

    const totals = days.reduce(
      (s, d) => {
        s.tokens += d.tokens;
        s.cost += d.cost;
        s.msgs += d.msgs;
        s.out += d.out;
        s.cacheRead += d.cacheRead;
        return s;
      },
      { tokens: 0, cost: 0, msgs: 0, out: 0, cacheRead: 0 }
    );

    return {
      generatedAt: Date.now(),
      today,
      days,
      models,
      projects,
      projects7,
      hours,
      totals,
      anyUnpriced,
      sessions: {
        count: sessList.length,
        longestMs,
        longestProject: longestId ? shortName(longestId.p) : null,
        todayCount: sessList.filter((s) => s.d === today).length,
      },
      streak: { current: streak, best },
      firstDate: days.length ? days[0].date : null,
      lastDate: days.length ? days[days.length - 1].date : null,
      fileCount,
      bytes,
      opencodeMessages: (this.cache.opencode && this.cache.opencode.messages) || 0,
    };
  }
}

// "C--Code-web-shop" is Claude Code's encoding of
// a cwd. It is lossy (both "\" and "-" become "-"), so it is only ever used as
// a fallback when a line carries no cwd of its own.
function decodeProjectDir(name) {
  if (!name) return '';
  return name.replace(/^([A-Za-z])--/, '$1:\\').replace(/-/g, '\\');
}

function shortName(p) {
  if (!p) return 'unknown';
  const parts = String(p).split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] || p;
}

module.exports = { Collector, PROJECTS_DIR, localDate, addDays };
