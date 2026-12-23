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
  const downloads = [], translations = [];
  const fetchBytes = async (raw, partial) => {
    const url = new URL(raw);
    if (url.pathname === '/HPImageArchive.aspx') {
      return Buffer.from(JSON.stringify({ images: feeds[url.searchParams.get('mkt')] || [] }));
    }
    if (url.hostname === 'bing.npanuhin.me') {
      const market = url.pathname.slice(1, 6);
      return Buffer.from(JSON.stringify(archive[market] || []));
    }
    if (url.hostname === 'api.mymemory.translated.net') {
      translations.push([url.searchParams.get('langpair'), url.searchParams.get('q')]);
      const text = { 'フクロウ': 'owls at night', '森、日本': 'Forest, Japan', '大西洋森林，巴西': '' }[url.searchParams.get('q')];
      return Buffer.from(JSON.stringify({ responseStatus: text ? 200 : 403, responseData: { translatedText: text || '没有' } }));
    }
    const id = url.searchParams.get('id');
    if (!partial) downloads.push(id);
    return id.includes('Small') ? jpg(3840, 2000) : UHD;
  };
  const open = additions => createWallpapers({ dir, market: 'en-US', log() {}, publish() {}, fetchBytes,
    now: () => Date.UTC(2026, 10, 29), ...options, ...additions });
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return { dir, feeds, archive, downloads, translations, open };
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
  assert.equal(restarted.current().id, '20261128-samephoto', 'the same picture is one entry');
  assert.equal(restarted.snapshot().list.length, 1);
  // Today's is noted: what the viewer picks afterwards survives a start.
  feeds['en-US'].push(bing('20261127', 'Harbour', 'A harbour'));
  await restarted.refresh();
  await restarted.pick({ id: '20261127-harbour' });
  const later = open();
  assert.equal(await later.checkDaily(), true);
  assert.equal(later.current().id, '20261127-harbour');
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

