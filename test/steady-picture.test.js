'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict');
const create = require('../tv/steady-picture');
function tv(home, moment) {
  const h = { sdr: home, sdrALLM: moment, set: [] };
  h.keep = create({ log() {}, luna: async (uri, p) => {
    assert.equal(p.dimension.input, 'default', 'never an input of the viewer');
    if (uri.endsWith('setSystemSettings')) { h.set.push([p.dimension.dynamicRange, p.settings]); h[p.dimension.dynamicRange] = p.settings.pictureMode; return { returnValue: true }; }
    const v = h[p.dimension.dynamicRange]; return v ? { returnValue: true, settings: { pictureMode: v } } : { returnValue: false };
  } });
  return h;
}
test('the moment after a game input has Home\'s picture mode, also after Home gets another one', async () => {
  const h = tv('cinema', 'game');
  assert.equal(await h.keep(), true); assert.deepEqual(h.set, [['sdrALLM', { pictureMode: 'cinema' }]]);
  assert.equal(await h.keep(), false, 'nothing to do any more');
  h.sdr = 'eco'; await h.keep(); assert.equal(h.sdrALLM, 'eco');
});
test('a TV that does not know that moment, or does not answer, is left alone', async () => {
  for (const [a, b] of [['cinema', ''], ['', 'game'], ['', '']]) { const h = tv(a, b); assert.equal(await h.keep(), false); assert.equal(h.set.length, 0); }
});
test('"Undo all changes" gives that moment its own picture mode back', async () => {
  const h = tv('cinema', 'game'); await h.keep();
  assert.equal(await h.keep.restore('game'), true); assert.equal(h.sdrALLM, 'game');
});
