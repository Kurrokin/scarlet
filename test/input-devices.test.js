'use strict';
// What is plugged in, told from what the TV and the device say: the fallback service must read it as scarletd does (scarletd/src/apps.rs
// checks the same list).
const test = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path');
const code = fs.readFileSync(path.join(__dirname, '../tv/aurorad.js'), 'utf8');
const scope = {};
require('node:vm').runInNewContext(code.slice(code.indexOf('function deviceNames('), code.indexOf('function logoURLs()')) + ';this.of = d => guessKind(deviceNames(d))', scope);
test('every known device is told by its names', () => {
  const all = JSON.parse(fs.readFileSync(path.join(__dirname, 'input-devices.json'), 'utf8'));
  assert.ok(all.length > 10);
  for (const { kind, device } of all) assert.equal(scope.of(device) || 'hdmi', kind || 'hdmi', JSON.stringify(device));
});
