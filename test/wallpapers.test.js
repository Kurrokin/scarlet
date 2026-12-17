'use strict';
const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const createWallpapers = require('../tv/wallpapers');

function jpg(width, height) {
  const buffer = Buffer.from('ffd8ffc00008080000000003ffd9', 'hex');
  buffer.writeUInt16BE(height, 7);
  buffer.writeUInt16BE(width, 9);
  return buffer;
}

const UHD = jpg(3840, 2160);
function bing(date, id, description, market = 'EN-US') {
  return { startdate: date, urlbase: '/th?id=OHR.' + id + '_' + market + '10001', title: description, copyright: '© Bing' };
}
function fixture(t, options) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aurora-wallpapers-'));
  const feeds = { 'en-US': [], 'ja-JP': [] }, archive = { 'US-en': [] };
  const downloads = [];
  const fetchBytes = async (raw, partial) => {
    const url = new URL(raw);
    if (url.pathname === '/HPImageArchive.aspx') {
      return Buffer.from(JSON.stringify({ images: feeds[url.searchParams.get('mkt')] || [] }));
    }
    if (url.hostname === 'bing.npanuhin.me') {
      const market = url.pathname.slice(1, 6);
      return Buffer.from(JSON.stringify(archive[market] || []));
    }
    const id = url.searchParams.get('id');
    if (!partial) downloads.push(id);
    return id.includes('Small') ? jpg(3840, 2000) : UHD;
  };
  const open = additions => createWallpapers({ dir, market: 'en-US', log() {}, publish() {}, fetchBytes,
    now: () => Date.UTC(2026, 10, 29), ...options, ...additions });
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return { dir, feeds, archive, downloads, open };
}

test('imports regional variants and historical photos in verified 4K and avoids random repeats', async t => {
  const { feeds, archive, open, downloads } = fixture(t, { importLimit: 3, random: () => 0 });
  feeds['en-US'] = [bing('20261129', 'OwlChicks', 'Two owls'), bing('20261128', 'SmallTower', 'Tower')];
  feeds['ja-JP'] = [bing('20261129', 'OwlChicks', 'フクロウ', 'JA-JP'), bing('20261129', 'TokyoAtDusk', 'City skyline', 'JA-JP')];
  archive['US-en'] = [{ date: '2026-11-10', bing_url: 'https://bing.com/th?id=OHR.BlueMountain_EN-US123_UHD.jpg',
    title: 'Mountain valley', caption: 'Blue hour', copyright: '© Bing' }];

  const gallery = open();
  assert.deepEqual(await gallery.refresh(true), { added: 3 });
  const { list, current } = gallery.snapshot();
  assert.equal(current, '20261129-owlchicks');
  assert.deepEqual(list.map(x => x.category), ['animals', 'city', 'nature']);
  assert.equal(list[1].market, 'ja-JP');
  assert.deepEqual(await gallery.refresh(true), { added: 0 });
  assert.equal(downloads.length, 1);
  await gallery.pick({ random: true });
  assert.equal(gallery.current().id, list[1].id);
  assert.match(gallery.current().url, /20261129-tokyoatdusk$/);
});

test('keeps favorite UHD files through pruning and remembers manual removals across restarts', async t => {
  const { dir, feeds, open } = fixture(t, { libraryLimit: 3, now: () => +new Date(2026, 10, 29, 7) });
  const legacy = bing('20261125', 'OldWolf', 'Wolf in autumn');
  fs.writeFileSync(path.join(dir, 'list.json'), JSON.stringify([{ id: legacy.startdate, urlbase: legacy.urlbase, title: legacy.title }]));
  fs.writeFileSync(path.join(dir, '20261125.uhd.jpg'), UHD);
  fs.writeFileSync(path.join(dir, 'meta.json'), JSON.stringify({ date: '20261125', title: 'Wolf in autumn', latest: '20261125' }));
  const gallery = open();
  assert.equal(gallery.current().id, '20261125');
  await gallery.edit({ action: 'favorite', id: '20261125', favorite: true });
  feeds['en-US'] = [bing('20261129', 'Dunes', 'Sand dunes'), bing('20261128', 'CityRoad', 'City street'),
    bing('20261127', 'Puffins', 'Puffins'), bing('20261126', 'Falls', 'Waterfall')];
  await gallery.refresh();
  await gallery.checkDaily();
  assert.deepEqual(gallery.snapshot().list.map(x => x.id), ['20261129-dunes', '20261128-cityroad', '20261125']);
  assert.ok(fs.existsSync(path.join(dir, '20261125.uhd.jpg')));
  const selectedFile = gallery.file();
  const screenFile = selectedFile.replace(/\.uhd\.jpg$/, '.screen.jpg');
  fs.writeFileSync(screenFile, 'screen-size copy');
  assert.match(gallery.current().url, /^\/wallpaper\.jpg\?size=screen&id=20261129-dunes$/);
  await gallery.edit({ action: 'remove', id: '20261129-dunes' });
  assert.equal(gallery.current().id, '20261128-cityroad');
  assert.equal(fs.existsSync(selectedFile), false);
  assert.equal(fs.existsSync(screenFile), false, 'the 1920x1080 screen copy goes with its picture');
  const restarted = open();
  await restarted.refresh();
  assert.equal(restarted.snapshot().list.some(x => x.id === '20261129-dunes'), false);
  assert.ok(restarted.snapshot().list.some(x => x.id === '20261125' && x.favorite));
});

