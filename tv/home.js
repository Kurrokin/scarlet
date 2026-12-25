'use strict';
/*
 * Aurora in LG Home's place. Reversible: nothing of LG's is deleted.
 *
 * Method from Glasshouse (https://github.com/rorygallagher2024/glasshouse), lib/home-takeover.js and lib/samrescan.js,
 * MIT License, Copyright (c) 2026 Rory Gallagher; see THIRD_PARTY_NOTICES.md.
 *
 * LG's Home (com.webos.app.home) is what the TV opens for everything that means Home: the Home button, Back out of the
 * last app, waking from standby, nothing left in front. A copy of Aurora's app under that id, bind-mounted over LG's
 * app directory, is opened by all of them. sam (the app manager) reads an appinfo.json only when it scans, so after the
 * mount it is made to reread that one app: on webOS 10 and 11 with applicationManager/blockSystemApp followed at once by
 * releaseBlockSystemApp (webOS 11 needs forceBlockSystemApp:false in the block). LG's Home is then stopped; if it was in
 * front, sam opens Home again, which is now Aurora.
 *
 * Safety: the release is checked to exist before anything is blocked (an app left blocked cannot launch), it is
 * retried, and the boot script releases Home at every start in case a run was cut short. If sam does not take Aurora,
 * the mount is undone and LG's Home is reread, so the two always agree. The mount lives in memory only: if aurorad does
 * not run, the TV boots with LG's Home.
 *
 *   node home.js status | take | release
 */

const LG_HOME = 'com.webos.app.home';
const AURORA = 'com.aurora.launcher';
const LIVE_TV = 'com.webos.app.livetv';
const BLOCK_SCHEMA = '/etc/palm/schemas/sam/applicationManager.blockSystemApp.schema';

