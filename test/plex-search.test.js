'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), vm = require('node:vm'), path = require('node:path');
const code = fs.readFileSync(path.join(__dirname, '../tv/plex.js'), 'utf8').replace(/\r/g, '');
const { norm } = require('../tv/plex.js');
function env(over = {}) {
  const asked = [];
  const e = { norm, log() {}, item: m => ({ key: m.ratingKey, type: m.type, title: m.title, year: m.year }), decorate: async list => list,
    sections: async () => [{ key: '3', title: 'Torrents', type: 'movie' }, { key: '1', title: 'Movies', type: 'movie' }, { key: '2', title: 'TV Shows', type: 'show' }],
    torrentLibrary: async () => ({ cards: [{ type: 'torrentShow', key: 'blueriver:', title: 'Blue River' }, { key: '9', type: 'movie', title: 'Another film', year: 2020 }] }),
    pms: async p => { asked.push(p); return { MediaContainer: { Metadata: p.includes('/sections/1/') ? [{ ratingKey: '5', type: 'movie', title: 'The Blue River', year: 1999 }, { ratingKey: '6', type: 'movie', title: 'A river so blue', year: 2001 }]
      : [{ ratingKey: '7', type: 'show', title: 'Blue River', year: 2024 }] } }; }, ...over };
  vm.runInNewContext(code.slice(code.indexOf('  async function search(q)'), code.indexOf('  const torrentCache = new Map();')) + ';this.search=search', e);
  return { ...e, asked };
}
const plain = v => JSON.parse(JSON.stringify(v));
test('a search goes through every library, finds words in any order and shows a series once', async () => {
  const e = env(), r = plain(await e.search({ query: 'blue river' }));
  assert.deepEqual(r.items.map(i => i.key), ['blueriver:', '5', '6'], 'what starts with it comes first; the show in the second library is the same one');
  assert.equal(r.items[0].section, '3', 'its episodes are asked for in its own library');
  assert.equal(r.total, 3);
  assert.ok(e.asked.every(p => p.includes('title=blue%20river')));
});
test('one library that fails leaves the others; none at all says so; nothing typed asks nothing', async () => {
  const some = env({ pms: async p => { if (p.includes('/sections/1/')) throw Error('gone'); return { MediaContainer: {} }; } });
  assert.deepEqual(plain(await some.search({ query: 'blue' })).items.map(i => i.key), ['blueriver:']);
  const none = env({ pms: async () => { throw Error('gone'); }, torrentLibrary: async () => { throw Error('gone'); } });
  await assert.rejects(none.search({ query: 'blue' }), /did not answer/);
  const e = env(); assert.deepEqual(plain(await e.search({ query: '  ' })), { total: 0, items: [] }); assert.equal(e.asked.length, 0);
});
test('a leading "the" is no obstacle, and two shows of one name stay two', async () => {
  const e = env();
  assert.deepEqual(plain(await e.search({ query: 'the blue river' })).items.map(i => i.key), ['blueriver:', '5', '6']);
  assert.deepEqual(plain(await e.search({ query: 'the' })).items.map(i => i.key), ['9'], 'by itself it finds names that have it inside: Another film');
  const two = env({ torrentLibrary: async () => ({ cards: [{ type: 'torrentShow', key: 'g19', title: 'Lanterns', year: 2019 }, { type: 'torrentShow', key: 'g21', title: 'Lanterns', year: 2021 }] }),
    pms: async p => ({ MediaContainer: { Metadata: p.includes('/sections/2/') ? [{ ratingKey: '7', type: 'show', title: 'Lanterns', year: 2021 }] : [] } }) });
  assert.deepEqual(plain(await two.search({ query: 'lanterns' })).items.map(i => i.key), ['g19', 'g21']);
});
