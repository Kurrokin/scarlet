'use strict';
// Left and right with the playback bar off the screen (the owner, 2026-12-26): the bar comes with its time bar lit, and the video moves.
const test = require('node:test'), assert = require('node:assert/strict'), vm = require('node:vm');
const { readFileSync } = require('node:fs'), { join } = require('node:path');

function keys(kind, { hidden = true, next = false } = {}) {
  const source = readFileSync(join(__dirname, '../app/catalog/' + kind + '.js'), 'utf8');
  const from = source.indexOf("document.addEventListener('keydown'"), to = source.indexOf('\n});\n', from) + 5;
  const did = [], bar = { hidden }, node = { classList: { contains: () => bar.hidden }, matches: () => false };
  let press;
  const context = vm.createContext({
    document: { addEventListener: (_, f) => { press = f; }, activeElement: node }, $: () => node, overlay: { innerHTML: '' }, hold: null, heldKey: false,
    player: { querySelector: () => null, querySelectorAll: () => [] }, watch: { row: 'bottom', time: 50 },
    remoteColor: () => false, remotePointer: { resume() {} }, clearPreview() {}, upNextShown: () => next,
    showControls() { bar.hidden = false; did.push('bar'); }, focusTimeline() { context.watch.row = 'timeline'; did.push('time bar'); },
    playbackRow: row => did.push(row), focus() {}, action: a => did.push(a)
  });
  vm.runInContext(source.slice(from, to), context);
  return { did, press: k => press({ keyCode: k, target: node, preventDefault() {} }) };
}
for (const kind of ['tv', 'anime']) test(kind + ': the first arrow shows the bar and moves the video, the next goes on', () => {
  const right = keys(kind), left = keys(kind);
  right.press(39); left.press(37);
  assert.deepEqual([right.did, left.did], [['bar', 'time bar', 'forward'], ['bar', 'time bar', 'rewind']]);
  right.press(39);
  assert.deepEqual(right.did.slice(3), ['bar', 'forward']);
  const down = keys(kind), card = keys(kind, { next: true }), shown = keys(kind, { hidden: false });
  down.press(40); card.press(39); shown.press(39);
  // Up and down only show it, so does an arrow over Up next; with the bar there an arrow walks its buttons as before.
  assert.deepEqual([down.did, card.did, shown.did], [['bar'], ['bar'], ['bar']]);
});
