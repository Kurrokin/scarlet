'use strict';
const test = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), vm = require('node:vm'), path = require('node:path'), os = require('node:os');
const lib = require('../tv/scarlet');
const { SCARLET, PLAYER } = lib;
const source = fs.readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const HDMI = 'com.webos.app.hdmi3';

test('PC, TV and Anime are one entry each, and only shown when wanted', () => {
  const settings = { scarletHome: true };
  const p = lib(() => settings);
  p.onPlay('anime'); p.onPage('plex');
  assert.equal(p.recentId('com.aurora.pcplayer'), 'menu:plex');
  assert.equal(p.recentId('com.aurora.tvplayer'), 'menu:tv');
  assert.equal(p.recentId(PLAYER), 'menu:anime');
  assert.equal(p.recentId(SCARLET), 'menu:plex');
  assert.equal(p.recentId('netflix'), 'netflix');
  const all = ['menu:plex', 'netflix', 'menu:anime', 'menu:tv', HDMI];
  assert.deepEqual(p.shown(all), ['netflix', HDMI]);
  settings.recentMenus = { anime: true, tv: false };
  assert.deepEqual(p.shown(all), ['netflix', 'menu:anime', HDMI]);
  // Aurora's own list has the apps, as before, whoever wrote the entry.
  settings.scarletHome = false;
  assert.deepEqual(p.shown(all), ['com.aurora.pcplayer', 'netflix', HDMI]);
  assert.equal(p.recentId('io.github.kurrokin.rewatched'), 'io.github.kurrokin.rewatched');
  const own = ['io.github.kurrokin.rewatched', 'com.aurora.pcplayer', 'menu:plex', 'io.github.kurrokin.reanime', 'netflix'];
  assert.deepEqual(p.shown(own), ['io.github.kurrokin.rewatched', 'com.aurora.pcplayer', 'io.github.kurrokin.reanime', 'netflix']);
  settings.scarletHome = true;
  assert.deepEqual(p.shown(own), ['menu:anime', 'netflix']);
  assert.deepEqual(p.names('com.aurora.pcplayer'), ['menu:plex', 'com.aurora.pcplayer']);
  assert.deepEqual(p.names('netflix'), ['netflix']);
  assert.deepEqual(p.apps('menu:anime').sort(), [PLAYER, 'io.github.kurrokin.reanime'].sort());
});

test('Home goes back to the submenu or the waiting title, only when wanted and only once left for something else', () => {
  const settings = { homeReturns: true };
  const p = lib(() => settings);
  const go = (a, b) => p.onFront(a, b, false);
  p.onPage('anime'); go('', SCARLET); go(SCARLET, HDMI);
  assert.equal(p.back(HDMI, []), SCARLET);
  // An episode that waits in the player.
  p.onPlay('anime'); go(HDMI, SCARLET); go(SCARLET, PLAYER); go(PLAYER, HDMI);
  assert.equal(p.back(HDMI, [PLAYER]), PLAYER);
  assert.equal(p.back(HDMI, []), SCARLET, 'the player was closed: its page');
  settings.homeReturns = false;
  assert.equal(p.back(HDMI, [PLAYER]), '');
  settings.homeReturns = true;
  // Pressed again there, Home is Home; and leaving from Home forgets the submenu.
  go(HDMI, PLAYER);
  assert.equal(p.back(PLAYER, [PLAYER]), '');
  p.onPage('home'); go(PLAYER, SCARLET); go(SCARLET, HDMI);
  assert.equal(p.back(HDMI, [PLAYER]), '');
  // The overlay is not another place.
  p.onPage('tv'); go(HDMI, SCARLET); p.onFront(SCARLET, 'com.aurora.cc', true);
  assert.equal(p.back('com.aurora.cc', []), '');
});

