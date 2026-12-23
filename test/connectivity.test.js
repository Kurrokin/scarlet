'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const path = require('node:path').posix;
const createConnectivity = require('../tv/connectivity');

function setup() {
  const files = new Map(), links = new Map(), calls = [];
  const active = new Set(['airplay-adaptor.service', 'chromecast-provisioning.service', 'miracast.service',
    'ssdp-discovery-lgtv.service', 'voiceconductor.service', 'voiceinput.service',
    'nudge.service', 'connman.service', 'luna-bus.service']);
  const installed = [...active, 'vendor-voice.service'];
  const fs = {
    mkdirSync() {},
    existsSync(file) { return files.has(file) || links.has(file); },
    readFileSync(file) { if (!files.has(file)) throw new Error('missing file'); return files.get(file); },
    writeFileSync(file, value) { files.set(file, value); },
    renameSync(from, to) { files.set(to, files.get(from)); files.delete(from); },
    readlinkSync(file) { if (!links.has(file)) throw new Error('missing link'); return links.get(file); },
    symlinkSync(target, file) { assert.ok(!this.existsSync(file)); links.set(file, target); },
    unlinkSync(file) { assert.ok(links.delete(file)); }
  };
  let reloadFailed = false, showStates = false;
  const opts = {
    fs, path, log() {}, base: '/state', runtime: '/runtime', masks: '/masks', individualMasks: '/individual',
    optional: ['nudge.service'],
    async run(args) {
      calls.push(args);
      if (args[0] === 'list-unit-files') return installed.map(unit => unit +
        (links.has('/masks/' + unit) || links.has('/individual/' + unit) ? ' masked' : ' enabled')).join('\n');
      if (args[0] === 'list-units') return Array.from(active, unit => unit + ' loaded active running').join('\n');
      if (args[0] === 'daemon-reload' && reloadFailed) return null;
      if (args[0] === 'stop') for (const unit of args.slice(2)) active.delete(unit);
      if (args[0] === 'start') for (const unit of args.slice(2)) active.add(unit);
      if (args[0] === 'show' && showStates) return args.slice(3).map(unit => [
        'Id=' + unit, 'LoadState=' + (links.has('/masks/' + unit) ? 'masked' : 'loaded'),
        'ActiveState=' + (active.has(unit) ? 'active' : 'inactive')
      ].join('\n')).join('\n\n');
      return '';
    }
  };
  return { create: () => createConnectivity(opts), files, links, calls, active, installed, opts,
    failReload(fail, inspect = false) { reloadFailed = fail; showStates = inspect; } };
}

function directSetup() {
  const s = setup();
  const p = { state: 'DISCONNECTED', configured: '0', groups: [], socket: 7, result: 'OK', changes: [] };
  s.files.set('/sys/module/wlan_mt7668_usb', '');
  s.opts.fs.statSync = () => ({ ino: p.socket, ctimeMs: 40, isSocket: () => true });
  s.opts.fs.readdirSync = () => p.groups;
  s.opts.p2p = async args => {
    if (args[0] === 'get') return p.configured;
    if (args[0] === 'status') return 'wpa_state=' + p.state;
    assert.deepEqual(args.slice(0, 2), ['p2p_set', 'disabled']);
    p.changes.push(args[2]);
    return p.result;
  };
  s.optIn = () => s.files.set('/state/wifi-direct-guard.json', '{"enabled":true}');
  return { ...s, p };
}
test('Wi-Fi Direct uses explicit opt-in and restores only the runtime change it owns', async () => {
  const s = directSetup();
  await s.create().status();
  assert.deepEqual(s.p.changes, []);
  s.optIn();
  await s.create().status();
  const restarted = s.create();
  await restarted.status();
  assert.deepEqual(s.p.changes, ['1']);
  await restarted.set('miracast', true);
  assert.deepEqual(s.p.changes, ['1','0']);
  assert.ok(s.active.has('miracast.service'));
  assert.ok(s.active.has('connman.service'));
  await restarted.set('miracast', false);
  s.p.socket++;
  await restarted.set('miracast', true);
  assert.deepEqual(s.p.changes, ['1','0','1']);
});
test('Wi-Fi Direct leaves an active link, another group or disabled interface alone', async () => {
  for (const change of [{ state: 'COMPLETED' }, { groups: ['p2p-p2p0-0'] }, { configured: '1' }]) {
    const s = directSetup();
    s.optIn(); Object.assign(s.p, change);
    const c = s.create();
    await c.status();
    await c.set('miracast', true);
    assert.deepEqual(s.p.changes, []);
  }
});
test('a timed-out Wi-Fi Direct change retries and a failed restore retains ownership', async () => {
  const s = directSetup();
  s.optIn(); s.p.result = null;
  await s.create().status();
  s.p.result = 'OK';
  await s.create().status();
  s.p.result = 'FAIL';
  await s.create().set('miracast', true);
  s.p.result = 'OK';
  await s.create().status();
  assert.deepEqual(s.p.changes, ['1','1','0','0']);
});
test('default shortcuts hold down five detected features and leave other services active', async () => {
  const s = setup();
  const controls = s.create();
  const result = await controls.status();
  for (const id of ['airplay', 'chromecast', 'miracast', 'discovery', 'voice'])
    assert.deepEqual(result[id], { enabled: false, available: true, applied: true });
  assert.deepEqual(result.webos, { enabled: true, available: true, applied: true });
  assert.deepEqual([...s.active], ['nudge.service', 'connman.service', 'luna-bus.service']);
  assert.equal(s.links.size, 6);
  assert.equal(controls.supports('__proto__'), false);
});

