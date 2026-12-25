'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const part = (from, to) => source.slice(source.indexOf(from), source.indexOf(to, source.indexOf(from)));

/* The Home swap (Launcher settings > System > Home launcher) with the TV replaced by stubs. */
function harness({ installed = false, mark = '', kit = 'new', refuse = false, there = [], aurora = true, independent = false } = {}) {
  const calls = [], timers = [];
  Object.defineProperty(calls, 'reads', { value: 0, writable: true });
  const scope = {
    HOME_ID: 'lg-home', independentHome: independent, settings: { scarletHome: false }, actualForeground: 'home', overlayVisible: false, userActivity: 0, poweringOff: false, tvPower: 'Active', fwApp: '',
    BASE: '/b', Buffer, performance, log() {}, toast: text => calls.push('toast ' + text), send() {}, noteActivity() {}, appListRevision: 0, appsCache: null, appsRead: null,
    path: require('node:path').posix, isLauncher: id => id === 'home', launcherId: () => 'home',
    setTimeout: (f, ms) => { timers.push({ f, ms }); return timers.length; }, clearTimeout: id => { if (timers[id - 1]) timers[id - 1].off = true; },
    settingsResponse: () => ({ ...scope.settings }), saveSettings: s => Object.assign(scope.settings, s),
    readJSON: (f, d) => mark ? { sha256: mark } : d, writeJSON: (f, v) => { mark = v.sha256; },
    process: { pid: 7, kill: (pid, signal) => calls.push('end ' + pid + ' ' + signal) },
    fs: { existsSync: f => f.includes('/com.aurora.launcher/') ? aurora : there.includes(f), readdirSync: () => kit ? ['com.aurora.scarlet_0.2.0_arm.ipk', 'installed.json'] : [], readFileSync: () => { calls.reads++; return kit; }, statSync: () => ({ size: 1, mtimeMs: 1 }), copyFileSync() {}, unlink() {} },
    require: name => name === 'crypto' ? { createHash: () => ({ update: v => ({ digest: () => 'sha-' + v }) }) } : { spawn: () => {
      calls.push('install'); installed = true;
      return { kill() {}, on() {}, stdout: { on: (e, f) => queueMicrotask(() => f('{"state":"installed"}')) } };
    } },
    luna: async (uri, q) => installed ? { returnValue: true, appInfo: { id: q.id } } : { returnValue: false },
    closeApp: async id => { calls.push('close ' + id); if (scope.onClose) scope.onClose(); return true; },
    launch: async id => { calls.push('open ' + id); if (refuse && id !== 'home') return { returnValue: false }; scope.actualForeground = id; return { returnValue: true }; }
  };
  vm.createContext(scope);
  vm.runInContext(part("const SCARLET = 'com.aurora.scarlet';", 'function openHome()') + part('const SCARLET_KITS', 'const removingApps') +
    ';this.swap = swapHome; this.seen = () => { scarletSeen = performance.now(); }; this.home = launchHome; this.digest = kitDigest;', scope);
  const due = ms => timers.filter(t => t.ms === ms && !t.off).pop().f();
  return { scope, calls, due, swap: on => scope.swap(on), seen: () => scope.seen(), waits: () => timers.filter(t => t.ms === 15000).length };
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
test('without Aurora Scarlet stays Home, however often it does not start; LG\'s Home opens where it is not blocked', async () => {
  for (const independent of [false, true]) {
    const h = harness({ installed: true, mark: 'sha-new', aurora: false, independent });
    await h.swap(true);
    await h.due(15000);
    assert.equal(h.scope.settings.scarletHome, true);
    assert.deepEqual(h.calls.slice(1), ['close ' + S, 'open ' + (independent ? S : 'lg-home'), 'toast Scarlet did not start. Press Home to try again']);
  }
});
test('a Scarlet that runs stays Home, and an input in front is left alone', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true); h.seen();
  await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, true);
  const other = harness({ installed: true, mark: 'sha-new' });
  await other.swap(true); other.scope.actualForeground = 'com.webos.app.hdmi3'; other.scope.userActivity++;
  await other.due(15000);
  assert.deepEqual(other.calls, ['open ' + S]);
});
test('when the TV refuses to open Scarlet, Aurora stays Home and the answer says so', async () => {
  const h = harness({ installed: true, mark: 'sha-new', refuse: true });
  const r = await h.swap(true);
  assert.equal(r.ok, false);
  assert.equal(r.settings.scarletHome, false);
  assert.equal(h.scope.settings.scarletHome, false);
  assert.deepEqual(h.calls, ['open ' + S]);
});
test('one slow start keeps the choice; the second in a row gives Home back to Aurora', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  h.scope.settings.scarletHome = true;
  await h.scope.home(); await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, true);
  assert.equal(h.scope.actualForeground, 'home');
  await h.scope.home(); await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, false);
});
test('an input opened while Scarlet is being closed is not covered', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true);
  h.scope.onClose = () => { h.scope.actualForeground = 'com.webos.app.hdmi3'; h.scope.userActivity++; };
  await h.due(15000);
  assert.deepEqual(h.calls, ['open ' + S, 'close ' + S]);
});
test('the kit is read once, however often its state is asked for', () => {
  const h = harness();
  h.scope.digest('/b/kits/x'); h.scope.digest('/b/kits/x');
  assert.equal(h.calls.reads, 1);
});
test('an input webOS shows because Scarlet died does not keep Aurora away', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true);
  h.scope.actualForeground = 'com.webos.app.hdmi3';
  h.scope.runningApps = async () => ['com.webos.app.hdmi3'];
  await h.due(15000);
  assert.deepEqual(h.calls.slice(0, 3), ['open ' + S, 'close ' + S, 'open home']);
  // It still runs behind the input: the viewer opened that one, before the service heard of any key.
  const alive = harness({ installed: true, mark: 'sha-new' });
  await alive.swap(true);
  alive.scope.actualForeground = 'com.webos.app.hdmi3';
  alive.scope.runningApps = async () => ['com.webos.app.hdmi3', S];
  await alive.due(15000);
  assert.deepEqual(alive.calls, ['open ' + S]);
  assert.equal(alive.scope.settings.scarletHome, true);
});
test('pressing Home again does not start the wait again', async () => {
  const h = harness({ installed: true, mark: 'sha-new' });
  await h.swap(true); await h.scope.home();
  assert.equal(h.waits(), 1);
  await h.due(15000);
  assert.equal(h.scope.settings.scarletHome, false);
});

