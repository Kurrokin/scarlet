'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const create = require('../tv/tv-settings-glass');

function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-glass-settings-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const appsDir = path.join(root, 'apps'), app = path.join(appsDir, 'com.palm.app.settings');
  fs.mkdirSync(app, { recursive: true });
  fs.writeFileSync(path.join(app, 'appinfo.json'), JSON.stringify({ id: 'com.palm.app.settings', type: 'web', main: 'index.html' }));
  fs.writeFileSync(path.join(app, 'index.html'), '<html><head><script src="x.js"></script></head></html>');
  fs.writeFileSync(path.join(app, 'index.en.html'), '<html><head><link href="main.css" rel="stylesheet"/><link rel="icon" href="i.css"></head></html>');
  fs.writeFileSync(path.join(app, 'main.css'), '.original{color:red}');
  const css = path.join(root, 'glass.css');
  fs.writeFileSync(css, '.sandstone-theme{--sand-focus-bg-color:#fff}');
  const mountsFile = path.join(root, 'mounts');
  fs.writeFileSync(mountsFile, 'rootfs / rootfs ro 0 0\n');
  const calls = [];
  const run = async (cmd, args) => {
    calls.push([cmd].concat(args));
    const lines = fs.readFileSync(mountsFile, 'utf8').split('\n').filter(Boolean);
    if (cmd === 'mount') lines.push('none ' + args[2] + ' squashfs ro 0 0');
    if (cmd === 'umount') return fs.writeFileSync(mountsFile, lines.filter(l => l.split(' ')[1] !== args[0]).join('\n') + '\n'), {};
    fs.writeFileSync(mountsFile, lines.join('\n') + '\n');
    return {};
  };
  const lunaCalls = [];
  let front = 'com.webos.app.hdmi3';
  const luna = async (uri, params) => {
    lunaCalls.push(uri.split('/').pop() + (params.id ? ':' + params.id : ''));
    return uri.endsWith('getForegroundAppInfo') ? { appId: front } : { returnValue: true };
  };
  const glass = create({ appsDir, stageDir: path.join(root, 'stage'), glassCss: css, mountsFile, run, luna });
  return { root, app, glass, calls, lunaCalls, setFront: id => { front = id; } };
}

test('Glass TV settings mounts a styled copy of the settings stylesheet and closes the app in the background', async t => {
  const f = fixture(t);
  assert.deepEqual(f.glass.stylesheets(f.app), [path.join(f.app, 'main.css')], 'only linked stylesheets inside the app');
  const result = await f.glass.apply();
  assert.deepEqual(result.styled, ['com.palm.app.settings']);
  const copy = path.join(f.root, 'stage', 'com.palm.app.settings', 'main.css');
  const text = fs.readFileSync(copy, 'utf8');
  assert.ok(text.startsWith('.original{color:red}'), 'the original rules stay first');
  assert.ok(text.includes('/* aurora-liquid-glass */') && text.includes('--sand-focus-bg-color'), 'the glass rules follow');
  assert.deepEqual(f.calls, [['mount', '--bind', copy, path.join(f.app, 'main.css')]]);
  assert.deepEqual(f.lunaCalls, ['getForegroundAppInfo', 'closeByAppId:com.palm.app.settings']);
  assert.deepEqual(f.glass.status(), [{ id: 'com.palm.app.settings', sheets: 1, glass: true }]);
  await f.glass.apply();
  assert.equal(f.calls.length, 1, 'an applied style is not mounted twice');
});

test('switching Glass TV settings off unmounts, and never closes the settings app while it is in front', async t => {
  const f = fixture(t);
  await f.glass.apply();
  f.setFront('com.palm.app.settings');
  f.lunaCalls.length = 0;
  const result = await f.glass.remove();
  assert.deepEqual(result.restored, ['com.palm.app.settings']);
  assert.deepEqual(f.calls.pop(), ['umount', path.join(f.app, 'main.css')]);
  assert.deepEqual(f.lunaCalls, ['getForegroundAppInfo'], 'the open settings screen is left alone');
  assert.deepEqual(f.glass.status(), [{ id: 'com.palm.app.settings', sheets: 1, glass: false }]);
});

