'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8');

function harness() {
  const closed = [], launches = [];
  const scope = {
    BROWSER: 'browser', CC_APP: 'overlay', HEAVY_BACKGROUND: ['browser', 'movie', 'music'],
    actualForeground: 'hdmi', fgApp: 'hdmi', PANEL_ID: 'panel', nativePanel: undefined, overlayIdle: true, overlayVisible: false, fwApp: '',
    performance: { now: () => 1000 }, lowMemoryLoggedAt: -Infinity, memoryGuardAt: -Infinity,
    siteTrip: null, log() {}, fs: { readFileSync: () => scope.info },
    runningApps: async () => ['overlay','browser','movie','music'],
    readForeground: async () => scope.actualForeground,
    closeApp: async id => { closed.push(id); return true; },
    launch: async id => launches.push(id), launcherId: () => 'home', primaryHomeId: () => 'home', SCARLET: 'scarlet'
  };
  vm.runInNewContext(source.slice(source.indexOf('function memorySample()'), source.indexOf('/* The crash of')) +
    source.slice(source.indexOf('async function memoryGuard('), source.indexOf('function checkMemory()')), scope);
  const memory = (mb, swap) => { scope.info = 'MemAvailable: ' + mb * 1024 + ' kB\nSwapFree: ' + swap * 1024 + ' kB'; };
  return { scope, closed, launches, memory, check: () => scope.memoryGuard(scope.memorySample()) };
}
test('one missing sample cannot trigger a browser shutdown', async () => {
  const h = harness();
  h.memory(75, 10);
  h.scope.fgApp = h.scope.actualForeground = 'browser';
  h.scope.runningApps = async () => { h.scope.info = ''; return ['browser']; };
  await h.check();
  assert.deepEqual(h.closed, []);
  assert.deepEqual(h.launches, []);
});
test('stop as soon as releasing the hidden overlay resolves pressure', async () => {
  const h = harness();
  h.memory(210, 48);
  h.scope.closeApp = async id => { h.closed.push(id); h.memory(215, 80); };
  await h.check();
  assert.deepEqual(h.closed, ['overlay']);
});
test('a newly foregrounded player and a visible overlay survive cleanup', async () => {
  const h = harness();
  h.memory(140, 100);
  h.scope.overlayVisible = true;
  h.scope.closeApp = async id => { h.closed.push(id); h.scope.actualForeground = 'movie'; };
  await h.check();
  assert.deepEqual(h.closed, ['browser', 'music']);
});
test('only a confirmed critical foreground browser can trigger the last-resort return', async () => {
  for (const mode of ['critical','recovered','switched','refused']) {
    const h = harness();
    h.memory(120, 15);
    h.scope.actualForeground = h.scope.fgApp = 'browser';
    h.scope.runningApps = async () => ['browser'];
    h.scope.readForeground = async () => {
      if (mode === 'recovered') h.memory(320, 200);
      return mode === 'switched' ? 'hdmi' : 'browser';
    };
    h.scope.closeApp = async id => { h.closed.push(id); return mode !== 'refused'; };
    await h.check();
    assert.deepEqual(h.closed, mode === 'critical' || mode === 'refused' ? ['browser'] : []);
    assert.deepEqual(h.launches, mode === 'critical' ? ['home'] : []);
  }
});
test('the waiting panel is released before a player, and an open one is left alone', async () => {
  for (const open of [false, true]) {
    const h = harness();
    h.memory(210, 48);
    h.scope.overlayIdle = false;
    h.scope.nativePanel = { alive: () => true, active: () => open };
    h.scope.closeApp = async id => { h.closed.push(id); h.memory(260, 80); };
    h.scope.endPanel = async () => { h.closed.push('panel'); h.memory(260, 80); };
    await h.check();
    assert.deepEqual(h.closed, [open ? 'browser' : 'panel']);
  }
});
