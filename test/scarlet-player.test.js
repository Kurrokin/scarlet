'use strict';
const test = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), vm = require('node:vm');
const source = fs.readFileSync(require.resolve('../scarlet/player/host.js'), 'utf8');

/* Scarlet's web player without a browser: only what it asks the service and what it keeps itself. */
function player(service, kept = {}, hidden = false, speed = 1) {
  const calls = [], listeners = {}, frames = [];
  const window = { PalmSystem: { launchParams: '{}', activate() {} } };
  const env = { window, PalmSystem: window.PalmSystem, URLSearchParams, AbortController, setTimeout: (f, ms) => setTimeout(f, ms / speed), clearTimeout, setInterval: () => 0, clearInterval() {}, console,
    localStorage: { getItem: k => k in kept ? kept[k] : null, setItem: (k, v) => { kept[k] = String(v); } },
    document: { hidden, addEventListener: (k, f) => { (listeners[k] ??= []).push(f); }, body: { appendChild: f => frames.push(f) },
      createElement: () => ({ contentWindow: { focus() {} }, contentDocument: null, remove() {} }) },
    fetch: async (url, o) => {
      const path = url.replace('http://127.0.0.1:7777', ''), body = o.body && JSON.parse(o.body);
      calls.push([path, body]);
      const answer = await service(path, body);
      if (!answer) return { ok: false, status: 503 };
      return { ok: true, json: async () => JSON.parse(JSON.stringify(answer)) };
    } };
  vm.runInNewContext(source, env);
  return { env, see: () => { env.document.hidden = false; listeners.visibilitychange.forEach(f => f()); }, hide: () => { env.document.hidden = true; listeners.visibilitychange.forEach(f => f()); }, show: p => window.scarletPlayer.show(p), key: code => listeners.keydown.forEach(f => f({ keyCode: code, preventDefault() {} })), calls, frames, kept };
}
const plain = v => JSON.parse(JSON.stringify(v));
const wait = ms => new Promise(r => setTimeout(r, ms));
const recent = (id, n, time) => ({ anime_id: id, n, time, durationSec: 1400 });

test('a wrong start goes back to Scarlet and writes no old position over a newer one', async () => {
  const p = player(() => ({ returnValue: true, revision: 3, items: [], recent: [recent('show-a', 5, 900)] }), { 'aurora.anime.recent': JSON.stringify([recent('show-a', 4, 10)]) });
  p.show({ catalog: 'anime', initialId: '../x' });
  await wait(30);
  assert.deepEqual(p.calls.map(c => c[0]), ['/launch']);
  assert.equal(p.calls[0][1].id, 'com.aurora.scarlet');
  assert.equal(p.calls[0][1].leaving, true, 'the service looks what is in front first');
});

test('the title that played goes back with its position, everything else stays as the service has it', async () => {
  const list = { revision: 7, ready: true, items: [{ anime_id: 'mine' }], ratings: { a: 9 }, watchedTitles: {}, releases: [{ anime_id: 'new' }], recent: [recent('show-b', 1, 5), { ...recent('show-a', 5, 900), title: { english: 'A' } }] };
  const p = player((path, body) => path === '/settings' ? { scarletAnimePrefs: { theme: 'Midnight' }, wheel: { anime: { order: ['x'], hidden: [] } } } : path === '/launch' ? { returnValue: true } : list);
  p.show({ catalog: 'anime', initialId: 'show-a', episode: 6 });
  await wait(30);
  assert.equal(p.frames.length, 1);
  assert.deepEqual(plain(p.frames[0].catalog.initial), { id: 'show-a', ep: 6, play: true });
  assert.deepEqual(JSON.parse(p.kept['aurora.anime.wheelLayout']), { order: ['x'], hidden: [] });
  assert.equal(JSON.parse(p.kept['aurora.anime.preferences']).theme, 'Midnight');
  // What the shared player does while an episode runs.
  p.kept['aurora.anime.recent'] = JSON.stringify([recent('show-a', 6, 300), recent('show-b', 1, 5)]);
  p.key(461);
  await wait(60);
  const sent = p.calls.find(c => c[0] === '/catalog-list/anime' && c[1])[1];
  assert.deepEqual(sent, { revision: 7, previous: { n: 5, time: 900 }, progress: { ...recent('show-a', 6, 300), title: { english: 'A' } } }, 'nothing of the list itself');
  assert.equal(p.calls.at(-1)[0], '/launch', 'the position first, then Scarlet');
});

