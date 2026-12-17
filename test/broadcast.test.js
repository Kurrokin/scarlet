'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const create = require('../tv/broadcast');

function fixture({ region = 'DVB', sam = true, foreign = false, unsafe = false, fail = false } = {}) {
  const target = '/usr/sbin/legacy-broadcast-dvb';
  const cover = '/run/aurora-legacy-dvb.block';
  const original = { dev: 1, ino: 20, uid: 0, mode: 0o755, size: 1000, isFile: () => true };
  const files = new Map([[target, original]]);
  const calls = [];
  let mounted = foreign;
  const fs = {
    lstatSync: file => files.get(file), existsSync: file => files.has(file),
    unlinkSync: file => files.delete(file),
    writeFileSync(file, data, opts) {
      assert.equal(opts.flag, 'wx');
      files.set(file, { ...original, dev: 2, size: data.length, mode: unsafe ? 0o755 : opts.mode });
    },
    readFileSync(file) {
      if (file === '/proc/self/mountinfo') return mounted ? '22 0 0:1 /file ' + target + ' rw - tmpfs tmpfs rw' : '';
      assert.equal(file, '/tmp/var/run/tvconfig/nyx/tv.nyx.json');
      return JSON.stringify({ 'tv.nyx': { tvBroadcastSystem: region } });
    }
  };
  async function run(cmd, args) {
    if (cmd === 'curl') return { stdout: JSON.stringify({ liveTvBlocked: sam }) };
    calls.push(cmd);
    if (cmd === '/usr/bin/mount') {
      assert.deepEqual(args, ['--bind', cover, target]);
      if (fail) throw Error('mount failed');
      mounted = true;
      files.set(target, files.get(cover));
    } else {
      assert.equal(cmd, '/usr/bin/umount');
      assert.deepEqual(args, [target]);
      mounted = false;
      files.set(target, original);
    }
  }
  return { api: create({ fs, run }), calls };
}

test('DVB block is opt-in, idempotent and releases with the Live TV policy', async () => {
  const { api, calls } = fixture();
  assert.equal(await api.apply(true), false);
  assert.equal(await api.set(true), true);
  assert.equal(await api.apply(true), true);
  assert.equal(await api.apply(false), false);
  assert.equal(await api.apply(true), true);
  await api.set(false);
  assert.deepEqual(api.status(), { requested: false, state: 'clear' });
  assert.deepEqual(calls, ['/usr/bin/mount', '/usr/bin/umount', '/usr/bin/mount', '/usr/bin/umount']);
});

test('DVB block requires SAM, a DVB profile and a safe RAM file', async () => {
  for (const opts of [{ sam: false }, { region: 'ATSC' }, { unsafe: true }]) {
    const { api, calls } = fixture(opts);
    await assert.rejects(api.set(true));
    assert.equal(api.status().requested, false);
    assert.deepEqual(calls, []);
  }
});

test('DVB policy never covers or releases a foreign mount', async () => {
  const { api, calls } = fixture({ foreign: true });
  await assert.rejects(api.set(true), /foreign/);
  await api.set(false);
  assert.deepEqual(calls, []);
});

test('failed first mount does not opt the TV in on subsequent boots', async () => {
  const { api, calls } = fixture({ fail: true });
  await assert.rejects(api.set(true), /mount failed/);
  assert.equal(await api.apply(true), false);
  assert.equal(calls.length, 1);
});