test('the old Blue Crimson switches become a theme and layouts, unknown values go', () => {
  const s = { scarletHome: true, crimson: { quick: true, tv: true, theme: true }, clockTemp: true, overallTheme: 'mylook', themes: { home: 'glass', tv: 'tempest', quick: 'nonsense', kitchen: 'glass' },
    layouts: { home: 'tempest', tv: 'tempest' }, homeInputs: { 'com.webos.app.hdmi4': true, x: true }, settingsRows: { appearance: ['A', 'A', 3], 'bad key!': [] }, clockWeather: 'maybe',
    wheel: { anime: { order: ['a', 'a', 5], hidden: ['b'] }, other: {} } };
  lib.migrate(s);
  assert.equal(s.crimson, undefined);
  assert.equal(s.overallTheme, 'crimson');
  assert.deepEqual(s.layouts, { home: 'tempest', quick: 'crimson' });
  assert.deepEqual(s.themes, { home: 'glass' });
  assert.deepEqual(s.homeInputs, { 'com.webos.app.hdmi4': true });
  assert.deepEqual(s.settingsRows, { appearance: ['A'] });
  assert.deepEqual(s.wheel, { anime: { order: ['a'], hidden: ['b'] } });
  assert.equal(s.clockWeather, undefined);
  // While Aurora is Home its own theme stays; Blue Crimson goes to Scarlet's parts.
  const a = { scarletHome: false, crimson: { theme: true }, overallTheme: 'glass', themes: { tv: 'midnight' } };
  lib.migrate(a);
  assert.equal(a.overallTheme, 'glass');
  assert.deepEqual(a.themes, { ...Object.fromEntries(lib.PARTS.map(k => [k, 'crimson'])), tv: 'midnight' });
  // Themes the catalogs and the picker had before; later runs leave the viewer's choice alone.
  const t = { scarletTvPrefs: { native: { theme: 'Liquid Glass' } }, scarletAnimePrefs: { theme: 'Midnight' }, inputPickerTheme: 'glass' };
  lib.migrate(t);
  assert.deepEqual(t.themes, { tv: 'glass', anime: 'midnight', picker: 'glass' });
  t.themes = {};
  lib.migrate(t);
  assert.deepEqual(t.themes, {});
});

test('the page that was left counts, also when the last question was older', () => {
  const places = lib(() => ({ scarletHome: true, homeReturns: true, recentMenus: { tv: true } }));
  const env = { places, SCARLET, PLAYER, CC_APP: 'com.aurora.cc', actualForeground: HDMI, recent: [], state: {}, saveState() {}, isHome: id => id === SCARLET, cfg: { launcherId: 'aurora' }, NOT_RECENT: [] };
  vm.runInNewContext(source.slice(source.indexOf('function noteRecent(app)'), source.indexOf('function removeRecent(ids)')), env);
  const list = () => JSON.parse(JSON.stringify(vm.runInNewContext('recent', env)));
  // The service still thought of Home when the input came in front.
  places.onPage('home'); places.onFront(SCARLET, HDMI, false); env.noteRecent(HDMI);
  assert.equal(places.back(HDMI, []), '');
  env.scarletLeft('tv');
  assert.deepEqual(list(), [HDMI, 'menu:tv']);
  assert.equal(places.back(HDMI, []), SCARLET);
  env.scarletLeft('home');
  assert.equal(places.back(HDMI, []), '');
  // Already back, or only a panel over it: nothing changes.
  env.actualForeground = SCARLET; env.scarletLeft('anime');
  assert.deepEqual(list(), [HDMI, 'menu:tv']);
});

test('Scarlet\'s player gets what Aurora\'s catalogs get while they play', () => {
  const env = { cfg: { launcherId: 'aurora' }, homeTaken: false, HOME_ID: 'home', PLAYER, actualForeground: PLAYER };
  vm.runInNewContext(source.slice(source.indexOf('function isLauncher(id)'), source.indexOf('function canAutoScreensave(')), env);
  assert.equal(env.catalogInFront(), true);
  env.actualForeground = 'aurora'; assert.equal(env.catalogInFront(), true);
  env.actualForeground = HDMI; assert.equal(env.catalogInFront(), false);
  assert.match(source, /wheel\(query,catalogInFront\)/, 'the settings wheel');
});

test('only Scarlet itself may change the TV without the launcher\'s key, and only while it is seen', () => {
  const env = { fs, path, crypto: require('node:crypto'), BASE: os.tmpdir(), SCARLET, actualForeground: SCARLET, nativePanel: null };
  vm.runInNewContext(source.slice(source.indexOf('const fromScarlet = '), source.indexOf('let tvIndex;')), env);
  assert.equal(env.authorizedApp({}, { headers: {} }), true);
  for (const headers of [{ origin: 'https://site.test' }, { origin: 'null' }, { 'sec-fetch-site': 'same-origin' }, { referer: 'https://site.test/' }])
    assert.equal(env.authorizedApp({}, { headers }), false, JSON.stringify(headers));
  env.actualForeground = HDMI;
  assert.equal(env.authorizedApp({}, { headers: {} }), false);
  env.nativePanel = { active: () => true };
  assert.equal(env.authorizedApp({}, { headers: {} }), true);
});