function create(opts) {
  opts = opts || {};
  const fs = opts.fs || require('fs');
  const path = opts.path || require('path');
  const log = opts.log || function () { console.log.apply(console, ['[home]'].concat([].slice.call(arguments))); };
  const luna = opts.luna;
  const run = opts.run;
  const appDir = opts.appDir || '/usr/palm/applications/' + LG_HOME;
  const auroraDir = opts.auroraDir || '/media/developer/apps/usr/palm/applications/com.aurora.launcher';
  const stageDir = opts.stageDir || '/media/developer/aurora/home-app';
  const standalone = fs.existsSync(path.join(path.dirname(stageDir), 'home-standalone'));
  const procDir = opts.procDir || '/proc';
  const sleep = opts.sleep || function (ms) { return new Promise(function (r) { setTimeout(r, ms); }); };

  // The manifest sam reads for LG's Home while Aurora is mounted there: hidden from app lists, and in the "home"
  // category, without which the Home key opens nothing on webOS 10 and later.
  function manifest() {
    let version = '1.0.0';
    try { version = JSON.parse(fs.readFileSync(path.join(standalone ? stageDir : auroraDir, 'appinfo.json'), 'utf8')).version || version; } catch (e) { /* keep */ }
    return { id: LG_HOME, version: version, vendor: 'Aurora', type: 'web', main: 'index.html', title: 'Aurora',
      icon: 'icon.png', largeIcon: 'largeIcon.png', iconColor: '#0a1430', bgColor: '#0a1430', resolution: '1920x1080',
      visible: false, transparent: true, supportQuickStart: true,
      splashBackground: 'wallpaper-splash.png', noSplashOnLaunch: true, spinnerOnLaunch: false,
      disableBackHistoryAPI: true, handlesRelaunch: true, appCategory: ['home'] };
  }

  // A copy of Aurora's files under LG Home's id. Written in place: while mounted, the next page load reads them.
  function stage() {
    try {
      if (standalone) {
        const current = JSON.parse(fs.readFileSync(path.join(stageDir, 'appinfo.json'), 'utf8'));
        if (current.id !== LG_HOME || current.type !== 'web' || !fs.existsSync(path.join(stageDir, 'main.js'))) {
          return { ok: false, error: 'Aurora Home is incomplete' };
        }
        return { ok: true, changed: false };
      }
      if (!fs.existsSync(path.join(auroraDir, 'index.html'))) return { ok: false, error: 'Aurora is not installed' };
      fs.mkdirSync(stageDir, { recursive: true });
      let changed = false;
      fs.readdirSync(auroraDir).forEach(function (f) {
        if (f === 'appinfo.json') return;
        const from = path.join(auroraDir, f), to = path.join(stageDir, f);
        if (!fs.statSync(from).isFile()) return;
        const data = fs.readFileSync(from);
        let had = null;
        try { had = fs.readFileSync(to); } catch (e) { /* new */ }
        if (!had || !had.equals(data)) { fs.writeFileSync(to, data); changed = true; }
      });
      const json = JSON.stringify(manifest(), null, 2) + '\n';
      let had = '';
      try { had = fs.readFileSync(path.join(stageDir, 'appinfo.json'), 'utf8'); } catch (e) { /* new */ }
      if (had !== json) { fs.writeFileSync(path.join(stageDir, 'appinfo.json'), json); changed = true; }
      return { ok: true, changed: changed };
    } catch (e) { return { ok: false, error: e.message }; }
  }

  function mounted() {
    try {
      const a = fs.statSync(appDir), b = fs.statSync(stageDir);
      return a.dev === b.dev && a.ino === b.ino;
    } catch (e) { return false; }
  }
  async function samInfo() {
    const r = await luna('luna://com.webos.applicationManager/getAppInfo', { id: LG_HOME });
    return (r && r.appInfo) || null;
  }
  async function samHasAurora() {
    const i = await samInfo();
    return !!i && i.type === 'web' && i.version === manifest().version && i.title === manifest().title &&
      JSON.stringify(i.appCategory || null) === JSON.stringify(['home']);
  }
  async function samHasLg() { const i = await samInfo(); return !!i && i.type !== 'web'; }

  let forceParam = null;
  function needsForce() {
    if (forceParam === null) {
      try { forceParam = fs.readFileSync(BLOCK_SCHEMA, 'utf8').indexOf('"forceBlockSystemApp"') >= 0; } catch (e) { forceParam = false; }
    }
    return forceParam;
  }
  async function samCall(method, id = LG_HOME) {
    const p = { id };
    if (method === 'blockSystemApp' && needsForce()) p.forceBlockSystemApp = false;
    const r = await luna('luna://com.webos.applicationManager/' + method, p, 8000);
    if (!(r && r.returnValue)) log(method, 'refused:', (r && r.errorText) || '?');
    return { ok: !!(r && r.returnValue), r: r };
  }
  function isBlocked(reply) {
    return reply?.returnValue === false && /invalid appid|not exist|blocked/i.test(reply.errorText || '');
  }
  async function releaseHome(tries) {
    for (let i = 0; i < tries; i++) {
      if ((await samCall('releaseBlockSystemApp')).ok) return true;
      await sleep(1000);
    }
    log('could not release Home: it stays blocked until SAM accepts a release request');
    return false;
  }
  // sam must have the release call before anything is blocked: a TV with the block and not the release keeps Home blocked
  let releaseKnown = null;
  async function hasRelease() {
    if (releaseKnown !== null) return releaseKnown;
    const r = await luna('luna://com.webos.applicationManager/releaseBlockSystemApp', { id: LG_HOME }, 8000);
    if (!r) return false;
    releaseKnown = !/Unknown method/i.test(String(r.errorText || ''));
    return releaseKnown;
  }
  // sam rereads Home's appinfo.json, then check(done) is polled until it agrees (8 s at most)
  async function reread(check) {
    if (!(await hasRelease())) { log('sam has no releaseBlockSystemApp: not touching Home'); return false; }
    const blocked = await samCall('blockSystemApp');
    const released = await releaseHome(blocked.ok ? 3 : 1);   // released even if the block seemed to fail
    if (!blocked.ok || !released) return false;
    for (let i = 0; i < 16; i++) { if (await check()) return true; await sleep(500); }
    log('sam did not catch up after the block and release');
    return false;
  }

  // LG's Home on webOS 10/11: "/usr/bin/flutter-client ... -i com.webos.app.home"; on webOS 9 its own executable
  function lgHomePids() {
    const pids = [];
    let all = [];
    try { all = fs.readdirSync(procDir); } catch (e) { return pids; }
    all.forEach(function (d) {
      if (!/^\d+$/.test(d)) return;
      try {
        const argv = fs.readFileSync(path.join(procDir, d, 'cmdline'), 'utf8').split('\0');
        const i = argv.indexOf('-i');
        if (argv[0] === '/usr/bin/' + LG_HOME || (path.basename(argv[0] || '') === 'flutter-client' && i >= 0 && argv[i + 1] === LG_HOME)) pids.push(+d);
      } catch (e) { /* gone */ }
    });
    return pids;
  }
  function stopLgHome() {
    const pids = lgHomePids();
    pids.forEach(function (pid) { try { process.kill(pid, 'SIGTERM'); } catch (e) { /* gone */ } });
    return pids.length;
  }

  async function unmount() {
    if (!mounted()) return true;
    await run('/bin/umount', [appDir]);
    if (mounted()) await run('/bin/umount', ['-l', appDir]);
    return !mounted();
  }

  // Aurora in Home's place. { ok, already?, error? }; on any failure LG's Home is put back.
  async function take() {
    const st = stage();
    if (!st.ok) return { ok: false, error: 'could not stage Aurora: ' + st.error };
    if (mounted() && await samHasAurora()) { stopLgHome(); return { ok: true, already: true, restaged: st.changed }; }
    if (!mounted()) {
      const m = await run('/bin/mount', ['--bind', stageDir, appDir]);
      if (m.err || !mounted()) return { ok: false, error: 'the mount did not take' };
    }
    if (await reread(samHasAurora)) {
      const stopped = stopLgHome();
      return { ok: true, stoppedLgHome: stopped };
    }
    const back = await release();
    return { ok: false, error: 'sam did not take Aurora as Home', gaveBack: back.ok };
  }

  // LG's Home back in its own place
  async function release() {
    const was = mounted();
    if (!(await unmount())) return { ok: false, error: 'LG Home could not be put back: the mount is held' };
    const info = await samInfo();
    if (info && info.type === 'web') {
      if (!(await reread(samHasLg))) return { ok: false, wasTaken: was, error: 'sam did not take LG Home back' };
      await luna('luna://com.palm.webappmanager/killApp', { appId: LG_HOME });
    }
    return { ok: true, wasTaken: was };
  }

  async function status() {
    const i = await samInfo();
    return { mounted: mounted(), samType: i && i.type, lgHomeRunning: lgHomePids().length > 0, staged: fs.existsSync(path.join(stageDir, 'appinfo.json')) };
  }

  // A separate installed Aurora lets SAM block LG Home even before Homebrew
  // runs. Keep the old bind-mounted setup available for rollback.
  async function blockStock() {
    // Aurora goes when Scarlet comes to a TV (scarletd/src/first.rs): then Scarlet is what stands in for LG's Home.
    const there = async (id) => (await luna('luna://com.webos.applicationManager/getAppInfo', { id }))?.appInfo?.id === id;
    if (!await there(AURORA) && !await there('com.aurora.scarlet')) return { ok: false, error: 'Neither Scarlet nor Aurora is installed' };
    const wasMounted = mounted();
    if (wasMounted && !(await unmount())) return { ok: false, error: 'Could not detach the old Aurora mount' };
    if (wasMounted) await luna('luna://com.palm.webappmanager/killApp', { appId: LG_HOME });
    const current = await luna('luna://com.webos.applicationManager/getAppInfo', { id: LG_HOME });
    const alreadyBlocked = isBlocked(current);
    if (!alreadyBlocked) {
      const result = await samCall('blockSystemApp');
      if (!result.ok || await samInfo()) {
        if (wasMounted) await take();
        return { ok: false, error: 'SAM did not block LG Home' };
      }
    }
    const stopped = stopLgHome();
    return { ok: true, alreadyBlocked: alreadyBlocked, stoppedLgHome: stopped };
  }
  async function unblockStock() {
    return { ok: await releaseHome(3) };
  }

  const startupBackup = path.join(path.dirname(stageDir), 'lg-startup-before-aurora.json');
  const liveTvMarker = path.join(path.dirname(stageDir), 'live-tv-blocked-by-aurora');
  async function blockLiveTv(enabled) {
    const sam = 'luna://com.webos.applicationManager/';
    if (!enabled && !fs.existsSync(liveTvMarker)) return { ok: true, blocked: false };
    const current = await luna(sam + 'getAppInfo', { id: LIVE_TV }, 3000);
    if (!enabled) {
      if (!current?.appInfo && !(await samCall('releaseBlockSystemApp', LIVE_TV)).ok) return { ok: false };
      fs.unlinkSync(liveTvMarker);
      return { ok: true, blocked: false };
    }
    if (isBlocked(current)) return { ok: true, blocked: true };
    if (current?.appInfo?.id !== LIVE_TV) return { ok: false };
    const foreground = await luna(sam + 'getForegroundAppInfo', {}, 3000);
    if (foreground?.returnValue !== true || !foreground.appId || foreground.appId === LIVE_TV) return { ok: false, deferred: true };
    fs.writeFileSync(liveTvMarker, '1\n', { mode: 0o600 });
    const change = await samCall('blockSystemApp', LIVE_TV);
    const verified = change.ok && isBlocked(await luna(sam + 'getAppInfo', { id: LIVE_TV }, 3000));
    return { ok: verified, blocked: verified };
  }
  const settingsService = 'luna://com.webos.settingsservice/';
  async function preferRecentInput(preservePowerOnScreen = false) {
    const result = await luna(settingsService + 'getSystemSettings',
      { category: 'general', keys: ['homeAutoLaunch', 'powerOnScreen', 'checkHomeAutoLaunchValue'] });
    const old = result && result.settings || {};
    const change = {};
    if (old.homeAutoLaunch === 'on') change.homeAutoLaunch = 'off';
    if (!preservePowerOnScreen && old.powerOnScreen === 'todays') change.powerOnScreen = 'liveTv';
    if (!Object.keys(change).length) return { ok: !!(old.homeAutoLaunch || old.powerOnScreen), changed: false };
    let original;
    try { original = JSON.parse(fs.readFileSync(startupBackup, 'utf8')); }
    catch (error) { if (error.code !== 'ENOENT') throw error; original = {}; }
    Object.keys(change).forEach(key => { if (!(key in original)) original[key] = old[key]; });
    if (old.checkHomeAutoLaunchValue && !('checkHomeAutoLaunchValue' in original))
      original.checkHomeAutoLaunchValue = old.checkHomeAutoLaunchValue;
    fs.writeFileSync(startupBackup + '.tmp', JSON.stringify(original, null, 2), { mode: 0o600 });
    fs.renameSync(startupBackup + '.tmp', startupBackup);
    const update = await luna(settingsService + 'setSystemSettings', { category: 'general', settings: change });
    return { ok: !!(update && update.returnValue), changed: change };
  }
  async function restoreStartup() {
    const saved = JSON.parse(fs.readFileSync(startupBackup, 'utf8'));
    const flag = saved.checkHomeAutoLaunchValue;
    delete saved.checkHomeAutoLaunchValue;
    const update = await luna(settingsService + 'setSystemSettings', { category: 'general', settings: saved });
    if (!update || !update.returnValue) return { ok: false };
    if (flag) {
      const r = await luna(settingsService + 'setSystemSettings',
        { category: 'general', settings: { checkHomeAutoLaunchValue: flag } });
      return { ok: !!(r && r.returnValue) };
    }
    return { ok: true };
  }

  return { take: take, release: release, status: status, stage: stage, mounted: mounted, manifest: manifest,
    lgHomePids: lgHomePids, preferRecentInput: preferRecentInput, restoreStartup: restoreStartup,
    blockStock: blockStock, unblockStock: unblockStock, blockLiveTv: blockLiveTv };
}

