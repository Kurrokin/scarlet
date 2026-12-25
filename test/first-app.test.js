'use strict';
const { test } = require('node:test');
const assert = require('node:assert');
const fs = require('fs'), os = require('os'), path = require('path');
const { create } = require('../tv/first-app');

const LG = { common: { firstApp: { firstAppInNormal: 'com.webos.app.home' } }, inputApps: { ATV: 'com.webos.app.livetv', HDMI_1: 'com.webos.app.hdmi1' }, starfish: { a: [1, 2] } };
function tv({ lg = JSON.stringify(LG), there, setting = 'off', deaf = false, stubborn = false } = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'first-app-'));
  const lgFile = path.join(dir, 'lg.json'), ourFile = path.join(dir, 'bootd.json');
  if (lg !== null) fs.writeFileSync(lgFile, lg);
  if (there !== undefined) fs.writeFileSync(ourFile, there);
  const t = { setting, deaf, stubborn, steps: [], logs: [], has: () => fs.existsSync(ourFile), read: () => fs.readFileSync(ourFile, 'utf8'), lgFile, dir };
  t.was = '';
  t.first = create({ lgFile, ourFile, kept: { get: () => t.was, set: was => { t.was = was; } }, log: (...a) => t.logs.push(a.join(' ')), luna: async (uri, p) => {
    if (t.deaf) return { returnValue: false, errorText: 'timeout' };
    if (uri.endsWith('/getSystemSettings')) return { returnValue: true, settings: { selectedInputApp: t.setting } };
    t.steps.push(p.settings.selectedInputApp + (t.has() ? ' with the file' : ' without the file'));
    if (!t.stubborn && p.settings.selectedInputApp !== t.refuses) t.setting = p.settings.selectedInputApp;
    return { returnValue: true };
  } });
  return t;
}

