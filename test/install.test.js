'use strict';

// Runs tv/install.sh, tv/apply-update.sh and tv/tvctl.sh against a fake TV: every folder of the TV is moved into a temp folder, and
// luna-send, curl, pgrep, tar and the slow Node checks are stand-ins there. Nothing outside the temp folder is read or written.
const assert = require('node:assert/strict');
const test = require('node:test');
const cp = require('node:child_process');
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const REPO = path.join(__dirname, '..');
const slashes = file => file.replace(/\\/g, '/');
const PACKAGES = ['com.aurora.cc', 'com.aurora.launcher', 'com.aurora.scarlet.player', 'com.aurora.tvplayer'];
const LAUNCHER = 'com.aurora.launcher', SCARLET = 'com.aurora.scarlet', HDMI = 'com.webos.app.hdmi3', PLAYER = 'com.aurora.tvplayer';

function fakeTv(t, { front = HDMI, below = '', running = [], fail = [], after = {}, settings = {}, scarlet = false } = {}) {
  const root = slashes(fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-install-')));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const at = (...parts) => path.posix.join(root, ...parts);
  const write = (file, text, mode) => { fs.mkdirSync(path.dirname(at(file)), { recursive: true }); fs.writeFileSync(at(file), text, { mode }); };
  // One pass, so a temp folder below /tmp is not moved a second time.
  const moved = file => fs.readFileSync(path.join(REPO, file), 'utf8')
    .replace(/\/media\/developer|\/var\/lib\/webosbrew|\/home\/root|\/proc\/mounts|\/tmp(?=\/)/g, dir => root + dir);
  for (const dir of ['fake', 'tmp', 'proc', 'home', 'var/lib/webosbrew', 'media/developer/aurora']) fs.mkdirSync(at(dir), { recursive: true });
  write('proc/mounts', '');
  write('fake/calls', '');
  write('fake/front', front);
  write('fake/below', below);
  write('fake/running', JSON.stringify({ returnValue: true, running: running.map(id => ({ id })) }));
  for (const id of fail) write('fake/fail-' + id, '');
  for (const id in after) write('fake/after-' + id, after[id]);
  write('media/developer/aurora/settings.json', JSON.stringify(settings, null, 2));
  write('media/developer/aurora/release.json', '{"version":"1.0.0"}\n');
  const APPS = '$FAKE/../media/developer/apps/usr/palm/applications';
  if (scarlet) write('media/developer/apps/usr/palm/applications/com.aurora.scarlet/appinfo.json', '{"version":"0.2.0"}');
  write('bin/luna-send', `#!/bin/sh
echo "luna $*" >> "$FAKE/calls"
ID=$(echo "$*" | sed -n 's/.*"\\(appId\\|id\\)":"\\([^"]*\\)".*/\\2/p')
case "$*" in
  *getForegroundAppInfo*) [ ! -e "$FAKE/silent" ] && echo '{"appId":"'"$(cat "$FAKE/front")"'","returnValue":true,"windowId":""}' ;;
  *applicationManager/running*) cat "$FAKE/running" ;;
  *killApp*) [ "$(cat "$FAKE/front")" != "$ID" ] || cp "$FAKE/below" "$FAKE/front" ;;
  *dev/install*)
    if [ -e "$FAKE/fail-$ID" ]; then echo '{"details":{"state":"install failed"}}'; exit 0; fi
    mkdir -p "${APPS}/$ID" && echo '{"version":"9.9.9"}' > "${APPS}/$ID/appinfo.json"
    [ ! -e "$FAKE/after-$ID" ] || cp "$FAKE/after-$ID" "$FAKE/front"
    echo '{"details":{"state":"installed"}}' ;;
esac
exit 0
`, 0o755);
  write('bin/curl', `#!/bin/sh
echo "curl $*" >> "$FAKE/calls"
[ ! -e "$FAKE/offline" ] || exit 7
case "$*" in
  */cmd/launcher*) printf %s "$HOME_ID" > "$FAKE/front" ;;
  */home*) echo '{"taken":false,"stockBlocked":true}' ;;
esac
exit 0
`, 0o755);
  // Node itself, except for the syntax checks and the two modules that would act on a TV.
  write('bin/node', `#!/bin/sh
case "$*" in
  --check*) exit 0 ;;
  *getForegroundAppInfo*) cat "$FAKE/front"; exit 0 ;;
  *privacy.js*block*) echo "0.0.0.0 ads.example"; exit 0 ;;
  *home.js*block-stock*) [ -f "$FAKE/no-launcher" ] && exit 1; exit 0 ;;
esac
exec "$REAL_NODE" "$@"
`, 0o755);
  write('bin/pgrep', '#!/bin/sh\nexit 1\n', 0o755);
  write('bin/sleep', '#!/bin/sh\nexit 0\n', 0o755);
  // A folder's mode cannot be set on every Windows drive.
  if (process.platform === 'win32') write('bin/mkdir', '#!/bin/sh\n[ "$1 $2" != "-p -m" ] || { shift 3; set -- -p "$@"; }\nexec /usr/bin/mkdir "$@"\n', 0o755);
  write('bin/tar', '#!/bin/sh\ncp -r "$FAKE/payload/." "$4/"\n', 0o755);      // tar -xzf <archive> -C <folder>
  const tv = {
    root, at, write, moved, read: file => fs.readFileSync(at(file), 'utf8'), has: file => fs.existsSync(at(file)),
    app: (id, file) => 'media/developer/apps/usr/palm/applications/' + id + '/' + file,
    run(script, args = [], env = {}) {
      const r = cp.spawnSync('sh', [at(script), ...args], { encoding: 'utf8', timeout: 120000, env: { ...process.env,
        PATH: path.join(root, 'bin') + path.delimiter + process.env.PATH, FAKE: at('fake'), REAL_NODE: slashes(process.execPath), HOME_ID: LAUNCHER, ...env } });
      const calls = tv.read('fake/calls').split('\n').filter(Boolean);
      return { status: r.status, out: r.stdout + r.stderr, calls, front: tv.read('fake/front'),
        killed: calls.filter(c => c.includes('killApp')).map(c => /"appId":"([^"]+)"/.exec(c)[1]),
        installed: calls.filter(c => c.includes('dev/install')).map(c => /"id":"([^"]+)"/.exec(c)[1]),
        launched: calls.filter(c => c.includes('applicationManager/launch')).map(c => JSON.parse(c.slice(c.indexOf('{')))),
        reopened: calls.some(c => c.includes('/cmd/launcher')) };
    }
  };
  return tv;
}
function installer(t, options) {
  const tv = fakeTv(t, options);
  fs.cpSync(path.join(REPO, 'tv'), tv.at('tmp/aurora-dl/tv'), { recursive: true });
  tv.write('tmp/aurora-dl/tv/release.json', '{"version":"9.9.9"}\n');
  tv.write('tmp/aurora-dl/tv/init.d/aurora', '#!/bin/sh\necho "init $*" >> "$FAKE/calls"\n');
  for (const id of PACKAGES) tv.write('tmp/aurora-dl/dist/' + id + '_9.9.9_all.ipk', id);
  tv.write('install.sh', tv.moved('tv/install.sh'));
  tv.install = env => tv.run('install.sh', [], env);
  return tv;
}
const restarted = r => r.calls.includes('init --deploy');