test('switches to the primary daily picture at seven local time, then preserves later manual picks', async t => {
  let time = +new Date(2026, 10, 29, 6, 59);
  const { feeds, open, downloads } = fixture(t, { now: () => time });
  const yesterday = bing('20261128', 'Old', 'Yesterday');
  const today = bing('20261129', 'New', 'Today');
  feeds['en-US'] = [today, yesterday];
  const gallery = open();
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(gallery.current().id, '20261128-old');
  time = +new Date(2026, 10, 29, 7);
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(gallery.current().id, '20261129-new');
  await gallery.pick({ id: '20261128-old' });
  assert.equal(await open().checkDaily(), true);
  assert.equal(open().current().id, '20261128-old');
  assert.equal(downloads.length, 2);
});

test('keeps the previous wallpaper when every 7 am feed is late and applies the new image once available', async t => {
  let time = +new Date(2026, 10, 29, 6, 59);
  const { feeds, open } = fixture(t, { now: () => time });
  feeds['en-US'] = [bing('20261128', 'Old', 'Yesterday')];
  const gallery = open();
  assert.equal(await gallery.checkDaily(), true);
  time = +new Date(2026, 10, 29, 7);
  assert.equal(await gallery.checkDaily(), false);
  assert.equal(gallery.current().id, '20261128-old');
  feeds['en-US'].unshift(bing('20261129', 'New', 'Today'));
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(gallery.current().id, '20261129-new');
});

test('uses the same day from another region at 7 am if the preferred feed still shows yesterday', async t => {
  let time = +new Date(2026, 10, 29, 6, 59);
  const { feeds, open, downloads } = fixture(t, { now: () => time });
  feeds['en-US'] = [bing('20261128', 'Old', 'Yesterday')];
  feeds['ja-JP'] = [bing('20261129', 'Dusk', 'Today', 'JA-JP')];
  const gallery = open();
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(gallery.current().id, '20261128-old');
  time = +new Date(2026, 10, 29, 7);
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(gallery.current().id, '20261129-dusk');
  feeds['en-US'].unshift(bing('20261129', 'New', 'Today'));
  assert.equal(await gallery.checkDaily(), true);
  assert.equal(open().current().id, '20261129-dusk');
  assert.equal(downloads.length, 2);
});

test('repairs an old daily marker that recorded today against an older edition of the same image', async t => {
  const { dir, feeds, open } = fixture(t, { now: () => +new Date(2026, 10, 29, 7) });
  feeds['en-US'] = [bing('20261128', 'SamePhoto', 'Yesterday’s edition')];
  const gallery = open({ now: () => +new Date(2026, 10, 29, 6, 59) });
  assert.equal(await gallery.checkDaily(), true);
  const library = path.join(dir, 'library.json');
  const saved = JSON.parse(fs.readFileSync(library, 'utf8'));
  saved.dailyApplied = '20261129';
  fs.writeFileSync(library, JSON.stringify(saved));
  feeds['en-US'].unshift(bing('20261129', 'SamePhoto', 'Today’s edition'));
  const restarted = open();
  assert.equal(await restarted.checkDaily(), true);
  assert.equal(restarted.current().id, '20261129-samephoto');
});

test('resumes a saved rotation and uses its favorite filter until turned off', async t => {
  const { dir, feeds, open } = fixture(t);
  feeds['en-US'] = [bing('20261129', 'Cliffs', 'Cliffs'), bing('20261128', 'GoldenFox', 'Fox'), bing('20261127', 'River', 'River')];
  const gallery = open();
  await gallery.refresh();
  await gallery.edit({ action: 'favorite', id: '20261128-goldenfox', favorite: true });
  await gallery.edit({ action: 'rotation', rotation: { enabled: true, minutes: 5, category: 'favorites', random: true } });
  gallery.stop();
  const file = path.join(dir, 'library.json');
  const stored = JSON.parse(fs.readFileSync(file, 'utf8'));
  stored.rotation.nextAt = Date.now() + 10;
  fs.writeFileSync(file, JSON.stringify(stored));
  const restarted = open({ now: Date.now });
  t.after(() => restarted.stop());
  restarted.start();
  for (let i = 0; i < 40 && restarted.current().id !== '20261128-goldenfox'; i++) {
    await new Promise(resolve => setTimeout(resolve, 15));
  }
  assert.equal(restarted.current().id, '20261128-goldenfox');
  assert.equal(restarted.snapshot().rotation.category, 'favorites');
  assert.equal(restarted.snapshot().rotation.minutes, 5);
  await restarted.edit({ action: 'rotation', rotation: { enabled: false, minutes: 5, category: 'favorites', random: true } });
  assert.equal(restarted.snapshot().rotation.nextAt, 0);
});

test('a saved Default wallpaper stays restorable after the original is removed', async t => {
  const mylookWallpaper = { id: '20261129-mylook', title: 'Summer cliffs' };
  const { dir, feeds, open, downloads } = fixture(t, { mylookWallpaper });
  feeds['en-US'] = [bing('20261129', 'Cliffs', 'Summer cliffs')];
  fs.writeFileSync(path.join(dir, 'mylook.uhd.jpg'), UHD);
  const gallery = open();
  await gallery.refresh();
  await gallery.edit({ action: 'remove', id: '20261129-cliffs' });
  assert.equal((await gallery.pick({ id: mylookWallpaper.id })).ok, true);
  assert.equal(gallery.current().id, mylookWallpaper.id);
  assert.equal(gallery.snapshot().list.length, 0);
  assert.equal(downloads.length, 1);
  const reopened = open();
  assert.equal(reopened.current().id, mylookWallpaper.id);
  assert.deepEqual(fs.readFileSync(reopened.file()), UHD);
});
