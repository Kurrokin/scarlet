'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const create = require('../tv/first-look'), scarlet = require('../tv/scarlet');
const all = JSON.parse(fs.readFileSync(path.join(__dirname, '../tv/dynamic-default.json'), 'utf8'));
const make = () => { const base = fs.mkdtempSync(path.join(os.tmpdir(), 'first-look-')); return { base, api: create({ base, log() {} }) }; };
test('a new TV starts with the whole Dynamic Default, and every value of it is one the service keeps', () => {
  const s = make().api.first();
  assert.equal(s.overallTheme, 'dynamic'); assert.equal(s.dynamicHeader, true);
  assert.deepEqual(s.scarletAnimePrefs.layout, all.look.scarletAnimePrefs.layout);
  const kept = JSON.parse(JSON.stringify(s)); scarlet.migrate(kept);
  for (const k of ['themes', 'layouts', 'wheel']) assert.deepEqual(kept[k], s[k], k);
  assert.ok(scarlet.THEMES.includes('dynamic'));
});
test('choosing the theme changes the look and leaves the viewer\'s other choices', () => {
  const look = make().api.look({ scarletTvPrefs: { host: 'example.org', layout: 'Netflix' }, idleSeconds: 60 });
  assert.equal(look.scarletTvPrefs.host, 'example.org'); assert.equal(look.scarletTvPrefs.layout, all.look.scarletTvPrefs.layout);
  assert.equal(look.idleSeconds, undefined); assert.equal(look.picturePresets, undefined);
});
test('the TV gets its settings once, and one it refuses does not stop the others', async () => {
  const { api } = make(), ids = [];
  assert.equal(await api.tv(async id => ids.push(id)), 0, 'not on a TV that had settings');
  api.first();
  const n = Object.keys(all.tv).length;
  assert.equal(await api.tv(async id => { ids.push(id); if (ids.length === 2) throw Error('no'); }), n - 1);
  assert.equal(ids.length, n);
  assert.equal(await api.tv(async id => ids.push(id)), 0);
  // One that answers nothing gets them at the next start.
  const deaf = make().api; deaf.first();
  assert.equal(await deaf.tv(async () => { throw Error('silent'); }), 0);
  assert.equal(await deaf.tv(async () => {}), n);
});
test('nothing personal is in it, and nothing that belongs to one TV', () => {
  const text = JSON.stringify(all);
  // "profiles" and "wifi" are names of a settings page and a tile.
  assert.ok(!/"(?:profiles|weather|activeProfile)":|ssid|token|password|\bpin\b|address|@|10\.0\.0\.|soundOutput|DeepColor|io\.github/i.test(text));
  const known = new Set(require('../tv/tv-settings').PAGES.flatMap(p => p.items.map(i => i.id)));
  for (const id of Object.keys(all.tv)) assert.ok(known.has(id), id);
});
