'use strict';

// Runs tv/init.d/aurora --inputhook against a fake TV: pidof, luna-send, /proc and the Homebrew paths live in a temp folder.
const assert = require('node:assert/strict');
const test = require('node:test');
const cp = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const SCRIPT = path.join(__dirname, '..', 'tv', 'init.d', 'aurora');
const SERVICE = 'org.webosbrew.inputhook.service';

function fakeTv({ installed = true, lginput2 = true, startWorks = true, loaded = false, bootScript = false, tooEarly = false } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-hook-'));
  process.on('exit', () => fs.rmSync(root, { recursive: true, force: true }));
  const bin = path.join(root, 'bin');
  fs.mkdirSync(bin);
  fs.mkdirSync(path.join(root, 'init.d'));
  if (installed) fs.mkdirSync(path.join(root, 'services', SERVICE), { recursive: true });
  if (lginput2) fs.writeFileSync(path.join(root, 'lginput2'), '');
  if (startWorks) fs.writeFileSync(path.join(root, 'start-works'), '');
  // Loaded before the input program: the service answers, and the hook goes in only after a new start of it.
  if (tooEarly) fs.writeFileSync(path.join(root, 'mark'), '');
  if (bootScript) fs.writeFileSync(path.join(root, 'init.d', 'inputhook'), '#!/bin/sh\n');
  if (loaded) {
    fs.mkdirSync(path.join(root, 'proc', '3961'), { recursive: true });
    fs.writeFileSync(path.join(root, 'proc', '3961', 'maps'), 'f6000000-f6100000 r-xp 00000000 b3:3a 12 /x/libinputhookpp.so\n');
  }
  fs.writeFileSync(path.join(bin, 'pidof'),
    '#!/bin/sh\n[ "$1" = lginput2 ] && [ -e "$FAKE/lginput2" ] && { echo 3961; exit 0; }\nexit 1\n', { mode: 0o755 });
  fs.writeFileSync(path.join(bin, 'luna-send'), [
    '#!/bin/sh',
    'for a; do case "$a" in luna://*) URI=$a ;; esac; done',
    'echo "$URI" >> "$FAKE/calls"',
    'case "$URI" in',
    '  */start)',
    '    if [ -e "$AURORA_HOOK_MARK" ]; then echo \'{"returnValue":true,"response":"Started."}\'',
    '    elif [ -e "$FAKE/start-works" ]; then',
    '      mkdir -p "$FAKE/proc/3961" && echo "f6000000-f6100000 r-xp 0 0 0 /x/libinputhookpp.so" > "$FAKE/proc/3961/maps"',
    '      echo \'{"returnValue":true,"response":"Started."}\'',
    '    else echo \'{"returnValue":false,"errorCode":-1,"errorText":"Service does not exist"}\'; fi ;;',
    '  */autostart) : > "$AURORA_HOOK_BOOT"; echo \'{"returnValue":true,"response":"Created autostart script."}\' ;;',
    'esac',
    ''
  ].join('\n'), { mode: 0o755 });
  fs.writeFileSync(path.join(bin, 'pkill'), '#!/bin/sh\necho "pkill $*" >> "$FAKE/calls"\n', { mode: 0o755 });
  return root;
}

function run(root) {
  const result = cp.spawnSync('sh', [SCRIPT, '--inputhook'], {
    encoding: 'utf8',
    timeout: 20000,
    env: Object.assign({}, process.env, {
      PATH: path.join(root, 'bin') + ':' + process.env.PATH,
      FAKE: root,
      AURORA_HOOK_SERVICES: path.join(root, 'services'),
      AURORA_HOOK_BOOT: path.join(root, 'init.d', 'inputhook'),
      AURORA_HOOK_PROC: path.join(root, 'proc'),
      AURORA_HB_FAILSAFE: path.join(root, 'failsafe'),
      AURORA_HOOK_MARK: path.join(root, 'mark'),
      AURORA_HOOK_POLL: '0'
    })
  });
  let calls = [];
  try { calls = fs.readFileSync(path.join(root, 'calls'), 'utf8').trim().split('\n').filter(Boolean); } catch (e) { /* none */ }
  return { status: result.status, out: result.stdout + result.stderr, calls };
}

test('starts a missing hook and restores the boot script lginputhook deleted', () => {
  const root = fakeTv();
  const r = run(root);
  assert.equal(r.status, 0, r.out);
  assert.deepEqual(r.calls, ['luna://' + SERVICE + '/start', 'luna://' + SERVICE + '/autostart']);
  assert.ok(fs.existsSync(path.join(root, 'init.d', 'inputhook')));
  assert.match(r.out, /Started the remote button hook/);
  assert.match(r.out, /Restored lginputhook's boot script/);
  assert.match(r.out, /The remote button hook is loaded/);
});

test('leaves a loaded hook and its boot script alone', () => {
  const r = run(fakeTv({ loaded: true, bootScript: true }));
  assert.equal(r.status, 0, r.out);
  assert.deepEqual(r.calls, []);
  assert.doesNotMatch(r.out, /Started|Restored/);
});

test('reports a hook that cannot be started and does not recreate its boot script', () => {
  const root = fakeTv({ startWorks: false });
  const r = run(root);
  assert.equal(r.status, 1, r.out);
  assert.equal(r.calls.length, 4);
  assert.ok(r.calls.every(call => call.endsWith('/start')));
  assert.ok(!fs.existsSync(path.join(root, 'init.d', 'inputhook')));
  assert.match(r.out, /hook is not loaded/);
});

test('waits for lginput2 before asking the service to inject', () => {
  const r = run(fakeTv({ lginput2: false }));
  assert.equal(r.status, 1, r.out);
  assert.deepEqual(r.calls, []);
});

test('does nothing when lginputhook is not installed', () => {
  const r = run(fakeTv({ installed: false }));
  assert.equal(r.status, 2, r.out);
  assert.deepEqual(r.calls, []);
  assert.match(r.out, /lginputhook is not installed/);
});

test('a hook that was asked for before the input program ran is put in by a new start of its service', () => {
  const r = run(fakeTv({ tooEarly: true, bootScript: true }));
  assert.equal(r.status, 0, r.out);
  const [kill, ...more] = r.calls.filter(c => c.startsWith('pkill -f '));
  assert.equal(more.length, 0);
  const hit = new RegExp(kill.slice(9)), at = '/media/developer/apps/usr/palm/services/' + SERVICE;
  assert.ok(hit.test(SERVICE) && hit.test('/usr/bin/node --expose_gc /usr/bin/bootstrap.js ' + at) && hit.test('/bin/sh /usr/bin/run-js-service -n ' + at));
  assert.ok(!hit.test('luna-send -n 1 luna://' + SERVICE + '/start {}') && !hit.test(at + '/inject 3961 ' + at + '/libinputhookpp.so'));
  assert.equal(r.calls.at(-1), 'luna://' + SERVICE + '/start');
});
