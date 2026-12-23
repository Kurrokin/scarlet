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
      const answer = service(path, body);
      if (!answer) return { ok: false, status: 503 };
      return { ok: true, json: async () => JSON.parse(JSON.stringify(answer)) };
    } };
  vm.runInNewContext(source, env);
  return { env, see: () => { env.document.hidden = false; listeners.visibilitychange.forEach(f => f()); }, show: p => window.scarletPlayer.show(p), key: code => listeners.keydown.forEach(f => f({ keyCode: code, preventDefault() {} })), calls, frames, kept };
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
