'use strict';

// USD per 1,000,000 tokens. Anthropic first-party API rates.
//
// Cache multipliers apply to the model's INPUT rate:
//   cache write, 5-minute TTL -> 1.25x
//   cache write, 1-hour TTL   -> 2.00x
//   cache read                -> 0.10x
//
// IMPORTANT: these are API-equivalent rates. Claude Code on a subscription
// plan is not billed this way - the numbers this app shows are "what this
// usage would have cost through the API", which is the only meaningful unit
// available from the local transcripts. The UI labels it as such.
const RATES = {
  'claude-fable-5':   { in: 10, out: 50 },
  'claude-mythos-5':  { in: 10, out: 50 },
  'claude-opus-5':    { in: 5,  out: 25 },
  'claude-opus-4-8':  { in: 5,  out: 25 },
  'claude-opus-4-7':  { in: 5,  out: 25 },
  'claude-opus-4-6':  { in: 5,  out: 25 },
  'claude-opus-4-5':  { in: 5,  out: 25 },
  'claude-sonnet-5':  { in: 3,  out: 15 },
  'claude-sonnet-4-6':{ in: 3,  out: 15 },
  'claude-sonnet-4-5':{ in: 3,  out: 15 },
  'claude-haiku-4-5': { in: 1,  out: 5  },
};

// Anything not in RATES is priced at the Opus tier and flagged, so the UI can
// mark the figure as an estimate rather than silently inventing a rate.
const FALLBACK = { in: 5, out: 25 };

const CACHE_WRITE_5M = 1.25;
const CACHE_WRITE_1H = 2.0;
const CACHE_READ     = 0.1;

// Transcripts carry ids like "claude-opus-5[1m]"; Bedrock/Vertex add prefixes
// and some older ids carry a date suffix. Fold them all onto the base id.
function normalizeModel(id) {
  if (!id) return 'unknown';
  return String(id)
    .replace(/\[[^\]]*\]$/, '')
    .replace(/^anthropic\./, '')
    .replace(/^(?:us|eu|apac)\./, '')
    .replace(/@\d{8}$/, '')
    .replace(/-\d{8}$/, '');
}

function rateFor(model) {
  const r = RATES[model];
  return r ? { ...r, known: true } : { ...FALLBACK, known: false };
}

// u: { in, out, w5, w1h, read } raw token counts
function costOf(model, u) {
  const r = rateFor(model);
  const inputDollars =
    (u.in   || 0) * r.in +
    (u.w5   || 0) * r.in * CACHE_WRITE_5M +
    (u.w1h  || 0) * r.in * CACHE_WRITE_1H +
    (u.read || 0) * r.in * CACHE_READ;
  const outputDollars = (u.out || 0) * r.out;
  return (inputDollars + outputDollars) / 1e6;
}

module.exports = { RATES, normalizeModel, rateFor, costOf, CACHE_WRITE_5M, CACHE_WRITE_1H, CACHE_READ };