test('a newer Scarlet that waits because the old one is on the screen is said, and nothing is closed', async () => {
  const h = harness({ installed: true, mark: 'sha-old' });
  h.scope.actualForeground = S;
  const r = await h.swap(true);
  assert.equal(r.ok && r.scarletHome, true);
  assert.equal(r.installed, false);
  assert.match(r.note, /newer Scarlet .* not installed, because Scarlet is on the screen/);
  assert.deepEqual(h.calls, ['open ' + S]);
  // From another app it is installed, and there is nothing to say.
  h.scope.actualForeground = 'com.webos.app.hdmi3';
  const again = await h.swap(true);
  assert.deepEqual([again.installed, again.note], [true, undefined]);
  assert.equal((await h.swap(false)).note, undefined);
  const script = require('node:fs').readFileSync(require.resolve('../tools/home-launcher.ps1'), 'utf8');
  assert.match(script, /if \(\$state\.note\) \{ Write-Host \$state\.note/);
});

test('with Scarlet as Home its own service takes over, unless that could not stay up', async () => {
  const h = harness({ installed: true, mark: 'sha-new', there: ['/b/scarletd'] });
  await h.swap(true);
  h.due(3000);
  assert.equal(h.calls.at(-1), 'end 7 SIGTERM');
  const back = harness({ installed: true, mark: 'sha-new', there: ['/b/scarletd'] });
  await back.swap(true);
  back.scope.settings.scarletHome = false;          // changed back within those seconds
  back.due(3000);
  assert.ok(!back.calls.includes('end 7 SIGTERM'));
  const failed = harness({ installed: true, mark: 'sha-new', there: ['/b/scarletd', '/tmp/scarletd-failed'] });
  await failed.swap(true);
  assert.throws(() => failed.due(3000));
});
