'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const part = (from, to) => source.slice(source.indexOf(from), source.indexOf(to, source.indexOf(from)));

/* The Home swap (Launcher settings > System > Home launcher) with the TV replaced by stubs. */
function harness({ installed = false, mark = '', kit = 'new' } = {}) {
  const calls = [], timers = [];
  const scope = {
    settings: { scarletHome: false }, actualForeground: 'home', overlayVisible: false, poweringOff: false, tvPower: 'Active', fwApp: '',
    BASE: '/b', Buffer, Date, log() {}, toast: text => calls.push('toast ' + text), send() {}, noteActivity() {}, appListRevision: 0, appsCache: null, appsRead: null,
    path: require('node:path').posix, isLauncher: id => id === 'home', launcherId: () => 'home',
    setTimeout: (f, ms) => { timers.push({ f, ms }); return timers.length; }, clearTimeout: id => { if (timers[id - 1]) timers[id - 1].off = true; },
    settingsResponse: () => ({ ...scope.settings }), saveSettings: s => Object.assign(scope.settings, s),
    readJSON: (f, d) => mark ? { sha256: mark } : d, writeJSON: (f, v) => { mark = v.sha256; },
    fs: { readdirSync: () => kit ? ['com.aurora.scarlet_0.2.0_arm.ipk', 'installed.json'] : [], readFileSync: () => kit, copyFileSync() {}, unlink() {} },
    require: name => name === 'crypto' ? { createHash: () => ({ update: v => ({ digest: () => 'sha-' + v }) }) } : { spawn: () => {
      calls.push('install'); installed = true;
      return { kill() {}, on() {}, stdout: { on: (e, f) => queueMicrotask(() => f('{"state":"installed"}')) } };
    } },
    luna: async (uri, q) => installed ? { returnValue: true, appInfo: { id: q.id } } : { returnValue: false },
    closeApp: async id => { calls.push('close ' + id); return true; },
    launch: async id => { calls.push('open ' + id); scope.actualForeground = id; return { returnValue: true }; }
  };
  vm.createContext(scope);
  vm.runInContext(part("const SCARLET = 'com.aurora.scarlet';", 'function openHome()') + part('const SCARLET_KITS', 'const removingApps') +
    ';this.swap = swapHome; this.seen = () => { scarletSeen = Date.now(); };', scope);
  const due = ms => timers.filter(t => t.ms === ms && !t.off).pop().f();
  return { scope, calls, due, swap: on => scope.swap(on), seen: () => scope.seen() };
}
const S = 'com.aurora.scarlet';
test('the first switch installs Scarlet, makes it Home and opens it', async () => {
  const h = harness();
  const r = await h.swap(true);
  assert.equal(r.ok && r.scarletHome && r.installed, true);
  assert.deepEqual(h.calls, ['install', 'open ' + S]);
});
test('an older installed Scarlet is closed and replaced by the kit before it opens', async () => {
  const h = harness({ installed: true, mark: 'sha-old' });
  await h.swap(true);
  assert.deepEqual(h.calls, ['close ' + S, 'install', 'open ' + S]);
});
test('the current Scarlet is not installed again', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true);
  assert.deepEqual(h.calls, ['open ' + S]);
});
test('back to Aurora opens Aurora and then releases Scarlet', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true);
  const r = await h.swap(false);
  assert.equal(r.scarletHome, false);
  assert.equal(h.scope.settings.scarletHome, false);
  await h.due(3000);
  assert.deepEqual(h.calls, ['open ' + S, 'open home', 'close ' + S]);
});
test('without a kit nothing changes', async () => {
  const h = harness({ kit: '' });
  assert.equal((await h.swap(true)).ok, false);
  assert.equal(h.scope.settings.scarletHome, false);
  assert.deepEqual(h.calls, []);
});
test('a Scarlet that never asks for its keys gives Home back to Aurora', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true);
  await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, false);
  assert.deepEqual(h.calls.slice(1), ['close ' + S, 'open home', 'toast Scarlet did not start. Aurora is Home again']);
});
test('a Scarlet that runs stays Home, and an input in front is left alone', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true); h.seen();
  await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, true);
  const other = harness({ installed: true, mark: 'sha-new' });
  await other.swap(true); other.scope.actualForeground = 'com.webos.app.hdmi3';
  await other.due(15000);
  assert.deepEqual(other.calls, ['open ' + S]);
});