test('choices persist and enabling removes only Aurora masks', async () => {
  const s = setup();
  s.links.set('/individual/nudge.service', '/dev/null');
  const controls = s.create();
  await controls.status();
  await Promise.all([controls.set('airplay', true), controls.set('voice', true), controls.set('webos', false)]);
  assert.ok(s.active.has('airplay-adaptor.service'));
  assert.ok(s.active.has('voiceconductor.service'));
  assert.ok(s.active.has('voiceinput.service'));
  assert.ok(!s.active.has('nudge.service'));
  const restarted = s.create();
  const result = await restarted.status();
  assert.equal(result.webos.enabled, false);
  assert.equal(result.airplay.enabled, true);
  assert.equal(result.voice.enabled, true);
  assert.equal((await restarted.set('webos', true)).webos.applied, true);
  assert.equal(s.links.get('/individual/nudge.service'), '/dev/null');
  assert.ok(!s.active.has('nudge.service'));
});

test('unavailable features are distinct from failed reloads, which can be retried', async () => {
  const s = setup();
  s.installed.splice(s.installed.indexOf('miracast.service'), 1);
  s.failReload(true);
  const controls = s.create();
  const initial = await controls.status();
  assert.equal(initial.miracast.available, false);
  assert.equal(initial.airplay.available, true);
  assert.equal(initial.airplay.applied, false);
  s.failReload(false);
  const after = await controls.set('airplay', false);
  assert.equal(after.airplay.applied, true);
  assert.equal(s.calls.filter(args => args[0] === 'daemon-reload').length, 2);
  const masked = setup();
  masked.failReload(true, true);
  const verified = await masked.create().status();
  assert.equal(verified.airplay.applied, true);
  assert.equal(verified.webos.applied, true);
});

