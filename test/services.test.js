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
  assert.strictEqual(bootScans, 2, 'one snapshot per signal, regardless of the number of services');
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
})().catch(function (error) { console.error(error); process.exitCode = 1; });
