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
  assert.equal(s.buttons[0].does, 'Home');
  assert.doesNotMatch(JSON.stringify(s), /Aurora/, 'Scarlet shows these words too');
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

test('the owner\'s remote (2.5.5, codes from the button check): Prime Video 1038 and AD/SAP 994 are the TV\'s until mapped, Guide (LIST) is 362', t => {
  const base = tmp(t), file = path.join(base, 'hook', 'keybinds.json'), settings = {};
  fs.writeFileSync(path.join(base, 'keybinds-aurora.json'), JSON.stringify({ 1083: exec('screensaver') }));
  fs.mkdirSync(path.dirname(file));
  fs.writeFileSync(file, JSON.stringify({ 1083: exec('screensaver') }));
  const r = remote({ base, file, log: () => {}, settings, saveSettings: change => Object.assign(settings, change) });
  let s = r.status();
  const apps = s.buttons.find(b => b.code === '1038');
  assert.equal(apps.button, 'Prime Video');
  assert.equal(apps.action, 'tv');
  assert.equal(apps.on, null, 'Aurora\'s preset leaves Apps to the TV');
  assert.equal(s.buttons.find(b => b.code === '1083').button, 'Movies');
  assert.equal(s.buttons.find(b => b.code === '362').button, 'Guide (LIST)');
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

test('a report names neither the Wi-Fi network nor the Plex server, and no IPv6 address', async t => {
  const line = text => '2026-12-23T10:11:12.345Z [aurorad] ' + text;
  const private_ = ['Wi-Fi after switching on: connected to My Home, 5 GHz', 'server Attic Box (old) (home network)', 'server Attic Box (Plex relay)',
    'ssid=My Home', '{"ssid":"My Home","bssid":"02:00:5e:10:00:01"}', 'connect ECONNREFUSED 2001:db8::4a2:1:32400', 'LAN: fe80::1c2:3ff%wlan0: no answer',
    'listening for ::ffff:192.0.2.6', 'getaddrinfo ENOTFOUND 203-0-113-9.0123456789abcdef0123456789abcdef.plex.direct'];
  const text = reports.clean(private_.map(line).join('\n'));
  assert.doesNotMatch(text, /My Home|Attic|2001:|db8|fe80|ffff|192\.0\.2|02:00|203-0/);
  assert.match(text, /connected to <name>\n/);
  assert.match(text, /server <name> \(home network\)\n/);
  assert.match(text, /ECONNREFUSED <ip>:32400\n/);
  assert.equal(text.match(/2026-12-23T10:11:12\.345Z/g).length, private_.length, 'times stay');
  const plain = ['Plex server is at <ip> now', 'power: Active -> Suspend', 'front: com.webos.app.hdmi3 12:30:05', 'std::bad_alloc in foo::add', 'Wi-Fi after switching on: not connected'].join('\n');
  assert.equal(reports.clean(plain), plain);
  // The names as they are now are removed from any other line too.
  assert.equal(reports.clean('join of My Home (5G) failed; my home (5g)', ['My Home (5G)', undefined, '']), 'join of <name> failed; <name>');
  const base = tmp(t);
  const report = await reports({ base, log: () => {}, version: '1', foreground: () => '', memory: () => ({}), run: async () => '', names: () => ['Attic'] }).build('report', 'the Attic is slow');
  assert.match(report, /the <name> is slow/);
});

test('the Guide button switches the menus between 100 and 30 %, in front of anything, and GREEN held does nothing', async () => {
  const source = fs.readFileSync(path.join(__dirname, '../tv/aurorad.js'), 'utf8');
  assert.doesNotMatch(source, /greenKey|GREEN_CODE/);
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(__dirname, '../tv/keybinds.json'), 'utf8'))[362], exec('ui-light'));
  assert.match(source, /'ui-light': function \(\) \{ return stepUiLight\(\); \}/);
  const code = source.slice(source.indexOf('function stepUiLight()'), source.indexOf('// The log is watched (inotify:'));
  const run = (app, took) => {
    const h = { settings: {} };
    h.press = new Function('settings', 'saveSettings', 'launch', 'scarletPress', 'fgApp',
      "const uiLight = () => settings.uiLight || 100, CC_APP = 'cc', SCARLET = 's', PLAYER = 'player', actualForeground = fgApp, overlayVisible = false, nativePanel = null, youtube = null, log = () => {}, isLauncher = id => id === 'home', settingsResponse = () => settings;" +
      code + ';return stepUiLight;')(h.settings, c => Object.assign(h.settings, c), async (id, params) => { h.launched = [id, params]; }, async key => { h.pressed = key; return took; }, app);
    return h;
  };
  // Scarlet's web player: the setting changes here and the player reads it.
  const web = run('player');
  web.press();
  assert.deepEqual([web.settings.uiLight, web.launched], [30, ['player', { uiLight: true }]]);
  const h = run('youtube'), seen = [];
  for (let i = 0; i < 3; i++) { h.press(); seen.push(h.settings.uiLight); }
  assert.deepEqual(seen, [30, 100, 30]);
  // The launchers do it themselves; aurorad does when Scarlet does not answer.
  const home = run('home'); home.press(); assert.equal(home.settings.uiLight, undefined); assert.deepEqual(home.launched, ['home', { uiLight: true }]);
  const native = run('s', true); native.press(); await null; await null; assert.equal(native.pressed, 'uiLight'); assert.equal(native.settings.uiLight, undefined);
  const silent = run('s', false); silent.press(); await null; await null; assert.equal(silent.settings.uiLight, 30);
});