module.exports = create;
create.LG_HOME = LG_HOME;
create.LIVE_TV = LIVE_TV;
/* When the TV starts or wakes, does Aurora come to the front over what is there?
   With "always start on the launcher" (the default), an HDMI or other input, Live TV, LG Home, nothing, or the app that
   was in front when the TV went off all give way to Aurora. An app the power-on itself opened (a remote app button)
   stays. Without it, Aurora only replaces LG Home or an empty screen, as before 2.4.0. */
create.opensOnPower = function (o) {
  const front = o.foreground || '';
  if (!front || front === LG_HOME || o.isLauncher(front)) return !o.isLauncher(front);
  if (o.startOnLauncher === false) return false;
  return o.isInput(front) || front === LIVE_TV || (!!o.beforeOff && front === o.beforeOff);
};

if (require.main === module) {
  const cp = require('child_process');
  const lunaCli = function (uri, params, timeoutMs) {
    return new Promise(function (resolve) {
      cp.execFile('luna-send', ['-n', '1', '-w', String(timeoutMs || 5000), uri, JSON.stringify(params || {})], { timeout: (timeoutMs || 5000) + 2000 },
        function (err, stdout) {
          const out = String(stdout || ''), i = out.indexOf('{');
          if (i < 0) return resolve({ returnValue: false, errorText: err ? String(err.message) : 'no output' });
          try { resolve(JSON.parse(out.slice(i))); } catch (e) { resolve({ returnValue: false, errorText: 'bad json' }); }
        });
    });
  };
  const runCli = function (cmd, args) {
    return new Promise(function (resolve) { cp.execFile(cmd, args, { timeout: 8000 }, function (err, out) { resolve({ err: err, stdout: String(out || '') }); }); });
  };
  const h = create({ luna: lunaCli, run: runCli });
  const cmd = process.argv[2] || 'status';
  ({ take: h.take, release: h.release, 'restore-startup': h.restoreStartup,
    'block-stock': h.blockStock, 'unblock-stock': h.unblockStock }[cmd] || h.status)()
    .then(function (r) { console.log(JSON.stringify(r)); process.exit(r.ok === false ? 1 : 0); })
    .catch(function (e) { console.error(e && e.stack || e); process.exit(1); });
}