test('what was changed in Scarlet survives an episode in the player, and reaches Aurora', async () => {
  const lists = require('../tv/catalog-list'), os = require('node:os'), path = require('node:path');
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'scarlet-player-'));
  try {
    // A TV that never had Aurora's page open: the list is Scarlet's own.
    let list = lists.update(base, 'anime', undefined, true);
    assert.equal(list.ready, true);
    const card = id => ({ anime_id: id, title: { english: id }, format: 'TV' });
    list = lists.update(base, 'anime', { revision: list.revision, add: true, item: card('added-in-scarlet') }, true);
    let busy = true;
    const p = player((path, body) => {
      if (path === '/settings') return {};
      if (path === '/launch') return { returnValue: true };
      // Something else changes the list between reading and writing: the first write is refused.
      if (body && busy) { busy = false; const now = lists.update(base, 'anime', undefined, true); lists.update(base, 'anime', { revision: now.revision, mark: { field: 'ratings', id: 'show-a', value: 8 } }, true); }
      try { return lists.update(base, 'anime', body, true); } catch (e) { return null; }
    });
    p.show({ catalog: 'anime', initialId: 'show-a', episode: 2 });
    await wait(30);
    p.kept['aurora.anime.recent'] = JSON.stringify([{ ...card('show-a'), n: 2, time: 77, durationSec: 1400 }]);
    p.key(461);
    await wait(80);
    list = lists.update(base, 'anime', undefined, true);
    assert.deepEqual([list.items.map(x => x.anime_id), list.recent.map(x => [x.anime_id, x.n, x.time]), list.ratings], [['added-in-scarlet'], [['show-a', 2, 77]], { 'show-a': 8 }]);
    assert.deepEqual(list.edits.map(e => e.add ? 'add' : e.mark ? 'mark' : 'progress'), ['add', 'mark', 'progress'], 'Aurora still hears of all three');
  } finally { fs.rmSync(base, { recursive: true, force: true }); }
});

test('the empty player in front goes on to Scarlet by itself, and BACK does too', async () => {
  let opens = false;
  const p = player(path => path === '/launch' ? { returnValue: opens } : { returnValue: true, recent: [] }, {}, true, 20);
  // It comes in front because the app over it ended.
  p.see();
  await wait(15);
  assert.deepEqual(p.calls, [], 'a title may still come');
  p.key(461);
  await wait(15);
  assert.deepEqual(p.calls.map(c => c[0]), ['/launch']);
  await wait(900);
  const tries = p.calls.length;
  assert.ok(tries >= 3 && tries <= 5, 'again when Scarlet did not open, but not for ever: ' + tries);
  await wait(300);
  assert.equal(p.calls.length, tries);
  // Out of sight nothing is opened.
  const q = player(() => ({ returnValue: true, recent: [] }), {}, true, 20);
  await wait(200);
  assert.deepEqual(q.calls, []);
});

test('an episode that goes on in the TV player leaves it the time to start', async () => {
  const p = player(path => path === '/launch' ? { returnValue: true } : { returnValue: true, recent: [] }, {}, false, 20);
  p.show({ catalog: 'tv', initialId: 'tv-5', episode: 1, season: 1 });
  await wait(20);
  assert.equal(await p.frames[0].catalog.playTitle('/tv/5'), true);
  p.frames[0].catalog.played();
  await wait(400);
  assert.deepEqual(p.calls.filter(c => c[0] === '/launch').map(c => c[1].id), ['com.aurora.tvplayer'], '8 s: nothing over the player that starts');
  await wait(300);
  assert.equal(p.calls.at(-1)[1].id, 'com.aurora.scarlet', 'it never came');
});

test('a service that does not answer never keeps the viewer in an empty player', async () => {
  const p = player(path => path === '/launch' ? { returnValue: true } : null);
  p.show({ catalog: 'tv', initialId: 'tv-5', episode: 1, season: 2 });
  await wait(30);
  assert.deepEqual(plain(p.frames[0].catalog.initial), { id: 'tv-5', ep: 1, play: true, season: 2 });
  p.key(461);
  await wait(60);
  assert.equal(p.calls.at(-1)[0], '/launch');
});

/* What the shared TV player writes when it hands a title over: its own code, on the list this page holds. */
const handOver = (kept, a, n) => {
  const js = fs.readFileSync(require.resolve('../app/catalog/tv.js'), 'utf8'), cut = name => js.slice(js.indexOf('function ' + name + '('), js.indexOf('\n', js.indexOf('function ' + name + '(')) + 1);
  const env = { historyList: JSON.parse(kept['aurora.tv.recent'] || '[]'), save: (k, v) => { kept['aurora.tv.' + k] = JSON.stringify(v); } };
  const from = js.indexOf('function rememberOpening(');
  vm.runInNewContext(cut('compactTitle') + js.slice(from, js.indexOf('\n}', from) + 2), env);
  env.rememberOpening(a, n);
};
test('a title that goes on in the TV player is listed: a new episode from the start, the same one where it was', async () => {
  const lists = require('../tv/catalog-list'), os = require('node:os'), path = require('node:path');
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'scarlet-hosted-'));
  try {
    const title = (key, season) => ({ key, season, title: { english: key }, format: key.startsWith('tv') ? 'Series' : 'Movie' });
    const at = key => { const x = lists.update(base, 'tv', undefined, true).recent.find(v => v.key === key); return x && [x.season, x.n, x.time, x.durationSec]; };
    const open = async (a, n) => {
      const p = player((path, body) => path === '/settings' ? {} : path === '/launch' ? { returnValue: true } : lists.update(base, 'tv', body, true));
      p.show({ catalog: 'tv', initialId: a.key, episode: n, season: a.season });
      await wait(40);
      handOver(p.kept, a, n);
      p.frames[0].catalog.played();
      await wait(40);
      return at(a.key);
    };
    assert.deepEqual(await open(title('tv-5', 1), 3), [1, 3, 0, 0], 'not in the list before');
    assert.equal(lists.hosted(base, { key: 'tv-5', season: 1, n: 3, time: 700, duration: 1400 }, true), true, 'where the TV player left it');
    assert.deepEqual(await open(title('tv-5', 1), 3), [1, 3, 700, 1400], 'the same episode');
    assert.deepEqual(await open(title('tv-5', 1), 4), [1, 4, 0, 0], 'another episode');
    lists.hosted(base, { key: 'tv-5', season: 1, n: 4, time: 700, duration: 1400 }, true);
    assert.deepEqual(await open(title('tv-5', 2), 4), [2, 4, 0, 0], 'the same number in another season');
    // A film that was written without its season.
    const { revision } = lists.update(base, 'tv', undefined, true);
    lists.update(base, 'tv', { revision, previous: {}, progress: { ...title('movie-8'), n: 1, time: 900, durationSec: 5000 } }, true);
    assert.deepEqual(await open(title('movie-8', 1), 1), [1, 1, 900, 5000]);
  } finally { fs.rmSync(base, { recursive: true, force: true }); }
});

