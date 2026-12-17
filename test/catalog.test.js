'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = file => fs.readFileSync(require.resolve('../app/' + file), 'utf8');

test('app choices dispatch independently and integrated modes load no external app', async () => {
  const launches = [], catalogs = [], cfg = {};
  const globals = { window: { Aurora: { cfg, openCatalog: name => catalogs.push(name) } },
    S: {}, actionId: 0, topLayer: () => null, loadAsset: async file => assert.equal(file, 'catalog.js'),
    tryLaunch: async id => { launches.push(id); return true; } };
  const js = source('main.js');
  vm.runInNewContext(js.slice(js.indexOf('function openCatalog('), js.indexOf('function openTv(')), globals);
  for (const name of ['tv', 'anime']) await globals.openCatalog(name);
  cfg.animeTab = 'app';
  await globals.openCatalog('tv');
  await globals.openCatalog('anime');
  cfg.tvTab = 'app';
  await globals.openCatalog('tv');
  assert.deepEqual(catalogs, ['tv', 'anime', 'tv']);
  assert.deepEqual(launches, ['io.github.kurrokin.reanime', 'io.github.kurrokin.rewatched']);
});

test('the catalog bridge selects a bundled reader and releases its layer on Back', async () => {
  for (const kind of ['tv', 'anime']) {
    let layer, frame, popped, disconnected;
    const A = { S: {}, pushLayer(l) { layer = l; }, popLayer(l) { popped = l; l.onClose(); },
      topLayer: () => layer, api: async route => ({ result: route }) };
    const document = { createElement: () => ({ appendChild(f) { frame = f; } }) };
    vm.runInNewContext(source('catalog.js'), { window: { Aurora: A }, document, clearInterval,
      MutationObserver: class { disconnect() { disconnected = true; } } });
    A.openCatalog(kind);
    assert.ok(frame.srcdoc.includes('catalog/' + kind + '.js'));
    assert.equal(await frame.catalog.read({ kind: 'home' }), '/catalog/' + kind);
    assert.equal(layer.onBack(), false);
    frame.catalog.close();
    assert.equal(popped, layer);
    assert.ok(disconnected);
    assert.equal(frame.catalog, null);
  }
});

test('integrated menus have separate libraries and no standalone service dependencies', () => {
  for (const kind of ['tv', 'anime']) {
    const js = source('catalog/' + kind + '.js');
    assert.ok(js.includes('aurora.' + kind + '.'));
    assert.doesNotMatch(js, /luna:\/\/|window\.close\(|location\.assign|['"]More['"]/);
    assert.match(js, /Aurora Liquid Glass/);
  }
});