test('a settings app that is not a web app is skipped', async t => {
  const f = fixture(t);
  fs.writeFileSync(path.join(f.app, 'appinfo.json'), JSON.stringify({ id: 'com.palm.app.settings', type: 'native', main: 'bin' }));
  const result = await f.glass.apply();
  assert.deepEqual(result, { ok: true, styled: [], skipped: ['com.palm.app.settings'] });
  assert.equal(f.calls.length, 0);
});

test('webOS 24 panels are found by the colour token they use, and high-contrast variants keep their colours', t => {
  const f = fixture(t);
  const css = ':root{--semantic-color-background-overlay-default:#393a40}' +
    '.B6f.neutral{background-color:color(from var(--semantic-color-background-overlay-default) srgb r g b/.9)}' +
    '.enact-a11y-high-contrast .B6f.neutral.highContrast{background-color:var(--semantic-color-background-overlay-default)}' +
    '.eXi.neutral .Ys4,.eXi.neutral .izk:before{background-color:var(--semantic-color-background-overlay-default);box-shadow:none}' +
    '@media (min-width:1px){.Full{background:var(--semantic-color-background-full-default)}}' +
    '.Text{color:var(--semantic-color-background-overlay-default)}' +
    '.Panel{border-radius:1rem;height:100%;max-width:100%}.Panel.neutral{background-color:var(--semantic-color-background-overlay-default)}';
  const text = f.glass.derived(css);
  assert.match(text, /\.B6f\.neutral,\n\.eXi\.neutral \.Ys4,\n\.eXi\.neutral \.izk:before \{\n  background-color: transparent !important;\n  background-image: var\(--aurora-glass\)/);
  assert.match(text, /\.Full \{\n  background-color: transparent !important;\n  background-image: var\(--aurora-glass-full\)/);
  assert.doesNotMatch(text, /highContrast|\.Text|:root/);
  assert.doesNotMatch(text, /\.Panel/, 'a full-height container is left as LG paints it');
});

test('an older mounted Aurora style is replaced by the current one', async t => {
  const f = fixture(t);
  await f.glass.apply();
  const copy = path.join(f.root, 'stage', 'com.palm.app.settings', 'main.css');
  fs.writeFileSync(copy, '.original{color:red}\n/* aurora-liquid-glass */\n.old{}');
  f.calls.length = 0;
  const result = await f.glass.apply();
  assert.deepEqual(result.styled, ['com.palm.app.settings']);
  assert.deepEqual(f.calls.map(c => c[0]), ['umount', 'mount']);
  assert.ok(fs.readFileSync(copy, 'utf8').includes('--sand-focus-bg-color'));
});

test('the Liquid Glass tint colours the TV settings glass and a new tint replaces the mounted copy', async t => {
  const f = fixture(t);
  assert.equal(create.tintRule({ color: 'none' }), '');
  assert.equal(create.tintRule({ color: 'unknown' }), '');
  const rule = create.tintRule({ color: 'blue', strength: 'strong' });
  assert.match(rule, /--aurora-glass: linear-gradient\(rgba\(64, 128, 255, 0\.34\), rgba\(64, 128, 255, 0\.34\)\), linear-gradient\(155deg/);
  assert.match(create.tintRule({ color: 'teal' }), /rgba\(40, 200, 210, 0\.22\)/, 'medium when no strength is saved');
  let tint = { color: 'none' };
  const glass = create({ appsDir: path.dirname(f.app), stageDir: path.join(f.root, 'stage'), glassCss: path.join(f.root, 'glass.css'),
    mountsFile: path.join(f.root, 'mounts'), run: async (cmd, args) => {
      const file = path.join(f.root, 'mounts'), lines = fs.readFileSync(file, 'utf8').split('\n').filter(Boolean);
      if (cmd === 'mount') lines.push('none ' + args[2] + ' squashfs ro 0 0');
      fs.writeFileSync(file, (cmd === 'umount' ? lines.filter(l => l.split(' ')[1] !== args[0]) : lines).join('\n') + '\n');
      return {};
    }, tint: () => tint });
  await glass.apply();
  const copy = path.join(f.root, 'stage', 'com.palm.app.settings', 'main.css');
  assert.doesNotMatch(fs.readFileSync(copy, 'utf8'), /rgba\(255, 95, 170/);
  tint = { color: 'pink', strength: 'light' };
  await glass.apply();
  assert.match(fs.readFileSync(copy, 'utf8'), /rgba\(255, 95, 170, 0\.12\)/);
});
