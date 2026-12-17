'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const normalize = require('../tv/picture-presets');

test('preset names and saved luminance persist separately from hardware mode identity', () => {
  assert.deepEqual(normalize([{ id: 'night', name: ' Evening ', mode: 'cinema', backlight: 22.4 },
    { id: 'night', name: 'Duplicate', mode: 'vivid' }, { id: '../bad', name: 'Bad', mode: 'cinema' }]),
  [{ id: 'night', name: 'Evening', mode: 'cinema', backlight: 22 }]);
  assert.deepEqual(normalize([]), []);
  assert.equal(normalize(null), undefined);
});