test('Scarlet is entered beside everything LG has, and undone without a trace', async () => {
  const t = tv();
  assert.deepStrictEqual(await t.first.sync(true), { on: true, changed: true });
  const now = JSON.parse(t.read());
  assert.strictEqual(now.inputApps.SCARLET, 'com.aurora.scarlet');
  delete now.inputApps.SCARLET;
  assert.deepStrictEqual(now, LG);
  assert.strictEqual(t.setting, 'SCARLET');
  assert.deepStrictEqual(fs.readdirSync(t.dir).sort(), ['bootd.json', 'lg.json']);
  assert.deepStrictEqual(await t.first.sync(true), { on: true, changed: false });
  assert.deepStrictEqual(await t.first.sync(false), { on: false, changed: true });
  assert.ok(!t.has() && t.setting === 'off');
  assert.deepStrictEqual(await t.first.sync(false), { on: false, changed: false });
  // The entry is never chosen without its file, not on the way in and not on the way out.
  assert.deepStrictEqual(t.steps, ['SCARLET with the file', 'off with the file']);
  assert.strictEqual(t.logs.length, 2);
});
test('a firmware update that brings another file is followed', async () => {
  const t = tv();
  await t.first.sync(true);
  fs.writeFileSync(t.lgFile, JSON.stringify({ ...LG, added: 1 }));
  assert.deepStrictEqual(await t.first.sync(true), { on: true, changed: true });
  assert.strictEqual(JSON.parse(t.read()).added, 1);
});
test('nothing is written when the TV has no such file, an unknown one, or somebody else\'s', async () => {
  for (const lg of [null, '', '{', '[]', '{"inputApps":{}}', '{"common":{},"inputApps":[]}', '{"common":{},"inputApps":{"SCARLET":"x"}}']) {
    const t = tv({ lg });
    assert.strictEqual((await t.first.sync(true)).on, false);
    assert.ok(!t.has() && t.setting === 'off' && t.logs.length === 1);
  }
  const t = tv({ there: '{"mine":1}' });
  assert.strictEqual((await t.first.sync(true)).on, false);
  assert.strictEqual((await t.first.sync(false)).on, false);
  assert.strictEqual(t.read(), '{"mine":1}');
});
test('an input the viewer chose in LG\'s settings is not switched off with Scarlet', async () => {
  const t = tv({ setting: 'HDMI_1' });
  assert.deepStrictEqual(await t.first.sync(false), { on: false, changed: false });
  assert.strictEqual(t.setting, 'HDMI_1');
});
test('the start input of the viewer comes back when Scarlet is no longer first', async () => {
  const t = tv({ setting: 'HDMI_1' });
  await t.first.sync(true);
  assert.deepStrictEqual([t.setting, t.was], ['SCARLET', 'HDMI_1']);
  await t.first.sync(true);
  assert.strictEqual(t.was, 'HDMI_1');
  await t.first.sync(false);
  assert.deepStrictEqual([t.setting, t.was, t.has()], ['HDMI_1', '', false]);
  // One the TV no longer takes, after a firmware update: LG's own default.
  await t.first.sync(true);
  t.refuses = 'HDMI_1';
  assert.deepStrictEqual(await t.first.sync(false), { on: false, changed: true });
  assert.ok(t.setting === 'off' && !t.has());
});
test('refused is never half: nothing of an earlier start stays behind', async () => {
  // A firmware update with a file this does not know: the copy of the old one goes.
  const t = tv();
  await t.first.sync(true);
  fs.writeFileSync(t.lgFile, '{"new":1}');
  const r = await t.first.sync(true);
  assert.ok(r.on === false && r.error && !t.has() && t.setting === 'off');
  // Our own file, damaged: written again, and removable.
  const u = tv();
  await u.first.sync(true);
  fs.writeFileSync(path.join(u.dir, 'bootd.json'), '{"common":');
  assert.deepStrictEqual(await u.first.sync(true), { on: true, changed: true });
  assert.strictEqual(JSON.parse(u.read()).inputApps.SCARLET, SCARLET);
  fs.writeFileSync(path.join(u.dir, 'bootd.json'), '{"common":');
  assert.strictEqual((await u.first.sync(false)).on, false);
  assert.ok(!u.has() && u.setting === 'off');
  // No answer, for example while the TV goes to standby: it is still on, and the late launch must not be armed beside it.
  const v = tv();
  await v.first.sync(true);
  v.deaf = true;
  assert.strictEqual((await v.first.sync(true)).on, true);
  assert.ok(v.has() && v.setting === 'SCARLET');
  // Somebody else's file came in its place while the entry is chosen: theirs stays, the entry goes.
  const w = tv();
  await w.first.sync(true);
  fs.writeFileSync(path.join(w.dir, 'bootd.json'), '{"mine":1}');
  assert.strictEqual((await w.first.sync(true)).on, false);
  assert.ok(w.read() === '{"mine":1}' && w.setting === 'off');
});
test('a TV that does not answer or does not take it changes nothing', async () => {
  const t = tv({ deaf: true });
  assert.strictEqual((await t.first.sync(true)).on, false);
  assert.ok(!t.has());
  const s = tv({ stubborn: true });
  assert.strictEqual((await s.first.sync(true)).on, false);
  assert.ok(!s.has() && s.setting === 'off');
  // While the setting is not known to be gone, its file stays.
  const u = tv();
  await u.first.sync(true);
  u.deaf = true;
  assert.strictEqual((await u.first.sync(false)).on, true);
  assert.ok(u.has());
  u.deaf = false; u.stubborn = true;
  assert.strictEqual((await u.first.sync(false)).on, true);
  assert.ok(u.has() && u.setting === 'SCARLET');
});
test('switches that follow each other end with the last one', async () => {
  const t = tv();
  const all = await Promise.all([t.first.sync(true), t.first.sync(false), t.first.sync(true), t.first.sync(false)]);
  assert.deepStrictEqual(all.map(r => r.on), [true, false, true, false]);
  assert.ok(!t.has() && t.setting === 'off');
});

/* What the service does with it at power-on: the code itself, out of aurorad.js. */
const vm = require('vm');
const source = fs.readFileSync(path.join(__dirname, '..', 'tv', 'aurorad.js'), 'utf8').replace(/\r\n/g, '\n');
const cut = (from, to) => source.slice(source.indexOf(from), source.indexOf(to, source.indexOf(from)));
const SCARLET = 'com.aurora.scarlet', HDMI = 'com.webos.app.hdmi3';