test('a picture is there once, whatever its date and edition, and the English text is the one that stays', async t => {
  const { dir, feeds, open, downloads } = fixture(t);
  const entry = (date, name, market, title, copyright, more) => ({ id: date + '-' + name.toLowerCase(), key: name.toLowerCase(), date, name: 'OHR.' + name + '_' + market.toUpperCase() + '1', market, title, copyright, category: 'others', favorite: false, ...more });
  fs.writeFileSync(path.join(dir, 'library.json'), JSON.stringify({ entries: [
    entry('20261128', 'PineForest', 'en-GB', 'Among the pines', 'A pine forest, Japan (© A/B)'), entry('20261127', 'PineForest', 'ja-JP', '静かな森', '森、日本 (© A/B)', { favorite: true }),
    entry('20261126', 'IceCave', 'en-AU', 'Info', 'An ice cave in Iceland (© C/D)')], removed: [], dailyApplied: '20261129' }));
  fs.writeFileSync(path.join(dir, '20261127-pineforest.uhd.jpg'), UHD);
  const gallery = open(); gallery.start(); gallery.stop();
  const { list } = gallery.snapshot();
  assert.deepEqual(list.map(x => [x.id, x.title, x.favorite]), [['20261128-pineforest', 'Among the pines', true], ['20261126-icecave', 'An ice cave in Iceland', false]]);
  assert.deepEqual(fs.readdirSync(dir).filter(f => f.endsWith('.uhd.jpg')), ['20261128-pineforest.uhd.jpg'], 'the picture that was fetched is kept under the name that stays');
  await gallery.pick({ id: '20261128-pineforest' });
  assert.equal(downloads.length, 0);
  // The same picture as tomorrow's daily one of another edition is no new wallpaper.
  feeds['en-US'] = [bing('20261129', 'PineForest', 'Among the pines')];
  const again = open({ now: () => new Date(2026, 10, 29, 9).getTime() }); again.start(); again.stop();
  await again.checkDaily(); await again.refresh();
  assert.equal(again.snapshot().list.filter(x => /pineforest/.test(x.id)).length, 1);
});
test('a picture that only another edition has is translated once, and called by its file name until then', async t => {
  const { feeds, open, translations } = fixture(t);
  feeds['ja-JP'] = [{ ...bing('20261129', 'NightOwls', 'フクロウ', 'JA-JP'), copyright: '森、日本 (© A/B)' }];
  feeds['zh-CN'] = [{ ...bing('20261128', 'Atlantica', '没有答案', 'ZH-CN'), copyright: '大西洋森林，巴西 (© FG/Getty)' }];
  const gallery = open();
  await gallery.refresh();
  assert.ok(gallery.snapshot().list.every(x => /^[\x20-\x7e]+$/.test(x.title)), 'never a foreign name on screen');
  await gallery.nameAll();
  const owl = gallery.snapshot().list.find(x => /nightowls/.test(x.id));
  assert.deepEqual([owl.title, owl.copyright, owl.category], ['Forest, Japan', 'Forest, Japan (© A/B)', 'animals']);
  assert.deepEqual(translations.filter(x => x[0] === 'ja|en'), [['ja|en', '森、日本']], 'only the caption is sent, once');
  // The translator refused the other one: it keeps the name of its file and is tried again later.
  assert.equal(gallery.snapshot().list.find(x => /atlantica/.test(x.id)).title, 'Atlantica');
  const before = translations.length; await gallery.nameAll();
  assert.ok(translations.slice(before).every(x => x[0] === 'zh-CN|en'));
  // An English edition that shows it later gives its own words.
  feeds['en-US'] = [{ ...bing('20261130', 'Atlantica', 'A forest by the sea'), copyright: 'Atlantic Forest, Brazil (© FG/Getty)' }];
  await gallery.refresh();
  assert.equal(gallery.snapshot().list.find(x => /atlantica/.test(x.id)).title, 'A forest by the sea');
});
test('what goes wrong stays small: a full storage, one name that cannot be done, a notice instead of a name', async t => {
  const { dir, feeds, open, translations } = fixture(t);
  // The service must start although the library cannot be written.
  const twin = (date, market) => ({ id: date + '-pine', key: 'pine', date, name: 'OHR.Pine_' + market.toUpperCase() + '1', market, title: 'Pine', copyright: 'A pine (© A)', category: 'nature', favorite: false });
  fs.writeFileSync(path.join(dir, 'library.json'), JSON.stringify({ entries: [twin('20261128', 'en-GB'), twin('20261127', 'en-US')], removed: [] }));
  const full = open(), write = fs.writeFileSync;
  fs.writeFileSync = () => { throw Object.assign(new Error('no space'), { code: 'ENOSPC' }); };
  try { full.start(); full.stop(); } finally { fs.writeFileSync = write; }
  // One that is refused lets the next one pass.
  feeds['zh-CN'] = [{ ...bing('20261129', 'Atlantica', '没有', 'ZH-CN'), copyright: '大西洋森林，巴西 (© FG)' }];
  feeds['ja-JP'] = [{ ...bing('20261128', 'NightOwls', 'フクロウ', 'JA-JP'), copyright: '森、日本 (© A)' }];
  const gallery = open(); await gallery.refresh(); for (let i = 0; i < 8; i++) await gallery.nameAll();
  assert.equal(gallery.snapshot().list.find(x => /nightowls/.test(x.id)).title, 'Forest, Japan');
  assert.ok(translations.filter(x => x[0] === 'zh-CN|en').length <= 5, 'and is not asked for ever');
  assert.ok(gallery.snapshot().list.every(x => !/WARNING/.test(x.title)));
  // A library that cannot be read is set aside, not overwritten.
  fs.writeFileSync(path.join(dir, 'library.json'), '{"entries": [');
  open(); assert.equal(fs.readFileSync(path.join(dir, 'library.damaged.json'), 'utf8'), '{"entries": [');
});