test('an episode chosen again goes on only when it is the one on screen', async () => {
  const p = player(() => ({ returnValue: true, recent: [] }));
  const choose = async (episode, season = 1, initialId = 'tv-5') => { p.show({ catalog: 'tv', initialId, episode, season }); await wait(15); return p.frames.length; };
  // The page tells what it shows, as app/catalog/tv.js does.
  const shows = now => p.frames.at(-1).catalog.ready({ back() {}, playing: () => true, now: () => now });
  assert.equal(await choose(1), 1);
  shows({ id: 'tv-5', episode: 1, season: 1 });
  assert.equal(await choose(1), 1, 'it goes on');
  // The player went on by itself.
  shows({ id: 'tv-5', episode: 2, season: 1 });
  assert.equal(await choose(2), 1, 'the one on screen now goes on');
  assert.equal(await choose(1), 2, 'the first one opens');
  shows({ id: 'tv-5', episode: 1, season: 2 });
  assert.equal(await choose(1, 2), 2);
  assert.equal(await choose(1, 1), 3, 'the same number in another season');
  shows(null);
  assert.equal(await choose(1), 4, 'it could not be opened: it is loaded again');
});

test('BACK while a title is still asked for: nothing opens afterwards', async () => {
  let answer;
  const slow = new Promise(r => { answer = r; });
  const p = player(path => path === '/launch' ? { returnValue: true } : slow.then(() => ({ returnValue: true, recent: [] })), {}, false, 20);
  p.show({ catalog: 'tv', initialId: 'tv-5', episode: 1, season: 1 });
  await wait(5);
  p.key(461);
  await wait(5);
  answer();                              // before the page let go of the title
  await wait(100);
  assert.equal(p.frames.length, 0);
  assert.equal(p.calls.at(-1)[1].id, 'com.aurora.scarlet');
  // The next title opens as ever.
  p.show({ catalog: 'tv', initialId: 'tv-6', episode: 1, season: 1 });
  await wait(15);
  assert.equal(p.frames.length, 1);
});
test('a title that is let go out of sight does not open there once the service answers', async () => {
  let answer = Promise.resolve();
  const p = player(path => answer.then(() => path === '/settings' ? { keepPlaces: false } : { returnValue: true, recent: [] }), {}, false, 20);
  const choose = initialId => p.show({ catalog: 'tv', initialId, episode: 1, season: 1 });
  choose('tv-5');
  await wait(15);
  assert.equal(p.frames.length, 1);
  let done;
  answer = new Promise(r => { done = r; });
  choose('tv-6');
  p.hide();
  await wait(260);                       // 4 s: "keep their place" is off
  done();
  await wait(20);
  assert.equal(p.frames.length, 1);
});

test('a change of the preferences in the player goes on top of what Scarlet has now, never an old copy over it', async () => {
  let prefs = { layout: 'Watched', hero: 'Last watched', auto: true, size: 50 };
  const p = player(() => ({ scarletTvPrefs: prefs, ready: true, revision: 1, items: [], recent: [] }));
  p.show({ catalog: 'tv', initialId: 'tv-1', episode: 1 });
  await wait(30);
  // Over the playing episode "Auto next episode" is switched off in Launcher settings; then the size of the subtitles changes in the player.
  prefs = { ...prefs, auto: false, layout: 'Netflix' };
  p.frames[0].catalog.syncPreferences({ layout: 'Watched', hero: 'Last watched', auto: true, size: 60, other: 'x' });
  await wait(20);
  assert.deepEqual(plain(p.calls.at(-1)), ['/settings', { scarletTvPrefs: { layout: 'Netflix', hero: 'Last watched', auto: false, size: 60 } }]);
  // Nothing of the player's own changed: nothing is sent.
  const before = p.calls.length;
  p.frames[0].catalog.syncPreferences({ layout: 'Gallery', auto: true, size: 60 });
  await wait(10);
  assert.equal(p.calls.length, before);
});
