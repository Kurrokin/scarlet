'use strict';
// tv/init.d/aurora --supervise: which service runs, and what happens when one ends. Both are small scripts in a temporary folder.
const assert = require('node:assert/strict');
const test = require('node:test');
const cp = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const SCRIPT = path.join(__dirname, '..', 'tv', 'init.d', 'aurora');

/* The loop ends after so many starts: the last service it starts ends the shell that started it. */
function run({ home = true, scarletd = 'exit 0', starts = 1, there = true, failed = false }) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-supervise-'));
  try {
    const base = path.join(root, 'base'), bin = path.join(root, 'bin');
    fs.mkdirSync(base); fs.mkdirSync(bin);
    const count = 'echo "$NAME $*" >> "$FAKE/starts"; [ "$(wc -l < "$FAKE/starts")" -ge ' + starts + ' ] && kill -KILL $PPID; ';
    if (there) fs.writeFileSync(path.join(base, 'scarletd'), '#!/bin/sh\nNAME=scarletd; ' + count + scarletd + '\n', { mode: 0o755 });
    fs.writeFileSync(path.join(bin, 'node'), '#!/bin/sh\nshift; NAME=aurorad; ' + count + 'exit 0\n', { mode: 0o755 });
    fs.writeFileSync(path.join(bin, 'sleep'), '#!/bin/sh\nexit 0\n', { mode: 0o755 });
    fs.writeFileSync(path.join(base, 'settings.json'), JSON.stringify({ a: 1, scarletHome: home }, null, 2));
    // Everything the loop asks for before it starts Aurora's service.
    const names = fs.readFileSync(SCRIPT, 'utf8').match(/for name in (aurorad\.js [^;]+); do/)[1].split(' ');
    for (const name of names) fs.writeFileSync(path.join(base, name), 'x');
    const slash = p => p.replace(/\\/g, '/').replace(/^([A-Za-z]):/, (_, d) => '/' + d.toLowerCase());
    if (failed) fs.writeFileSync(path.join(root, 'failed'), '');
    const r = cp.spawnSync('sh', [slash(SCRIPT), '--supervise', '--boot'], { encoding: 'utf8', timeout: 20000,
      env: { ...process.env, PATH: bin + path.delimiter + process.env.PATH, FAKE: slash(root), AURORA_BASE: slash(base), AURORA_SCARLETD_FAILED: slash(path.join(root, 'failed')) } });
    if (!fs.existsSync(path.join(root, 'starts'))) throw Error('nothing started: ' + r.status + ' ' + r.signal + ' ' + r.stdout + r.stderr);
    return { starts: fs.readFileSync(path.join(root, 'starts'), 'utf8').trim().split('\n'), failed: fs.existsSync(path.join(root, 'failed')), out: r.stdout + r.stderr };
  } finally { fs.rmSync(root, { recursive: true, force: true }); }
}
test('while Scarlet is Home its own service runs, told once that the TV just started', () => {
  assert.deepEqual(run({ starts: 2 }).starts, ['scarletd run --boot', 'scarletd run --recover']);
});
test('while Aurora is Home, or without scarletd, Aurora\'s service runs', () => {
  assert.deepEqual(run({ home: false }).starts, ['aurorad --boot']);
  assert.deepEqual(run({ there: false }).starts, ['aurorad --boot']);
  assert.deepEqual(run({ failed: true }).starts, ['aurorad --boot']);
});
test('three short lives of scarletd in a row, and Aurora\'s service answers the remote', () => {
  const r = run({ starts: 4, scarletd: 'exit 1' });
  assert.deepEqual(r.starts, ['scarletd run --boot', 'scarletd run --recover', 'scarletd run --recover', 'aurorad --recover']);
  assert.ok(r.failed && /three times/.test(r.out));
});
test('a handover is no failure', () => {
  const r = run({ starts: 5, scarletd: 'exit 75' });
  assert.ok(r.starts.every(s => s.startsWith('scarletd')) && !r.failed);
});
