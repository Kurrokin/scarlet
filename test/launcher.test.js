'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function load(name, scope) {
  const source = fs.readFileSync(path.join(__dirname, '../app', name), 'utf8');
  vm.runInNewContext(source, scope, { filename: name });
}

function catalog(api, now) {
  const Aurora = { api };
  load('pc-catalog.js', {
    window: { Aurora }, Date: { now },
    document: { getElementById() { return {}; } }
  });
  return Aurora.pcCatalog;
}

test('PC shares a pending library read and expires the result after 30 seconds', async () => {
  let now = 500;
  const calls = [];
  const pc = catalog(async route => {
    calls.push(route);
    return route === '/plex/status' ? { linked: true } : { sections: [{ key: 'movies' }] };
  }, () => now);
  const a = pc.warm(), b = pc.warm();
  assert.equal(a, b);
  const data = await a;
  now += 29999;
  assert.equal(await pc.warm(), data);
  assert.deepEqual(calls, ['/plex/status', '/plex/sections']);
  now++;
  assert.notEqual(await pc.warm(), data);
  now = 0;
  await pc.warm();
  assert.equal(calls.length, 6, 'also refresh after a clock adjustment');
});

test('a failed, unlinked or empty PC library is retried on the next open', async () => {
  let attempt = 0;
  const pc = catalog(async route => {
    if (route === '/plex/status') {
      if (++attempt === 1) throw Error('offline');
      return { linked: attempt > 2 };
    }
    return { sections: attempt === 3 ? [] : [{ key: 'a' }] };
  }, () => 1);
  await assert.rejects(pc.warm(), /offline/);
  assert.equal(await pc.warm(), null);
  assert.equal((await pc.warm()).sections.length, 0);
  assert.equal((await pc.warm()).sections.length, 1);
  assert.equal(attempt, 4);
});

test('solo mode suspends frame work between bursts and cancels the pending wake on stop', () => {
  // Only counters and a virtual clock. No DOM, WebAppMgr or device actions.
  let now = 0, next, sleep, cleared = 0;
  const ctx = {
    clearRect() { cleared++; }, fillRect() {}, drawImage() {},
    createRadialGradient() { return { addColorStop() {} }; }
  };
  const canvas = { getContext() { return ctx; }, classList: { add() {}, remove() {} } };
  const window = {};
  load('fireworks.js', {
    window, performance: { now: () => now },
    document: { getElementById: () => canvas, createElement: () => canvas },
    requestAnimationFrame(fn) { next = fn; return 1; },
    cancelAnimationFrame() { next = null; },
    setTimeout(fn, delay) { sleep = { fn, delay }; return 2; },
    clearTimeout() { sleep = null; }
  });
  window.Fireworks.start('slow');
  for (let i = 0; i < 200 && next; i++) {
    const frame = next; next = null; now += 50; frame(now);
  }
  assert.ok(cleared > 1);
  assert.ok(sleep && sleep.delay >= 600 && sleep.delay <= 1400);
  assert.equal(next, null);
  window.Fireworks.stop();
  // 2.6.5: the pending wake is cancelled; what remains is the release of the full-screen buffer after the fade.
  assert.ok(sleep && sleep.delay === 450);
  sleep.fn();
  assert.equal(canvas.width, 1);
  assert.equal(next, null);
  window.Fireworks.start('off');
  assert.equal(next, null);
  window.Fireworks.stop();
});
