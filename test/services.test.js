'use strict';
const assert = require('assert');
const path = require('path').posix;
const create = require('../tv/services');

function setup() {
  const files = {
    '/bin/systemctl': '',
    '/lib/systemd/system/uploadd.service': '',
    '/lib/systemd/system/rdxd.service': ''
  };
  const fs = {
    existsSync: function (name) { return name in files; },
    readFileSync: function (name) {
      if (!(name in files)) throw new Error('missing');
      return files[name];
    },
    writeFileSync: function (name, value) { files[name] = value; },
    mkdirSync: function () {},
    readdirSync: function () { return []; },
    symlinkSync: function (target, name) { files[name] = target; },
    unlinkSync: function (name) { delete files[name]; }
  };
  const services = create({
    fs: fs, path: path, base: '/data', killWaitMs: 0,
    run: async function () { return null; }, log: function () {}
  });
  return { files: files, fs: fs, services: services };
}

(async function () {
  const s = setup();
  const results = await Promise.all([s.services.set('uploadd', false), s.services.set('rdxd', false)]);
  assert.ok(results.every(function (r) { return r.ok; }));
  assert.deepStrictEqual(JSON.parse(s.files['/data/services-disabled.json']), ['uploadd', 'rdxd']);
  console.log('ok concurrent service choices both persist');

  await Promise.all([s.services.apply(), s.services.set('uploadd', true)]);
  assert.deepStrictEqual(JSON.parse(s.files['/data/services-disabled.json']), ['rdxd']);
  assert.ok(!('/run/systemd/transient/uploadd.service' in s.files));
  console.log('ok background enforcement completes before a queued release');

  const broken = setup();
  broken.fs.writeFileSync = function () { throw new Error('read-only filesystem'); };
  const failure = await broken.services.set('uploadd', false);
  assert.strictEqual(failure.ok, false);
  assert.match(failure.error, /could not save/);
  broken.fs.writeFileSync = function (name, value) { broken.files[name] = value; };
  const retried = await broken.services.set('rdxd', false);
  assert.strictEqual(retried.ok, true);
  assert.deepStrictEqual(JSON.parse(broken.files['/data/services-disabled.json']), ['rdxd']);
  console.log('ok persistence failure is reported and subsequent choices still work');

  // 2.5.5: at boot every held service is masked first, then one reload and one stop for all of them
  const batch = setup(), calls = [];
  batch.files['/data/services-disabled.json'] = JSON.stringify(['uploadd', 'rdxd']);
  const batched = create({
    fs: batch.fs, path: path, base: '/data', killWaitMs: 0,
    run: async function (cmd, args) { calls.push(args.join(' ')); return null; }, log: function () {}
  });
  let bootScans = 0;
  batch.fs.readdirSync = function () { bootScans++; return []; };
  const held = await batched.apply();
  assert.strictEqual(bootScans, 1, 'one snapshot, and no second one when nothing was signalled');
  assert.deepStrictEqual(held, ['uploadd', 'rdxd']);
  assert.deepStrictEqual(calls, ['daemon-reload', 'stop uploadd.service rdxd.service']);
  assert.ok('/run/systemd/transient/uploadd.service' in batch.files && '/run/systemd/transient/rdxd.service' in batch.files);
  calls.length = 0;
  assert.deepStrictEqual(await batched.apply(), [], 'already masked and not running: nothing to do');
  assert.deepStrictEqual(calls, []);
  console.log('ok boot enforcement reloads systemd once for every held service');
  let scans = 0;
  batch.fs.readdirSync = function () { scans++; return ['self', '32', '33']; };
  batch.fs.readlinkSync = function (name) {
    if (name === '/proc/32/exe') return '/usr/bin/uploadd';
    throw new Error('exited');
  };
  const list = batched.list();
  assert.strictEqual(scans, 1);
  assert.strictEqual(list.find(item => item.id === 'uploadd').running, true);
  assert.strictEqual(list.find(item => item.id === 'rdxd').running, false);
  batch.fs.readdirSync = function () { scans++; return []; };
  await batched.apply();
  assert.strictEqual(scans, 2, 'one new process snapshot for all the masked services');
  console.log('ok one process scan per status or background check');

  // 2026-12-25: LG starts its uploader again after every standby. A reload would restart WebAppMgr and end YouTube in the middle of a video.
  let alive = true;
  const ended = [], kill = process.kill;
  batch.fs.readdirSync = function () { return alive ? ['32'] : []; };
  process.kill = function (pid, signal) { ended.push(pid + ' ' + signal); alive = false; };
  calls.length = 0;
  try { assert.deepStrictEqual(await batched.apply(), ['uploadd']); } finally { process.kill = kill; }
  assert.deepStrictEqual(ended, ['32 SIGTERM']);
  assert.deepStrictEqual(calls, [], 'the mask is there: no reload and no stop');
  console.log('ok a masked service that LG started again is ended without a systemd reload');

  // LG Sports: on-demand Luna services are held down with a stub bind-mounted over the program, and put back by unmounting
  const sport = setup(), mounts = new Set(), sportCalls = [], killed = [];
  sport.files['/usr/sbin/sportsalarm'] = 'ELF';
  sport.files['/usr/palm/services/com.webos.service.sportsalert/index.js'] = 'service';
  sport.files['/proc/self/mountinfo'] = '';
  sport.fs.readFileSync = function (name) {
    if (name === '/proc/self/mountinfo') return [...mounts].map((p, i) => (40 + i) + ' 1 0:1 / ' + p + ' rw - ext4 /dev/x rw').join('\n');
    if (name === '/proc/41/cmdline') return '/usr/bin/node\0/usr/palm/services/com.webos.service.sportsalert\0';
    if (!(name in sport.files)) throw new Error('missing');
    return sport.files[name];
  };
  sport.fs.readdirSync = function () { return ['40', '41', '42']; };
  sport.fs.readlinkSync = function (name) {
    if (name === '/proc/40/exe') return '/usr/sbin/sportsalarm';
    if (name === '/proc/41/exe') return '/usr/bin/node';
    if (name === '/proc/42/exe') return '/usr/bin/node';
    throw new Error('exited');
  };
  const realKill = process.kill;
  process.kill = function (pid, signal) { killed.push(pid + ' ' + signal); };
  try {
    const sports = create({
      fs: sport.fs, path: path, base: '/data', killWaitMs: 0, mountinfo: '/proc/self/mountinfo',
      defaultHeld: ['sportsalarm', 'sportsalert', 'unknown'],
      run: async function (cmd, args) {
        sportCalls.push(cmd + ' ' + args.join(' '));
        if (cmd === '/bin/mount') mounts.add(args[2]);
        if (cmd === '/bin/umount') mounts.delete(args[0]);
        return null;
      }, log: function () {}
    });
    const before = sports.list();
    assert.strictEqual(before.find(x => x.id === 'sportsalarm').running, true);
    assert.strictEqual(before.find(x => x.id === 'sportsalert').running, true, 'the JavaScript service is found by its folder');
    sports.start();
    await sports.apply();
    assert.deepStrictEqual(JSON.parse(sport.files['/data/services-disabled.json']), ['sportsalarm', 'sportsalert']);
    assert.ok(mounts.has('/usr/sbin/sportsalarm') && mounts.has('/usr/palm/services/com.webos.service.sportsalert/index.js'));
    assert.match(sport.files['/data/stubs/held-down.sh'], /exit 0/);
    assert.match(sport.files['/data/stubs/held-down.js'], /process\.exit\(0\)/);
    assert.ok(killed.includes('40 SIGTERM') && killed.includes('41 SIGTERM') && !killed.some(k => k.startsWith('42 ')),
      'only the sports processes are signalled, not other Node services');
    const mountsBefore = sportCalls.filter(c => c.startsWith('/bin/mount')).length;
    await sports.apply();
    assert.strictEqual(sportCalls.filter(c => c.startsWith('/bin/mount')).length, mountsBefore, 'a mounted stub is not mounted twice');
    const allowed = await sports.set('sportsalarm', true);
    assert.strictEqual(allowed.ok, true);
    assert.ok(!mounts.has('/usr/sbin/sportsalarm'));
    sports.start();   // the default is applied once: allowing it again is respected after a restart
    assert.deepStrictEqual(JSON.parse(sport.files['/data/services-disabled.json']), ['sportsalert']);
  } finally { process.kill = realKill; }
  console.log('ok LG Sports services are held down with a stub, once by default, and can be allowed again');
})().catch(function (error) { console.error(error); process.exitCode = 1; });
