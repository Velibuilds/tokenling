'use strict';
// Which item the yes card shows. It follows the item's id, so new or urgent items can't push it away while you read.
function place(list, id, at) {
  if (!list.length) return { at: 0, id: '', gone: false };
  const i = id ? list.findIndex((a) => a.id === id) : 0; if (i >= 0) return { at: i, id: list[i].id, gone: false };
  const near = Math.min(at, list.length - 1); return { at: near, id: list[near].id, gone: true };
}
// The item after the one on show, back to the first at the end.
function after(list, id, at) { if (!list.length) return place(list, id, at); const next = (place(list, id, at).at + 1) % list.length; return { at: next, id: list[next].id, gone: false }; }
if (typeof module !== 'undefined') module.exports = { place, after }; // for the test, the cards load this as a plain script
