'use strict';
// The yes card stays on the item you are reading, whatever is added, sorted or answered elsewhere.
const assert = require('assert'), { place, after } = require('../src/place');
const l = (...ids) => ids.map((id) => ({ id }));
// The first look, and an empty list.
assert.deepEqual(place(l('a', 'b'), '', 0), { at: 0, id: 'a', gone: false });
assert.deepEqual(place([], '', 0), { at: 0, id: '', gone: false });
// An urgent one lands on top: same item, new position.
assert.deepEqual(place(l('urgent', 'a', 'b'), 'a', 0), { at: 1, id: 'a', gone: false });
assert.deepEqual(place(l('b', 'c'), 'c', 2), { at: 1, id: 'c', gone: false });
// The one on show was answered elsewhere, at the start, in the middle and at the end.
assert.deepEqual(place(l('b', 'c'), 'a', 0), { at: 0, id: 'b', gone: true });
assert.deepEqual(place(l('a', 'c'), 'b', 1), { at: 1, id: 'c', gone: true });
assert.deepEqual(place(l('a', 'b'), 'c', 2), { at: 1, id: 'b', gone: true });
// The last one goes, then a new one comes: that is a first look again, not a swap.
const none = place([], 'a', 0); assert.deepEqual(none, { at: 0, id: '', gone: false });
assert.deepEqual(place(l('new'), none.id, none.at), { at: 0, id: 'new', gone: false });
// Next moves on, goes back to the first at the end, and counts from where the item is now.
assert.deepEqual(after(l('a', 'b'), 'a', 0), { at: 1, id: 'b', gone: false });
assert.deepEqual(after(l('a', 'b'), 'b', 1), { at: 0, id: 'a', gone: false });
assert.deepEqual(after(l('urgent', 'a'), 'a', 0), { at: 0, id: 'urgent', gone: false });
assert.deepEqual(after(l('a'), 'a', 0), { at: 0, id: 'a', gone: false });
assert.deepEqual(after([], 'a', 0), { at: 0, id: '', gone: false });
console.log('The yes card keeps its place');