test('a complete install over an input ends well and leaves the input alone', t => {
  const tv = installer(t, { front: HDMI });
  tv.write('media/developer/aurora/apply-update.sh', 'the running update\n');
  fs.linkSync(tv.at('media/developer/aurora/apply-update.sh'), tv.at('running-update'));
  const r = tv.install();
  assert.equal(r.status, 0, r.out);
  assert.match(r.out, /Done\.\s*$/);
  assert.deepEqual(r.installed, PACKAGES);
  assert.ok(restarted(r));
  assert.equal(r.front, HDMI);
  assert.deepEqual([r.reopened, r.launched], [false, []]);
  assert.match(tv.read('media/developer/aurora/release.json'), /9\.9\.9/);
  assert.equal(tv.read('running-update'), 'the running update\n', 'the update that runs now keeps its own text');
  assert.match(tv.read('media/developer/aurora/apply-update.sh'), /update-verified/);
});

test('an LG Home that cannot be blocked is said at the end, and everything else is finished', t => {
  const tv = installer(t, { front: HDMI });
  tv.write('media/developer/aurora/home-independent', '');
  tv.write('fake/no-launcher', '');
  const r = tv.install();
  assert.equal(r.status, 1);
  assert.match(r.out, /Not finished: LG-Home\./);
  assert.deepEqual(r.installed, PACKAGES);
  assert.ok(restarted(r));
});

