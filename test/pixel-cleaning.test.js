'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const pixelCleaning = require('../tv/pixel-cleaning');

test('reports the panel completion time and persists an accepted manual activation', async t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-panel-'));
  const panel = path.join(dir, 'completedJbCount');
  const record = path.join(dir, 'pixel-cleaning.json');
  t.after(() => {
    for (const file of [panel, record]) if (fs.existsSync(file)) fs.unlinkSync(file);
    fs.rmdirSync(dir);
  });
  fs.writeFileSync(panel, '3');
  const completed = fs.statSync(panel).mtimeMs;
  let clock = Math.ceil(completed) + 10000, calls = 0, reply;
  const open = () => pixelCleaning({ base: dir, panelDir: dir, log() {}, now: () => clock, luna(uri, params) {
    assert.equal(uri, 'luna://com.webos.service.oledepl/setPixelRefresherMode');
    assert.deepEqual(params, { mode: 'start_now' });
    calls++;
    return new Promise(resolve => { reply = resolve; });
  } });
  const cleaning = open();
  assert.deepEqual(cleaning.status(), { activatedAt: null, finishedAt: completed });
  const launch = cleaning.start();
  assert.equal(cleaning.start(), launch);
  reply({ returnValue: true });
  assert.deepEqual(await launch, { ok: true, activatedAt: clock, finishedAt: completed });
  assert.equal(calls, 1);
  assert.deepEqual(open().status(), { activatedAt: clock, finishedAt: completed });

  clock += 20;
  cleaning.observe({ PowerOffReason: 'pnwashStart' });
  const activation = clock;
  clock += 20;
  cleaning.observe({ reason: 'pnwashFailOff' });
  assert.deepEqual(cleaning.status(), { activatedAt: activation, finishedAt: completed });
  cleaning.observe({ reason: 'pnwashDoneOff' });
  assert.deepEqual(cleaning.status(), { activatedAt: activation, finishedAt: clock });
});
