'use strict';
const assert = require('node:assert/strict');
const { test } = require('node:test');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const home = require('../tv/home');

test('consolidated Home operates with the duplicate package absent', t => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-home-'));
  const stage = path.join(base, 'home-app');
  fs.mkdirSync(stage);
  const files = [path.join(base, 'home-standalone'), path.join(stage, 'appinfo.json'), path.join(stage, 'main.js')];
  t.after(() => {
    files.forEach(f => { if (fs.existsSync(f)) fs.unlinkSync(f); });
    fs.rmdirSync(stage); fs.rmdirSync(base);
  });
  fs.writeFileSync(files[0], '');
  fs.writeFileSync(files[1], JSON.stringify({ id: home.LG_HOME, type: 'web', version: '1.10.1' }));
  fs.writeFileSync(files[2], '');
  const instance = home({ stageDir: stage, auroraDir: path.join(base, 'absent-duplicate') });
  assert.equal(instance.stage().ok, true);
  assert.equal(instance.manifest().version, '1.10.1');
  assert.equal(instance.manifest().id, home.LG_HOME);
  fs.unlinkSync(files[2]);
  assert.equal(instance.stage().ok, false);
});

test('stores LG startup settings before changing them and keeps the first backup', async t => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-startup-'));
  const backup = path.join(base, 'lg-startup-before-aurora.json');
  t.after(() => { if (fs.existsSync(backup)) fs.unlinkSync(backup); fs.rmdirSync(base); });
  const original = { homeAutoLaunch: 'on', powerOnScreen: 'todays', checkHomeAutoLaunchValue: 'default' };
  const current = Object.assign({}, original);
  const h = home({
    stageDir: path.join(base, 'home-app'),
    luna: async function (uri, payload) {
      if (uri.endsWith('/getSystemSettings')) return { returnValue: true, settings: current };
      assert.ok(uri.endsWith('/setSystemSettings'));
      assert.deepEqual(JSON.parse(fs.readFileSync(backup, 'utf8')), original);
      Object.assign(current, payload.settings);
      return { returnValue: true };
    }
  });
  assert.deepEqual(await h.preferRecentInput(), { ok: true, changed: { homeAutoLaunch: 'off', powerOnScreen: 'liveTv' } });
  assert.deepEqual(await h.preferRecentInput(), { ok: true, changed: false });
  assert.equal((await h.restoreStartup()).ok, true);
  assert.deepEqual(current, original);
});

test('blocks stock Home only after an independently installed Aurora is available', async t => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-independent-'));
  t.after(() => { fs.rmdirSync(base); });
  let installed = false, blocked = false, calls = 0;
  const native = { returnValue: true, appInfo: { id: home.LG_HOME, type: 'native' } };
  const missing = { returnValue: false, errorText: 'Invalid appId specified' };
  const h = home({
    stageDir: path.join(base, 'home-app'), appDir: path.join(base, 'system-home'), procDir: base,
    luna: async function (uri, body) {
      if (uri.endsWith('/blockSystemApp')) {
        assert.equal(body.id, home.LG_HOME);
        assert.equal(installed, true);
        calls++; blocked = true;
        return { returnValue: true };
      }
      if (body.id === 'com.aurora.launcher') {
        return installed ? { returnValue: true, appInfo: { id: body.id, type: 'web' } } : missing;
      }
      return blocked ? missing : native;
    }
  });
  assert.equal((await h.blockStock()).ok, false);
  assert.equal(calls, 0);
  installed = true;
  assert.equal((await h.blockStock()).ok, true);
  assert.equal((await h.blockStock()).alreadyBlocked, true);
  assert.equal(calls, 1);
});

test('blocks the Live TV app in the background and releases only its own block', async t => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-livetv-'));
  const marker = path.join(base, 'live-tv-blocked-by-aurora');
  t.after(() => { if (fs.existsSync(marker)) fs.unlinkSync(marker); fs.rmdirSync(base); });
  let foreground = home.LIVE_TV, blocked = false;
  const changes = [];
  const h = home({
    stageDir: path.join(base, 'home-app'),
    luna: async (uri, body) => {
      const method = uri.split('/').pop();
      if (method === 'getForegroundAppInfo') return { returnValue: true, appId: foreground };
      assert.equal(body.id, home.LIVE_TV);
      if (method === 'getAppInfo') return blocked ? { returnValue: false, errorText: 'Invalid appId specified' } :
        { returnValue: true, appInfo: { id: home.LIVE_TV } };
      changes.push(method);
      blocked = method === 'blockSystemApp';
      return { returnValue: true };
    }
  });
  assert.equal((await h.blockLiveTv(true)).deferred, true);
  assert.equal((await h.blockLiveTv(false)).ok, true);
  assert.deepEqual(changes, []);
  foreground = 'com.webos.app.hdmi3';
  assert.deepEqual(await h.blockLiveTv(true), { ok: true, blocked: true });
  assert.equal((await h.blockLiveTv(true)).blocked, true);
  assert.deepEqual(await h.blockLiveTv(false), { ok: true, blocked: false });
  assert.deepEqual(changes, ['blockSystemApp', 'releaseBlockSystemApp']);
});

test('Aurora comes to the front at power-on over inputs, Live TV and the app left in front, not over an app a key opened', () => {
  const opens = (foreground, extra) => home.opensOnPower(Object.assign({ foreground, beforeOff: '',
    isLauncher: id => id === 'com.aurora.launcher', isInput: id => /^com\.webos\.app\.hdmi/.test(id) }, extra));
  assert.equal(opens('com.webos.app.hdmi3'), true, 'the last HDMI input gives way');
  assert.equal(opens('com.webos.app.livetv'), true, 'Live TV gives way');
  assert.equal(opens(''), true, 'an empty screen');
  assert.equal(opens('com.webos.app.home'), true, 'LG Home');
  assert.equal(opens('com.aurora.launcher'), false, 'Aurora is already there');
  assert.equal(opens('youtube.leanback.v4'), false, 'an app the power-on opened (its remote button) stays');
  assert.equal(opens('youtube.leanback.v4', { beforeOff: 'youtube.leanback.v4' }), true, 'the app left in front at power-off gives way');
  assert.equal(opens('com.webos.app.hdmi3', { startOnLauncher: false }), false, 'switched off: inputs stay, as before 2.4.0');
  assert.equal(opens('', { startOnLauncher: false }), true, 'switched off: an empty screen still gets Aurora');
});