/* AirPlay's and Chromecast's receivers, which LG's bus starts on demand: a simulated file system with bind mounts. */
function receiverSetup() {
  const s = setup(), fs = s.opts.fs, mounted = new Map(), log = [];
  const AIR = '/usr/sbin/airplay', CELL = '/cast/cell', JAIL = '/jail/cast/cell';
  const real = { [AIR]: { ino: 1, size: 900 }, [CELL]: { ino: 2, size: 800 }, [JAIL]: { ino: 2, size: 800 } };
  const cover = '/run/aurora-cast.block';
  const own = file => file === cover ? s.files.has(cover) && { ino: 77, size: 0 } : real[file];
  fs.lstatSync = file => { const at = own(mounted.get(file) || file); return at ? { dev: 1, ...at, isFile: () => true } : undefined; };
  const read = fs.readFileSync;
  fs.readFileSync = file => file === '/proc/self/mountinfo' ? [...mounted.keys()].map((file, i) => i + ' 1 0:1 /x ' + file + ' rw').join('\n') : read(file);
  s.opts.receivers = { airplay: [AIR], chromecast: [CELL, JAIL] };
  s.opts.mount = async (args, off) => { if (off) { assert.ok(mounted.delete(args[0])); } else { assert.deepEqual(args.slice(0, 2), ['--bind', cover]); mounted.set(args[2], cover); } };
  s.opts.end = files => log.push('end ' + files[0]);
  s.opts.wake = async id => { log.push('wake ' + id); };
  s.opts.again = fn => { s.retry = fn; return 1; };
  return { ...s, mounted, log, real, AIR, CELL, JAIL, retryNow: () => s.retry() };
}
test('off covers the receivers and ends them, on frees them and wakes them, and a second round changes nothing', async () => {
  const s = receiverSetup(), c = s.create();
  const result = await c.status();
  assert.deepEqual([...s.mounted.keys()].sort(), [s.CELL, s.JAIL, s.AIR].sort());
  assert.deepEqual([result.airplay.applied, result.chromecast.applied], [true, true]);
  assert.deepEqual(s.log, ['end ' + s.AIR, 'end ' + s.CELL]);
  await c.set('airplay', true);
  assert.deepEqual([...s.mounted.keys()].sort(), [s.CELL, s.JAIL].sort());
  assert.equal(s.log.at(-1), 'wake airplay');
  await c.set('airplay', false);
  assert.ok(s.mounted.has(s.AIR));
  const again = await s.create().status();
  assert.equal(s.mounted.size, 3);
  assert.equal(again.chromecast.applied, true, 'covered by the service before it started again');
});
test('a receiver somebody else covered is left alone and said so, a missing one is no fault', async () => {
  const s = receiverSetup();
  s.mounted.set(s.AIR, s.CELL);
  delete s.real[s.JAIL];
  const result = await s.create().status();
  assert.equal(s.mounted.get(s.AIR), s.CELL);
  assert.deepEqual([result.airplay.applied, result.chromecast.applied], [false, true]);
  assert.ok(!s.log.includes('end ' + s.AIR));
});
test('while systemctl is too slow the receivers are closed all the same, and it is asked again', async () => {
  const s = receiverSetup(), run = s.opts.run;
  let slow = true;
  s.opts.run = async args => slow && args[0] === 'list-unit-files' ? null : run(args);
  const c = s.create(), first = await c.status();
  assert.equal(s.mounted.size, 3);
  assert.deepEqual(first.airplay, { enabled: false, available: true, applied: false });
  slow = false;
  s.retryNow();
  await c.set('voice', false);
  assert.equal(c.cachedStatus().airplay.applied, true);
  // What was known stays when it is slow again.
  slow = true;
  assert.equal((await c.set('voice', false)).miracast.available, true);
});
test('devices on the network: one each, with their own name, never the TV itself or a description from elsewhere', async () => {
  const { nearby } = require('../tv/connectivity');
  const asked = [];
  const dgram = { createSocket() {
    const on = {};
    return { on: (name, fn) => { on[name] = fn; }, close() {}, bind(port, ready) { ready(); }, send(text) {
      assert.match(text, /^M-SEARCH/);
      const say = (address, st, location) => on.message('HTTP/1.1 200 OK\r\nST: ' + st + '\r\nLOCATION: ' + location + '\r\n\r\n', { address });
      say('192.0.2.1', 'urn:schemas-upnp-org:device:InternetGatewayDevice:1', 'http://192.0.2.1:5000/root.xml');
      say('192.0.2.1', 'upnp:rootdevice', 'http://192.0.2.1:5000/root.xml');
      say('192.0.2.7', 'urn:schemas-upnp-org:device:MediaServer:1', 'http://198.51.100.9/evil.xml');
      say('192.0.2.50', 'upnp:rootdevice', 'http://192.0.2.50/me.xml');
    } };
  } };
  const devices = await nearby({ own: ['192.0.2.50'], dgram, time: 20, read: async url => { asked.push(url); return '<root><friendlyName>Home &amp; Router</friendlyName></root>'; } });
  assert.deepEqual(devices, [{ address: '192.0.2.7', kind: 'Media server', name: '192.0.2.7' }, { address: '192.0.2.1', kind: 'Router', name: 'Home & Router' }]);
  assert.deepEqual(asked, ['http://192.0.2.1:5000/root.xml']);
});
test('a device that answers slowly, endlessly or with too much never holds the list up', async () => {
  const http = require('node:http'), { describe } = require('../tv/connectivity');
  const server = http.createServer((req, res) => {
    if (req.url === '/good') return res.end('<friendlyName>NAS</friendlyName>');
    if (req.url === '/long') return res.end('x'.repeat(300000));
    if (req.url === '/stall') return res.write('<friendlyName>Stall</friendlyName>');
    const drip = setInterval(() => res.write('.'), 100);
    res.on('close', () => clearInterval(drip));
  });
  await new Promise(done => server.listen(0, '127.0.0.1', done));
  try {
    const at = 'http://127.0.0.1:' + server.address().port, begun = Date.now();
    const [good, long, stall, drip] = await Promise.all(['/good', '/long', '/stall', '/drip'].map(p => describe(at + p)));
    assert.equal(good, '<friendlyName>NAS</friendlyName>');
    assert.ok(long.length < 200000 && /Stall/.test(stall) && /^\.+$/.test(drip));
    assert.ok(Date.now() - begun < 3000);
    assert.equal(await describe('http://127.0.0.1:1/none'), '');
  } finally { server.closeAllConnections(); server.close(); }
});
test('the service keeps the tiles of the connections when the viewer changes their tiles', () => {
  const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
  const allowed = eval(/const LARGE_SHORTCUTS = (\[[^\]]+\]);/.exec(source)[1]);
  const drawer = require('../scarlet/assets/drawer.json');
  for (const id of drawer.grid.concat(drawer.features.map(f => f + 'Big'))) assert.ok(allowed.includes(id), id);
  assert.ok(!drawer.defaults.some(id => drawer.grid.includes(id + 'Big')), 'no connection is there twice');
});