function idle(now) {
  const env = { performance: { now: () => now.t }, mediaIdle: require('../tv/idle'), resets: 0, resetIdle() { env.resets++; } };
  vm.runInNewContext(source.slice(source.indexOf('let mediaRuns = false;'), source.indexOf('/* Why the screensaver did not start')), env);
  return env;
}
test('the countdown starts when a preview ends, however late that is seen', () => {
  const now = { t: 1000 }, env = idle(Object.assign(now, {}));
  env.playedAt = -Infinity;
  const media = state => ({ returnValue: true, foregroundAppInfo: state ? [{ appId: 'youtube.leanback.v4', playState: state }] : [] });
  assert.equal(env.noteMedia(media('')), false, 'nothing played before');
  assert.equal(env.noteMedia(media('playing')), false);
  now.t = 14000;
  assert.equal(env.noteMedia(null), false, 'a failed read says nothing');
  assert.equal(env.noteMedia(media('loaded')), true, 'the preview ended: the wait starts now');
  assert.equal(env.resets, 1);
  assert.equal(env.noteMedia(media('loaded')), false, 'only once');
  assert.equal(env.resets, 1);
});

test('the Magic Remote\'s pointer counts as activity, the tremble of a hand does not', () => {
  const seen = [];
  const env = { process: { arch: 'arm' }, Buffer, keyDismissesScreensaver: () => true, noteActivity: (key, pointer) => seen.push(pointer ? 'pointer' : 'key'), performance: { now: () => env.t }, t: 0 };
  vm.runInNewContext(source.slice(source.indexOf('let lastPointer = -Infinity;'), source.indexOf('function resetIdle(')) +
    source.slice(source.indexOf('const EVSIZE ='), source.indexOf('/* Only nodes with a device behind them')), env);
  const event = (type, code, value) => { const b = Buffer.alloc(16); b.writeUInt16LE(type, 8); b.writeUInt16LE(code, 10); b.writeInt32LE(value, 12); return b; };
  const spot = { x: null, y: null, at: 0 };
  const point = (x, y) => { env.t += 20; env.onInputChunk(Buffer.concat([event(3, 0, x), event(3, 1, y), event(0, 0, 0)]), spot); };
  for (let i = 0; i < 200; i++) point(900 + i % 5, 500 - i % 7);
  assert.deepEqual(seen, []);
  for (let i = 0; i < 10; i++) point(900 + i * 8, 500);
  assert.ok(seen.length >= 1 && seen.every(k => k === 'pointer'), seen.join());
  // A hand that slowly sinks: two units a second for two minutes.
  seen.length = 0;
  for (let i = 0; i < 6000; i++) point(972 + i * 0.04 | 0, 500);
  assert.deepEqual(seen, []);
  env.onInputChunk(event(1, 28, 1), spot);
  assert.deepEqual(seen, ['key']);
});

test('positions survive a power-off, and a hosted episode reaches Continue watching', () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'scarlet-places-'));
  try {
    const file = require.resolve('../tv/catalog-list');
    const load = () => { delete require.cache[file]; return require(file); };
    let list = load();
    const card = { key: 'tv-9', title: { english: 'Show' }, format: 'Series', season: 1 };
    let state = list.update(base, 'tv', { revision: 0, items: [], recent: [{ ...card, n: 2, time: 30, durationSec: 1000 }], releases: [] });
    assert.ok(fs.existsSync(path.join(base, 'scarlet-shelves-tv.json')));
    list = load();
    assert.equal(list.update(base, 'tv').recent[0].time, 30);
    assert.equal(list.hosted(base, { key: 'tv-9', season: 1, n: 3, time: 700, duration: 1200 }), true);
    state = list.update(base, 'tv');
    assert.deepEqual([state.recent[0].n, state.recent[0].time, state.recent[0].durationSec], [3, 700, 1200]);
    assert.equal(list.hosted(base, { key: 'tv-1', time: 1, duration: 2 }), false);
    // Anime episodes are written the same way.
    const anime = { anime_id: 'some-show-ab12', title: { english: 'Some' }, format: 'TV' };
    let a = list.update(base, 'anime', { revision: 0, items: [], recent: [], releases: [] });
    a = list.update(base, 'anime', { revision: a.revision, previous: {}, progress: { ...anime, n: 4, time: 10, durationSec: 1400 } });
    assert.equal(a.recent[0].n, 4);
  } finally { fs.rmSync(base, { recursive: true, force: true }); }
});
