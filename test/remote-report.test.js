'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const remote = require('../tv/remote');
const reports = require('../tv/report');

function tmp(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-remote-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
const exec = cmd => ({ action: 'exec', command: '/media/developer/aurora/tvctl.sh ' + cmd });

test('remote buttons switch Aurora\'s preset off and on, one or all, and leave other bindings alone', t => {
  const base = tmp(t), file = path.join(base, 'hook', 'keybinds.json'), settings = {};
  fs.writeFileSync(path.join(base, 'keybinds-aurora.json'), JSON.stringify({ 773: exec('launcher'), 412: exec('back'), 787: { action: 'ignore' } }));
  fs.mkdirSync(path.dirname(file));
  fs.writeFileSync(file, JSON.stringify({ 773: exec('launcher'), 412: exec('back'), 999: { action: 'ignore' } }));
  fs.writeFileSync(path.join(base, 'keybinds-before-aurora.json'), JSON.stringify({ 412: { action: 'passthrough' } }));
  const r = remote({ base, file, log: () => {}, settings, saveSettings: change => Object.assign(settings, change) });
  let s = r.status();
  assert.deepEqual(s.buttons.filter(b => b.on !== null).map(b => [b.code, b.on]),
    [['773', true], ['412', true], ['787', false], ['blue-hold', true]]);
  assert.match(s.buttons[0].does, /Aurora's Home/);
  assert.equal(s.buttons.find(b => b.code === '400').action, 'tv', 'a button the preset leaves alone is the TV\'s');
  r.setOne('773', false);
  let now = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.equal(now[773], undefined, 'Home goes back to the TV');
  assert.deepEqual(now[999], { action: 'ignore' }, 'a binding that is not Aurora\'s stays');
  r.setOne('412', false);
  now = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.deepEqual(now[412], { action: 'passthrough' }, 'the binding from before Aurora comes back');
  s = r.setAll(true);
  assert.equal(s.on, s.total);
  s = r.setAll(false);
  assert.equal(s.on, 0);
  assert.equal(settings.blueHold, false);
  now = JSON.parse(fs.readFileSync(file, 'utf8'));
  assert.deepEqual(Object.keys(now).sort(), ['412', '999']);
});

test('a remote button is mapped to an action, to nothing or back to the TV; BACK only to BACK or the TV', t => {
  const base = tmp(t), file = path.join(base, 'hook', 'keybinds.json'), settings = {};
  fs.writeFileSync(path.join(base, 'keybinds-aurora.json'), JSON.stringify({ 402: exec('bright-up'), 412: exec('back') }));
  fs.mkdirSync(path.dirname(file));
  fs.writeFileSync(file, JSON.stringify({ 402: exec('bright-up'), 412: exec('back') }));
  const r = remote({ base, file, log: () => {}, settings, saveSettings: change => Object.assign(settings, change) });
  let s = r.map('402', 'screensaver');
  assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8'))[402], exec('screensaver'));
  assert.equal(s.buttons.find(b => b.code === '402').action, 'screensaver');
  assert.equal(s.buttons.find(b => b.code === '402').on, false, 'no longer Aurora\'s preset');
  r.map('400', 'none');
  assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8'))[400], { action: 'ignore' });
  s = r.map('400', 'tv');
  assert.equal(JSON.parse(fs.readFileSync(file, 'utf8'))[400], undefined);
  assert.equal(s.buttons.find(b => b.code === '400').does, "The TV's own (LG)");
  assert.throws(() => r.map('412', 'screensaver'), /cannot/);
  assert.throws(() => r.map('116', 'launcher'), /Not a button/);
  // a "before" copy taken while Aurora's preset was already on (Aurora's own "switched off" binding) is not the TV's
  fs.writeFileSync(path.join(base, 'keybinds-aurora.json'), JSON.stringify({ 402: exec('bright-up'), 412: exec('back'), 787: { action: 'ignore' } }));
  fs.writeFileSync(path.join(base, 'keybinds-before-aurora.json'), JSON.stringify({ 787: { action: 'ignore' }, 412: exec('back') }));
  r.map('787', 'tv');
  assert.equal(JSON.parse(fs.readFileSync(file, 'utf8'))[787], undefined, 'Channel List goes back to the TV');
  r.map('blue-hold', 'tv');
  assert.equal(settings.blueHold, false);
  s = r.setAll(true);
  assert.equal(s.on, s.total);
  assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8'))[402], exec('bright-up'));
});

test('the owner\'s remote (2.5.5, codes from the button check): Apps 1038 and AD/SAP 994 are the TV\'s until mapped, LIST is 362', t => {
  const base = tmp(t), file = path.join(base, 'hook', 'keybinds.json'), settings = {};
  fs.writeFileSync(path.join(base, 'keybinds-aurora.json'), JSON.stringify({ 1083: exec('screensaver') }));
  fs.mkdirSync(path.dirname(file));
  fs.writeFileSync(file, JSON.stringify({ 1083: exec('screensaver') }));
  const r = remote({ base, file, log: () => {}, settings, saveSettings: change => Object.assign(settings, change) });
  let s = r.status();
  const apps = s.buttons.find(b => b.code === '1038');
  assert.equal(apps.button, 'Apps');
  assert.equal(apps.action, 'tv');
  assert.equal(apps.on, null, 'Aurora\'s preset leaves Apps to the TV');
  assert.equal(s.buttons.find(b => b.code === '1083').button, 'VIVO go');
  assert.equal(s.buttons.find(b => b.code === '362').button, 'LIST');
  assert.equal(s.buttons.find(b => b.code === '994').action, 'tv');
  assert.equal(s.buttons.find(b => b.code === '1098'), undefined, 'LG\'s IR_KEY_APPS is not what the owner\'s Apps key sends');
  s = r.map('1038', 'recents');
  assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8'))[1038], exec('recents'));
  assert.equal(s.buttons.find(b => b.code === '1038').action, 'recents');
  r.map('1038', 'tv');
  assert.equal(JSON.parse(fs.readFileSync(file, 'utf8'))[1038], undefined);
});

test('kernel summaries keep the panic and identify the Wi-Fi Direct stack without disclosing it', () => {
  const fault = ['cfg80211_remain_on_channel_expired+0x58', 'p2pDevFsmRunEventTimeout+0x12 [wlan_mt7668_usb]',
    'Kernel panic - not syncing: SP/PC alignment exception: Fatal exception'];
  assert.match(reports.describeFault(fault.join('\n')), /Wi-Fi Direct channel expiry/);
  assert.doesNotMatch(reports.describeFault(fault.join('\n')), /0x58|0x12/);
  assert.doesNotMatch(reports.describeFault(fault[2]), /Wi-Fi Direct/);
  const oom = reports.describeFault('OOM notifier\n'.repeat(75) + 'Kernel panic - not syncing: Out of memory');
  assert.match(oom, /System memory exhausted/);
  assert.match(oom, /Kernel panic/);
});

test('a report is cleaned for the public repository, kept without a token and sent with one', async t => {
  const base = tmp(t);
  const cleaned = reports.clean('front: 10.0.0.6 -> https://watched.cx/tv/100001?s=1&e=10 token ghp_abcdefghijklmnopqrstuvwxyz0123 "A Quiet Film" 02:00:5e:10:00:01');
  assert.doesNotMatch(cleaned, /10\.0\.0\.6|100001|ghp_|A Quiet|02:00/);
  const sent = [];
  const make = request => reports({ base, log: () => {}, version: '2.5.3', foreground: () => 'youtube.leanback.v4',
    memory: () => ({ available: 400, swapFree: 300 }), run: async () => '', request });
  const kept = await make(async () => { throw new Error('offline'); }).send({ note: 'black screen at 10.0.0.6' });
  assert.equal(kept.sent, false);
  assert.equal(kept.pending, 1);
  const text = fs.readFileSync(path.join(base, 'reports', kept.kept), 'utf8');
  assert.match(text, /Aurora 2\.5\.3/);
  assert.doesNotMatch(text, /10\.0\.0\.6/);
  fs.writeFileSync(path.join(base, 'github-report-token'), 'github_pat_' + 'x'.repeat(40));
  const ok = await make(async (token, issue) => { sent.push([token, issue]); return { html_url: 'https://github.com/x/y/issues/7', number: 7 }; }).send({});
  assert.equal(ok.sent, true);
  assert.equal(ok.number, 7);
  assert.deepEqual(sent[0][1].labels, ['crash-report']);
});

test('GREEN held steps the menus 30, 50, 100 %, but never inside a player or without Aurora\'s buttons', () => {
  const source = require('node:fs').readFileSync(require('node:path').join(__dirname, '../tv/aurorad.js'), 'utf8');
  const code = source.slice(source.indexOf('const GREEN_CODE = 399;'), source.indexOf('// The log is watched (inotify:'));
  const run = (over = {}) => {
    const h = { settings: {}, timers: [], bindings: { 412: { action: 'exec', command: '/media/developer/aurora/tvctl.sh back' } }, ...over };
    h.key = new Function('settings', 'saveSettings', 'setTimeout', 'clearTimeout', 'readJSON', 'log', 'launch', 'scarletPress', 'fgApp', 'isLauncher', 'youtube',
      "const UI_LIGHTS = [30, 50, 100], uiLight = () => settings.uiLight || 100, KEYBINDS = '', TV_PLAYER = 'tv', PC_PLAYER = 'pc', CC_APP = 'cc', SCARLET = 's', actualForeground = fgApp, overlayVisible = false, nativePanel = null, settingsResponse = () => settings;" +
      code + ';return { greenKey };')(h.settings, c => Object.assign(h.settings, c), f => { h.timers.push(f); return h.timers.length; }, n => { if (n) h.timers[n - 1] = null; },
      () => h.bindings, () => {}, async (id, params) => { h.launched = [id, params]; }, async () => {}, h.app || 'youtube', id => id === 'home', null);
    h.hold = () => { h.key.greenKey(1); h.timers.filter(Boolean).forEach(f => f()); h.timers.length = 0; h.key.greenKey(0); };
    return h;
  };
  const h = run(), seen = [];
  for (let i = 0; i < 4; i++) { h.hold(); seen.push(h.settings.uiLight); }
  assert.deepEqual(seen, [30, 50, 100, 30]);
  const short = run(); short.key.greenKey(1); short.key.greenKey(0); assert.ok(!short.timers.some(Boolean));
  for (const o of [{ app: 'tv' }, { app: 'pc' }, { bindings: {} }, { settings: { greenHold: false } }]) { const x = run(o); x.hold(); assert.equal(x.settings.uiLight, undefined); }
  // The launchers do it themselves: only they know whether a title is open.
  const home = run({ app: 'home' }); home.hold(); assert.equal(home.settings.uiLight, undefined); assert.deepEqual(home.launched, ['home', { uiLight: true }]);
});