test('YouTube is kept for a first Scarlet and never installed by a deploy; Aurora does not come back once Scarlet took its place', t => {
  const YT = 'youtube.leanback.v4', ipk = 'tmp/aurora-dl/dist/first/' + YT + '_0.5.3_all.ipk';
  let tv = installer(t, { front: HDMI }); tv.write(ipk, YT); tv.write('media/developer/aurora/kits/' + YT + '_0.5.1_all.ipk', 'old');
  let r = tv.install();
  assert.equal(r.status, 0, r.out);
  assert.deepEqual(r.installed, PACKAGES);
  assert.deepEqual(fs.readdirSync(tv.at('media/developer/aurora/kits')).filter(n => n.startsWith(YT)), [YT + '_0.5.3_all.ipk']);
  tv = installer(t, { front: HDMI, scarlet: true });
  fs.rmSync(path.dirname(tv.at(tv.app(LAUNCHER, 'appinfo.json'))), { recursive: true, force: true });
  r = tv.install();
  assert.equal(r.status, 0, r.out);
  assert.deepEqual(r.installed, PACKAGES.filter(id => id !== LAUNCHER));
});

test('an app in front is skipped and never closed, and everything else is finished', t => {
  const tv = installer(t, { front: 'com.aurora.scarlet.player' });
  const r = tv.install();
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /Skipped com\.aurora\.scarlet\.player: it is on screen/);
  assert.match(r.out, /Not finished: com\.aurora\.scarlet\.player\. [^\n]*\s*$/, 'the error is the last thing said');
  assert.deepEqual(r.installed, PACKAGES.filter(id => id !== 'com.aurora.scarlet.player'), 'packages after the skipped one too');
  assert.ok(!r.killed.includes('com.aurora.scarlet.player'));
  assert.equal(r.front, 'com.aurora.scarlet.player');
  assert.equal(r.reopened, false);
  for (const id of [LAUNCHER, 'com.aurora.cc']) assert.match(tv.read(tv.app(id, 'app-local.js')), /auroraLocalKey = "[a-f0-9]{64}";\nwindow\.auroraVersion = "9\.9\.9"/);
  assert.ok(restarted(r));
  for (const dir of ['media/developer/aurora', 'var/lib/webosbrew/aurora-backend'])
    assert.match(tv.read(dir + '/release.json'), /1\.0\.0/, 'the updater offers this version again');
});

