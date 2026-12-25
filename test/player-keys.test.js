'use strict';
const test = require('node:test'), assert = require('node:assert/strict');
const playerKeys = require('../tv/player-keys'), anime = require('../tv/catalog-anime');

const target = url => ({ type: 'page', url, webSocketDebuggerUrl: 'ws://127.0.0.1:9998/devtools/page/1' });
function bench(front, urls, value) {
  const sent = [], asked = [], closed = [];
  const press = playerKeys({
    log() {}, front: () => front, send: async key => { sent.push(key); return { returnValue: true }; }, scarlet: async key => { sent.push(key); return true; },
    pages: async () => urls.map(target),
    link: async () => ({ send: async (_, p) => { asked.push(p.expression); return { result: { value } }; }, close: () => closed.push(1) })
  });
  return { press, sent, asked, closed };
}
test('the fallback asks the player\'s own page, and red takes the pointer along', async () => {
  const b = bench('com.aurora.scarlet.player', ['https://www.youtube.com/tv', 'file:///media/developer/apps/usr/palm/applications/com.aurora.scarlet.player/index.html?x=1'], true);
  assert.deepEqual(await b.press('bar'), { returnValue: true });
  assert.deepEqual([b.asked, b.sent, b.closed], [['scarletPlayer.key("bar")'], ['LGE_CURSOR_SHOW'], [1]]);
  const y = bench('youtube.leanback.v4', ['https://www.youtube.com/tv#/'], null);
  await y.press('subs');
  assert.deepEqual([y.asked.length, y.sent], [1, []]);
});
test('Scarlet gets the button, any other app its own colour, a page that is not there an answer', async () => {
  const s = bench('com.aurora.scarlet', [], null), n = bench('netflix', [], null), none = bench('com.aurora.tvplayer', ['https://example.com/'], null);
  await s.press('subs'); await n.press('settings');
  assert.deepEqual([s.sent, n.sent], [['player-subs'], ['BLUE']]);
  assert.deepEqual([await none.press('bar'), none.sent], [{ returnValue: false }, []]);
});
test('an anime row of genres: one of each in turn, none twice, and only plain words are asked for', async () => {
  const paths = [], page = ids => 'x data: [{type:"data",data:{initial:{results:[' + ids.map(i => '{anime_id:"' + i + '"}').join(',') + ']}}}]';
  const ask = async url => { paths.push(url); return { host: 'reanime.cz', text: page(/Action/.test(url) ? ['a', 'b', 'c'] : ['b', 'd']) }; };
  const row = await anime.read({ kind: 'shelf', by: 'genre', of: ['Action', '<x>', 'Drama'], host: 'reanime.cz' }, ask);
  assert.deepEqual([row.items.map(v => v.anime_id), row.of, paths.length], [['a', 'b', 'd', 'c'], ['Action', 'Drama'], 2]);
  for (const bad of [{ by: 'year', of: ['2020'] }, { by: 'genre', of: [] }, { by: 'genre', of: ['<x>', 'a/b'] }])
    await assert.rejects(anime.read({ kind: 'shelf', ...bad }, ask), /Invalid selection/);
});
