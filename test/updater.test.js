'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const create = require('../tv/updater');

function fixture(t, overrides = {}) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-update-test-'));
  t.after(() => fs.rmSync(base, { recursive: true, force: true }));
  if (!overrides.public) fs.writeFileSync(path.join(base, 'github-update-token'), 'test-read-access', { mode: 0o600 });
  const bytes = Buffer.from('test-update-payload');
  const manifest = { version: '2.2.0', file: 'aurora-update-2.2.0.tar.gz', size: bytes.length,
    sha256: crypto.createHash('sha256').update(bytes).digest('hex'), ...overrides.manifest };
  const calls = [], commands = [];
  const update = create({ base, version: '2.1.1', startWorker: () => 123456789,
    fetchRelease: async (url, options) => {
      calls.push({ url, options });
      if (url.endsWith('/latest')) return Response.json({ tag_name: 'v2.2.0', assets: [
        { id: 1, name: 'aurora-update.json' }, { id: 2, name: manifest.file, size: bytes.length }] });
      if (url.endsWith('/assets/1')) return Response.json(manifest);
      if (url.endsWith('/assets/2')) return new Response(null, { status: 302,
        headers: { Location: overrides.redirect || 'https://release-assets.githubusercontent.com/example/update' } });
      assert.equal(options.headers.Authorization, undefined, 'private token stays on GitHub API');
      return new Response(bytes);
    },
    run: async (command, args) => {
      commands.push([command, args]);
      if (args[0] === '-tzf') return overrides.paths || 'app/\napp/appinfo.json\ntv/install.sh\ndist/launcher.ipk\n';
      if (args[0] === '-tvzf') return overrides.types || 'drwxr-xr-x root app/\n-rw-r--r-- root app/appinfo.json\n';
      return '';
    }
  });
  return { update, base, commands, calls };
}

test('private update verifies asset checksum and never sends credentials to release CDN', async t => {
  const f = fixture(t);
  assert.equal((await f.update.check()).available, true);
  await f.update.install();
  assert.equal(f.update.status().phase, 'complete');
  assert.ok(f.calls.filter(call => call.url.startsWith('https://api.github.com/')).every(call =>
    call.options.headers.Authorization === 'Bearer test-read-access'));
  assert.equal(f.commands.filter(([command]) => command === '/bin/sh').length, 1);
});

test('rejects corrupt updates, archive traversal and symlinks before installation', async t => {
  for (const overrides of [{ manifest: { sha256: 'a'.repeat(64) } },
    { paths: 'app/../../outside\n' }, { types: 'lrwxrwxrwx root app/link -> /etc\n' },
    { redirect: 'https://api.github.com/repos/other/repo/releases/assets/8' }]) {
    const f = fixture(t, overrides);
    await assert.rejects(f.update.install());
    assert.equal(f.update.status().phase, 'error');
    assert.equal(f.commands.filter(([command]) => command === '/bin/sh').length, 0);
  }
});

test('release version ordering handles multi-digit parts and rejects invalid versions', () => {
  assert.equal(create.compare('2.10.0', '2.9.9'), 1);
  assert.equal(create.compare('2.2.0', '2.2.0'), 0);
  assert.equal(create.compare('2.1.1', '2.2.0'), -1);
  assert.throws(() => create.compare('v2.2.0', '2.2.0'));
});

test('the public repository updates without a token and sends no Authorization at all', async t => {
  const f = fixture(t, { public: true });
  assert.equal(f.update.status().configured, true);
  assert.equal((await f.update.check()).available, true);
  await f.update.install();
  assert.equal(f.update.status().phase, 'complete');
  assert.ok(f.calls.every(call => call.options.headers.Authorization === undefined));
});