test('a failed package, and one that is broken now, do not stop the rest', t => {
  const tv = installer(t, { front: HDMI, fail: ['com.aurora.cc'] });
  tv.write(tv.app('com.aurora.cc', 'appinfo.json'), '{"version":');
  const r = tv.install();
  assert.equal(r.status, 1, r.out);
  assert.match(r.out, /install failed"?\}?[\s\S]*Skipped com\.aurora\.cc: its install failed/);
  assert.deepEqual(r.installed, PACKAGES);
  assert.ok(tv.has(tv.app(LAUNCHER, 'app-local.js')));
  assert.match(r.out, /No local key for com\.aurora\.cc/);
  assert.ok(restarted(r));
  assert.match(r.out, /Not finished: com\.aurora\.cc local-key\./);
});

test('Aurora in front is closed for its own package and opens again', t => {
  const r = installer(t, { front: LAUNCHER, below: HDMI }).install();
  assert.equal(r.status, 0, r.out);
  assert.equal(r.reopened, true);
  assert.equal(r.front, LAUNCHER);
  assert.deepEqual(r.installed, PACKAGES);
});

test('Aurora does not come back over what the viewer opened during the install', t => {
  const r = installer(t, { front: LAUNCHER, below: HDMI, after: { [PLAYER]: 'youtube.leanback.v4' } }).install();
  assert.equal(r.status, 0, r.out);
  assert.equal(r.reopened, false);
  assert.equal(r.front, 'youtube.leanback.v4');
});

test('a panel or screensaver over an input closes for the update, and the input stays', t => {
  const r = installer(t, { front: 'com.aurora.cc', below: HDMI }).install();
  assert.equal(r.status, 0, r.out);
  assert.equal(r.reopened, false);
  assert.equal(r.front, HDMI);
});

test('an app below a panel counts as on screen, one that does not run does not', t => {
  const tv = installer(t, { front: HDMI, after: { [LAUNCHER]: 'com.aurora.cc' }, running: [PLAYER] });
  const r = tv.install();
  assert.equal(r.status, 1, r.out);
  assert.deepEqual(r.installed, ['com.aurora.cc', LAUNCHER, 'com.aurora.scarlet.player']);
  assert.match(r.out, /Skipped com\.aurora\.tvplayer: it may be on screen/);
});

function updater(t, options, result = 0, then = '') {
  const tv = fakeTv(t, options);
  tv.write('media/developer/aurora/update-verified.tar.gz', 'archive');
  tv.write('fake/payload/tv/install.sh', 'echo "install $AURORA_SELF_UPDATE $(ls "$AURORA_INSTALL_SOURCE")" >> "$FAKE/calls"\n' + then + '\nexit ' + result + '\n');
  tv.write('apply-update.sh', tv.moved('tv/apply-update.sh'));
  tv.update = () => tv.run('apply-update.sh', [tv.at('media/developer/aurora/update-verified.tar.gz')]);
  return tv;
}
const nowFront = id => 'printf %s "' + id + '" > "$FAKE/front"';

test('after a self-update nothing opens over an input or another app', t => {
  for (const [front, then] of [[HDMI, ''], ['youtube.leanback.v4', nowFront('')], ['com.aurora.cc', nowFront(HDMI)], [LAUNCHER, nowFront(HDMI)], [SCARLET, nowFront('netflix')]]) {
    const tv = updater(t, { front, settings: { scarletHome: true }, scarlet: true }, 0, then), r = tv.update();
    assert.equal(r.status, 0, r.out);
    assert.ok(r.calls.includes('install 1 tv'), r.calls.join('\n'));
    assert.deepEqual(r.launched, [], front);
    assert.equal(tv.has('media/developer/aurora/update-verified.tar.gz'), false);
    assert.deepEqual(fs.readdirSync(tv.at('media/developer/aurora')).filter(name => name.startsWith('update-stage')), []);
  }
});

test('after a self-update an empty screen gets the launcher that was there: Scarlet while it is Home', t => {
  const home = (options, result) => { const r = updater(t, options, result, nowFront('')).update(); return [r.status, ...r.launched.map(l => l.id)]; };
  assert.deepEqual(home({ front: LAUNCHER }), [0, LAUNCHER]);
  assert.deepEqual(home({ front: SCARLET, settings: { scarletHome: true }, scarlet: true }), [0, SCARLET]);
  assert.deepEqual(home({ front: LAUNCHER, settings: { scarletHome: true }, scarlet: true }), [0, SCARLET]);
  assert.deepEqual(home({ front: LAUNCHER, settings: { scarletHome: true } }), [0, LAUNCHER], 'Scarlet is not installed');
  assert.deepEqual(home({ front: LAUNCHER }, 1), [1, LAUNCHER], 'an unfinished install is still an error, with a launcher on screen');
  assert.deepEqual(home({ front: LAUNCHER }, 0).length, 2);
});

test('a TV that does not say what is in front gets nothing opened', t => {
  const r = updater(t, { front: LAUNCHER }, 0, ': > "$FAKE/silent"').update();
  assert.deepEqual([r.status, r.launched], [0, []]);
});

function control(t, command, options) {
  const tv = fakeTv(t, options);
  tv.write('fake/offline', '');
  if (!options?.gone) tv.write(tv.app(LAUNCHER, 'appinfo.json'), '{}');
  tv.write('tvctl.sh', tv.moved('tv/tvctl.sh'));
  const r = tv.run('tvctl.sh', [command]);
  assert.equal(r.status, 0, r.out);
  assert.equal(r.launched.length, 1);
  return r.launched[0];
}
test('without the service the panels open in the overlay, never in a launcher that covers the app', t => {
  assert.deepEqual(control(t, 'recents'), { id: 'com.aurora.cc', params: { recents: true } });
  assert.deepEqual(control(t, 'control-center'), { id: 'com.aurora.cc', params: { controlCenter: true } });
  assert.deepEqual(control(t, 'inputs'), { id: 'com.aurora.cc', params: { inputs: true } });
});
test('without the service Home opens Scarlet while it is Home and installed, else Aurora', t => {
  assert.equal(control(t, 'launcher', { settings: { scarletHome: true, x: { y: 1 } }, scarlet: true }).id, SCARLET);
  assert.equal(control(t, 'launcher', { settings: { scarletHome: true } }).id, LAUNCHER);
  assert.equal(control(t, 'launcher', { settings: { scarletHome: false }, scarlet: true }).id, LAUNCHER);
  assert.deepEqual(control(t, 'launcher'), { id: LAUNCHER, keepAlive: true, params: { home: true } });
  // Aurora went with the first Scarlet: LG's Home is what is left when Scarlet is not there.
  assert.equal(control(t, 'launcher', { settings: { scarletHome: true }, gone: true }).id, 'com.webos.app.home');
});

test('the boot script can restore every module the install keeps a recovery copy of', () => {
  const list = (file, from) => { const s = fs.readFileSync(path.join(REPO, file), 'utf8'); return s.slice(s.indexOf(from)).match(/\bin ([^;]+); do/)[1].split(' '); };
  const kept = list('tv/install.sh', 'for file in aurorad.js').concat(list('tv/install.sh', 'for file in config.json tvctl.sh'));
  const restored = list('tv/init.d/aurora', 'for name in aurorad.js').concat(list('tv/init.d/aurora', 'for name in config.json'));
  assert.deepEqual(kept.filter(file => !restored.includes(file)), []);
  assert.deepEqual(restored.filter(file => !kept.includes(file)), [], 'and nothing it would wait for in vain');
});

test('the update archive holds the packages, Scarlet\'s kit and its panel, and nothing private', t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-package-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const write = (file, text = 'x') => { fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true }); fs.writeFileSync(path.join(root, file), text); };
  const sha = file => crypto.createHash('sha256').update(fs.readFileSync(path.join(root, file))).digest('hex');
  fs.cpSync(path.join(REPO, 'native'), path.join(root, 'native'), { recursive: true });
  write('app/appinfo.json', '{"version":"9.9.9"}');
  write('tv/install.sh'); write('tv/github-report-token', 'secret');
  const player = 'com.aurora.pcplayer_1.0.0_arm.ipk';
  write('built/pc-player/pkg/' + player); write('built/pc-player-source.tar.gz');
  write('built/pc-player-build.json', JSON.stringify({ source: 'afb4b4750bee51a1cc5d09d3bbf64498f33b3cea', ipk: player, sha256: sha('built/pc-player/pkg/' + player),
    patch: sha('native/prepare-pc-player.py'), playerPatch: sha('native/pc-player.patch') }));
  const ipks = PACKAGES.map(id => id + '_9.9.9_all.ipk');
  for (const name of ipks) write('dist/' + name);
  write('dist/private/settings.json', 'secret'); write('dist/com.aurora.watched_1.0.0_all.ipk');
  const run = () => cp.spawnSync(process.execPath, ['native/package-release.cjs', 'built'], { cwd: root, encoding: 'utf8' });
  const without = run();
  assert.notEqual(without.status, 0, 'a release without Scarlet would leave an old one beside the new service');
  assert.match(without.stderr, /no Scarlet kit, panel or service/);
  write('dist/service/scarletd'); write('dist/service/SERVICE-DEPENDENCIES.txt'); write('dist/service/notes.txt');
  write('dist/optional/com.aurora.scarlet_0.2.0_arm.ipk'); write('dist/optional/notes.txt'); write('dist/first/youtube.leanback.v4_0.5.3_all.ipk');
  for (const name of ['scarlet-panel', 'scarlet-images', 'OFL.txt']) write('dist/panel/' + name);
  const r = run();
  assert.equal(r.status, 0, r.stderr);
  const { file, sha256 } = JSON.parse(fs.readFileSync(path.join(root, 'dist/aurora-update.json'), 'utf8'));
  assert.equal(sha256, sha('dist/' + file));
  const listed = cp.spawnSync('tar', ['-tzf', file], { cwd: path.join(root, 'dist'), encoding: 'utf8' }).stdout.split(/\r?\n/).filter(name => name && !name.endsWith('/'));
  assert.deepEqual(listed.sort(), ['app/appinfo.json', 'tv/install.sh', ...ipks.map(name => 'dist/' + name), 'dist/' + player,
    'dist/optional/com.aurora.scarlet_0.2.0_arm.ipk', 'dist/first/youtube.leanback.v4_0.5.3_all.ipk', 'dist/panel/scarlet-panel', 'dist/panel/scarlet-images', 'dist/panel/OFL.txt',
    'dist/service/scarletd', 'dist/service/SERVICE-DEPENDENCIES.txt'].sort());
  // GitHub builds Scarlet without the PC player: then the one on the TV stays.
  const alone = cp.spawnSync(process.execPath, ['native/package-release.cjs'], { cwd: root, encoding: 'utf8' });
  assert.equal(alone.status, 0, alone.stderr);
});
test('right after power-on Scarlet takes the buttons itself; over anything else a panel waits for the service', t => {
  const press = (command, front, up = '20.31 60.00', online = false) => {
    const tv = fakeTv(t, { front, settings: { scarletHome: true }, scarlet: true });
    if (!online) tv.write('fake/offline', '');
    tv.write('tvctl.sh', tv.moved('tv/tvctl.sh'));
    tv.write('up', up + '\n');
    const r = tv.run('tvctl.sh', [command], { AURORA_UPTIME: tv.at('up'), AURORA_EARLY: tv.at('tmp/aurora-key') });
    return { status: r.status, launched: r.launched, key: tv.has('tmp/aurora-key') ? tv.read('tmp/aurora-key') : '', left: fs.readdirSync(tv.at('tmp')).filter(f => f.startsWith('aurora-key.') && f !== 'aurora-key.wait') };
  };
  for (const command of ['control-center', 'inputs', 'recents', 'tv-settings', 'launcher']) {
    assert.deepEqual(press(command, SCARLET), { status: 0, launched: [], key: command + ' 20.31\n', left: [] }, command);
  }
  assert.deepEqual(press('control-center', HDMI), { status: 0, launched: [], key: '', left: [] }, 'nothing of LG and nothing of Aurora opens');
  assert.equal(press('launcher', HDMI).launched[0].id, SCARLET, 'Home still opens Scarlet');
  // Later a service that does not answer is a fault, and the old way helps.
  assert.equal(press('control-center', SCARLET, '61.00 9.00').launched[0].id, 'com.aurora.cc');
  assert.deepEqual(press('control-center', SCARLET, '20.31 60.00', true), { status: 0, launched: [], key: '', left: [] }, 'the service is there already');
});
test('right after power-on a panel is asked for once, also when it takes longer than curl waits', async t => {
  const tv = fakeTv(t, { front: HDMI, settings: { scarletHome: true }, scarlet: true });
  tv.write('tvctl.sh', tv.moved('tv/tvctl.sh'));
  tv.write('up', '20.31 60.00\n');
  const env = { AURORA_UPTIME: tv.at('up'), AURORA_EARLY: tv.at('tmp/aurora-key') };
  const curl = body => tv.write('bin/curl', '#!/bin/sh\necho "curl $*" >> "$FAKE/calls"\n' + body, 0o755);
  // Nobody listens at first; then the service is there, and the panel does not come up in time.
  curl('case "$*" in */settings*) echo x >> "$FAKE/tries"; [ "$(wc -l < "$FAKE/tries")" -ge 4 ] && exit 0; exit 7 ;; esac\n[ -e "$FAKE/tries" ] && exit 28\nexit 7\n');
  assert.equal(tv.run('tvctl.sh', ['control-center'], env).status, 0);
  for (let i = 0; i < 200 && tv.has('tmp/aurora-key.wait'); i++) await new Promise(done => setTimeout(done, 50));
  assert.ok(!tv.has('tmp/aurora-key.wait'));
  assert.equal(tv.read('fake/calls').split('\n').filter(l => l.includes('/cmd/control-center')).length, 2, 'the press itself, and once when the service was there');
  // A service that is slow has the button: Scarlet does not get it a second time.
  curl('exit 28\n');
  tv.write('fake/front', SCARLET);
  tv.run('tvctl.sh', ['control-center'], env);
  assert.ok(!tv.has('tmp/aurora-key'));
  // BACK goes by the shortest way.
  tv.write('fake/calls', '');
  curl('exit 7\n');
  tv.run('tvctl.sh', ['back'], env);
  assert.deepEqual(tv.read('fake/calls').trim().split('\n').map(l => l.split(' ')[0]), ['curl', 'luna']);
});