async function powerOn({ reason = 'boot', front, first, marks = [], runs = true, seen = -1 }) {
  const did = [];
  const env = { bootMarker: 'opened', scarletFirst: 'first', SCARLET, scarletSeen: seen, runningApps: async () => runs === null ? [] : runs ? [HDMI, SCARLET] : [HDMI], tvPower: 'Active', POWER_URI: 'power', wakeTimer: 0, foregroundBeforeOff: '', userActivity: 0, powerGuard: null, homeTaken: true, independentHome: true,
    cfg: { homeTakeover: true }, settings: { startOnLauncher: true }, performance: { now: () => 0 }, log() {}, uptimeS: () => 31, mediaIdle: { isInput: id => /hdmi/.test(id) },
    fs: { existsSync: f => marks.includes(f) || (f === 'first' && first), openSync: f => { marks.push(f); }, closeSync() {} }, isLauncher: () => false, isHome: id => id === SCARLET,
    luna: async () => ({ state: 'Active' }), readForeground: async () => front, setTimeout: () => { did.push('retry'); }, confirmFront: () => did.push('confirm'),
    watchScarletStart: () => did.push('watch'), launchHome: async () => { did.push('home'); return { returnValue: true }; }, require: name => require('../tv/' + name.slice(2)) };
  await vm.runInNewContext('(async () => {' + cut('  async function openOnPower(', '  /* At a cold start webOS can accept') + '; await openOnPower(' + JSON.stringify(reason) + ', 8); })()', env);
  return did.join(' ');
}
test('after a cold start Home does not come back over what the viewer opened from it', async () => {
  assert.strictEqual(await powerOn({ front: HDMI, first: true }), '');
  assert.strictEqual(await powerOn({ front: 'netflix', first: true }), '');
  // The TV did not open Scarlet first, or it never showed a picture: the service opens it, as before.
  assert.strictEqual(await powerOn({ front: HDMI, first: false }), 'home confirm');
  // In front, opened by the TV and not by the service: it is still watched for a hang.
  assert.strictEqual(await powerOn({ front: SCARLET, first: true }), 'watch');
  assert.strictEqual(await powerOn({ front: SCARLET, first: false }), 'watch');
  assert.strictEqual(await powerOn({ front: SCARLET, first: true, seen: 5 }), '', 'it asks for its keys: it runs');
  // Scarlet ended after its first picture: nobody chose what is there now.
  assert.strictEqual(await powerOn({ front: HDMI, first: true, runs: false }), 'home confirm');
  assert.strictEqual(await powerOn({ front: '', first: true, runs: false }), 'home confirm');
  assert.strictEqual(await powerOn({ front: '', first: true }), 'retry', 'an app that is still opening');
  assert.strictEqual(await powerOn({ front: HDMI, first: true, runs: null }), 'retry', 'a TV too busy to answer');
  // A wake from standby is not a cold start: the mark of the last one says nothing.
  assert.strictEqual(await powerOn({ reason: 'wake', front: HDMI, first: true }), 'home confirm');
  assert.strictEqual(await powerOn({ reason: 'wake', front: SCARLET, first: true }), '');
});
test('a Scarlet that runs behind the input just opened is not taken for one that did not start', async () => {
  async function watch(front, runs) {
    const did = [];
    let due;
    const env = { performance: { now: () => 100 }, scarletTrial: null, scarletSeen: -1, scarletMisses: 0, userActivity: 3, actualForeground: SCARLET, settings: { scarletHome: true }, poweringOff: false, tvPower: 'Active', SCARLET,
      isHome: id => id === SCARLET, isLauncher: () => false, launcherId: () => 'aurora', spareId: () => 'aurora', auroraThere: () => true, independentHome: false, HOME_ID: 'lg-home', log() {}, toast() {}, setTimeout: f => { due = f; }, runningApps: async () => runs === null ? [] : runs ? [HDMI, SCARLET] : [HDMI],
      saveSettings() {}, closeApp: async () => { did.push('close'); }, launch: async id => { did.push(id); return {}; } };
    vm.runInNewContext(cut('function watchScarletStart(', '\nasync function openScarletPage(') + '\nwatchScarletStart();', env);
    env.actualForeground = front;
    await due();
    return did.join(' ');
  }
  assert.strictEqual(await watch(HDMI, true), '');
  assert.strictEqual(await watch(HDMI, null), '', 'a TV too busy to answer');
  assert.strictEqual(await watch(HDMI, false), 'close aurora');
  assert.strictEqual(await watch(SCARLET, true), 'close aurora', 'in front and silent: it hangs');
});
test('the late launch is armed only when the TV does not open Scarlet itself', async () => {
  async function arm({ home = SCARLET, on = true, start = true, done = true } = {}) {
    const calls = [], asked = [];
    const env = { SCARLET, state: { bootActivity: 7 }, saveState() {}, cfg: { launchLauncherOnBoot: true }, settings: { startOnLauncher: start }, primaryHomeId: () => home, log() {},
      firstApp: { sync: async want => { asked.push(want); return { on: want && on }; } },
      luna: async (uri, p) => { const what = uri.split('/').pop(); if (what === 'create') calls.push(p.activity.callback.params.id); if (what === 'cancel') calls.push('cancel');
        return what === 'getBootStatus' ? { signals: { 'boot-done': done } } : what === 'list' ? { activities: [] } : { returnValue: true, activityId: 9 }; } };
    await vm.runInNewContext('(async () => { let arming = null;' + cut('  function armBootLaunch() {', '  refreshBootActivity = ') + '; await armBootLaunch(); })()', env);
    return calls.join(' ') + ' | ' + asked.join(' ');
  }
  assert.strictEqual(await arm(), 'cancel | true');
  assert.strictEqual(await arm({ on: false }), 'cancel com.aurora.scarlet | true');
  assert.strictEqual(await arm({ home: 'com.aurora.launcher' }), 'cancel com.aurora.launcher | false');
  assert.strictEqual(await arm({ start: false }), 'cancel | false');
  assert.strictEqual(await arm({ done: false }), ' | ');
});
