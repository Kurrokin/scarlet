'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');

test('the lasting log keeps the Plex route and Wi-Fi lines, and no chatter', () => {
  const keep = eval(/const KEEP_LINES = (\/.*\/);/.exec(source)[1]);
  for (const text of ['Plex LAN route refreshed via wlan0', 'Plex LAN route removed: 192.0.2.5 answers directly on wlan0', 'Plex LAN route: spawn ip ENOENT',
    'Plex server is at 192.0.2.5 now (configured 192.0.2.4): the route follows it', 'Wi-Fi on from Quick Settings', 'Wi-Fi: the connection manager refused, trying connman',
    'Wi-Fi after switching on: not connected', 'Wi-Fi Direct guard: paused discovery', 'LAN: router 192.0.2.1 answers', 'network: wifi connected']) assert.ok(keep.test(text), text);
  for (const text of ['cmd launcher', 'library index: Films HTTP 500', 'linked to Plex']) assert.ok(!keep.test(text), text);
});

test('the SSH check over the TV\'s own address is gone; the way to the computers is checked in tv/ssh.js', () => {
  assert.doesNotMatch(source, /checkSshOutside|sshOutside|SSH on/);
  assert.match(source, /lanPresence\(/);
});

test('the power state is asked every 5 s until its subscription answers, then every 30 s, and at once after a suspend', () => {
  const from = source.indexOf('  let powerHeard'), code = source.slice(from, source.indexOf('  }, 5000);', from) + 11);
  let clock = 1e12, asked = 0, tick, sub, uptime = 5000, own = 0;
  const states = [], env = { POWER_URI: 'power', updatePower: r => { if (r.state) states.push(r.state); }, Date: { now: () => clock }, Math, parseFloat, tvPower: 'Active', actualForeground: '', foregroundBeforeOff: '', userActivity: 0,
    fs: { readFileSync: () => uptime + ' 1.0' }, performance: { now: () => own * 1000 },
    luna: () => { asked++; return Promise.resolve({}); }, setInterval: (f, ms) => { assert.equal(ms, 5000); tick = f; },
    subscribe: (uri, params, message, start) => { sub = { message, start }; start(); } };
  vm.runInNewContext(code, env);
  const run = seconds => { asked = 0; for (let s = 0; s < seconds; s += 5) { clock += 5000; uptime += 5; own += 5; tick(); } return asked; };
  assert.equal(run(60), 12);
  sub.message({ returnValue: false });
  assert.equal(run(60), 12, 'a refusal is not an answer');
  sub.message({ state: 'Active' });
  run(30);
  assert.equal(run(300), 10);
  clock += 3 * 3600000;
  states.length = 0;
  assert.equal(run(5), 1, 'the first tick after a suspend');
  assert.deepEqual(states, [], 'a clock that was set is not a suspend');
  uptime += 600;
  run(5);
  assert.deepEqual(states, ['Suspend'], 'the TV slept without saying so');
  env.tvPower = 'Suspend'; uptime += 600; run(5);
  assert.deepEqual(states, ['Suspend'], 'once is enough');
  sub.start();
  assert.equal(run(60), 12, 'a subscription that started again has not answered yet');
});

test('a suspend the TV told of is one wake, one it did not tell of is still noticed', async () => {
  const from = source.indexOf('  function updatePower(reply) {'), code = source.slice(from, source.indexOf('  }, 5000);', from) + 11);
  let uptime = 5000, own = 0, clock = 1e12, tick, tell, tv = 'Active';
  const wakes = [];
  const env = { POWER_URI: 'power', Date: { now: () => clock }, Math, parseFloat, tvPower: 'Active', actualForeground: 'com.webos.app.hdmi3', foregroundBeforeOff: '', fgApp: '', userActivity: 0, TV_PLAYER: 'com.aurora.tvplayer', coldPending: false, wakeTimer: 0, liveTvBlocked: true,
    cfg: { launchLauncherOnBoot: true }, returningFromStandby: /^(active standby|standby|suspend(?:ed)?|power off)$/i, fs: { readFileSync: () => uptime + ' 1' }, performance: { now: () => own * 1000 },
    pixelCleaning: { observe() {} }, wallpapers: { checkDaily: async () => {} }, nativePanel: null, prepareOnInput() {}, log() {}, noteActivity() {}, checkSsh() {}, armBootLaunch() {}, checkPlexRoute() {}, enforceLiveTv() {},
    clearTimeout() {}, setTimeout: f => f(), openOnPower: async reason => { wakes.push(reason + ' ' + env.actualForeground); },
    luna: async () => ({ state: tv }), setInterval: f => { tick = f; }, subscribe: (uri, params, message, start) => { tell = message; start(); } };
  vm.runInNewContext(code, env);
  const pass = async s => { clock += s * 1000; uptime += s; own += s; tick(); await null; await null; };
  const sleep = s => { clock += s * 1000; uptime += s; };
  tell({ state: 'Active' });
  await pass(5); await pass(5);
  tell({ state: 'Active Standby' }); sleep(3600); tell({ state: 'Active' });
  assert.equal(wakes.length, 1);
  env.actualForeground = 'com.webos.app.hdmi3';
  for (let i = 0; i < 10; i++) await pass(5);
  assert.equal(wakes.length, 1, 'nothing opens over the input chosen after the wake');
  sleep(3600);
  await pass(5);
  assert.equal(wakes.length, 2, 'asleep without a word');
  for (let i = 0; i < 10; i++) await pass(5);
  assert.equal(wakes.length, 2);
  // The viewer woke the TV and opened an app or another input before the service looked: Home stays away from both.
  const opens = () => require('../tv/home').opensOnPower({ foreground: env.actualForeground, beforeOff: env.foregroundBeforeOff, isLauncher: () => false, isInput: id => /hdmi/.test(id) });
  sleep(3600); env.actualForeground = 'netflix'; env.userActivity++;
  await pass(5);
  assert.deepEqual([wakes.length, env.foregroundBeforeOff, opens()], [2, 'com.webos.app.hdmi3', false]);
  assert.equal(env.tvPower, 'Active', 'asked again at once');
  sleep(3600); env.actualForeground = 'com.webos.app.hdmi2'; env.userActivity++;
  await pass(5);
  assert.equal(wakes.length, 2);
  env.actualForeground = 'netflix'; await pass(5);
  // The app that was in front before the TV slept is still there: Home opens, as after a suspend the TV told of.
  await pass(5); sleep(3600); await pass(5);
  assert.deepEqual([wakes.length, env.foregroundBeforeOff, opens()], [3, 'netflix', true]);
});

test('a subscription tells when it starts, each time', () => {
  const from = source.indexOf('function subscribe('), code = source.slice(from, source.indexOf('\n}\n', from) + 3);
  const children = [], again = [];
  const context = { exiting: false, subscriptions: new Set(), log() {}, setTimeout: f => again.push(f), Object, JSON, started: 0,
    cp: { spawn: () => { const on = {}, p = { stdout: { on() {} }, on: (e, f) => { on[e] = f; } }; children.push(on); return p; } } };
  vm.runInNewContext(code + "subscribe('luna://x', {}, () => {}, () => { started++; });", context);
  assert.equal(context.started, 1);
  children[0].close(); again[0]();
  assert.equal(context.started, 2);
});