test('the ••• button opens TV settings in Scarlet\'s look, LG\'s without a panel, and Eco presses wait for each other', async () => {
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(__dirname, '../tv/keybinds.json'), 'utf8'))[994], exec('tv-settings'));
  const source = fs.readFileSync(path.join(__dirname, '../tv/aurorad.js'), 'utf8').replace(/\r/g, ''), vm = require('node:vm');
  const from = source.indexOf("  'tv-settings': async function"), code = source.slice(from, source.indexOf('\n  },', from) + 5);
  for (const [press, panel, wanted] of [[true, false, []], [false, true, []], [false, false, ['com.palm.app.settings']]]) {
    const opened = [], keys = [];
    const env = { settings: {}, scarletPress: async k => { keys.push(k); return press; }, routePanel: async () => panel, launch: async id => { opened.push(id); } };
    await vm.runInNewContext('({' + code + '})["tv-settings"]()', env);
    assert.deepEqual([opened, keys], [wanted, ['tvsettings']]);
  }
  const straight = [];
  await vm.runInNewContext('({' + code + '})["tv-settings"]()', { settings: { nativeTvSettings: false }, launch: async id => { straight.push(id); } });
  assert.deepEqual(straight, ['com.palm.app.settings'], 'Scarlet\'s own pages are switched off');
  // Three quick presses right after a start: each reads what the one before it set.
  const eco = source.slice(source.indexOf('let ecoQueue'), source.indexOf('// Both shortcuts use the same queue'));
  let mode = 'cinema';
  const set = [], env = { getPicturePreset: async () => ({ pictureMode: mode }), setPictureMode: async m => { await new Promise(setImmediate); mode = m; set.push(m); } };
  vm.runInNewContext(eco + 'this.press = toggleEco;', env);
  await Promise.all([env.press(), env.press(), env.press()]);
  assert.deepEqual(set, ['eco', 'cinema', 'eco']);
});

test('an update gives the ••• button TV settings once, and leaves what a viewer put on it', t => {
  const install = fs.readFileSync(path.join(__dirname, '../tv/install.sh'), 'utf8').replace(/\r/g, '');
  const at = install.indexOf('keybinds-before-dots.json" ]'), from = install.indexOf("<<'NODE'\n", at) + 8;
  const code = install.slice(from, install.indexOf('\nNODE\n', from));
  for (const [before, after] of [[{ 773: exec('launcher') }, exec('tv-settings')], [{ 773: exec('launcher'), 994: exec('eco') }, exec('eco')], [{ 5: { action: 'ignore' } }, undefined]]) {
    const base = tmp(t), file = path.join(base, 'keybinds.json').replace(/\\/g, '/'), script = path.join(base, 'step.js');
    fs.writeFileSync(file, JSON.stringify(before));
    fs.writeFileSync(script, code.replace("'/home/root/.config/lginputhook/keybinds.json'", JSON.stringify(file)));
    // As install.sh calls it: node - <preset> <base>.
    require('node:child_process').execFileSync(process.execPath, ['-e', 'process.argv.splice(1,0,"-");eval(require("fs").readFileSync(' + JSON.stringify(script) + ',"utf8"))', path.join(__dirname, '../tv/keybinds.json'), base]);
    assert.deepEqual(JSON.parse(fs.readFileSync(file, 'utf8'))[994], after);
  }
});
