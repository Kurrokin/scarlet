'use strict';

const fs = require('fs');
const path = require('path');

const BING = 'https://www.bing.com';
const ARCHIVE = 'https://bing.npanuhin.me';
const MARKETS = ['en-US', 'en-GB', 'en-CA', 'en-AU', 'en-IN', 'fr-CA', 'de-DE', 'fr-FR', 'es-ES',
  'it-IT', 'pt-BR', 'ja-JP', 'zh-CN', 'en-SG'];
const ARCHIVE_MARKETS = ['US-en', 'GB-en', 'CN-zh', 'JP-ja', 'IN-en', 'DE-de', 'FR-fr', 'BR-pt'];
const ID = /^\d{8}(?:-[a-z0-9-]{1,96})?$/;
const IMAGE_NAME = /^OHR\.([a-z\d_-]{1,100})_(?:[a-z]{2}-[a-z]{2}|ROW)\d+$/i;
const FILTERS = ['all', 'nature', 'animals', 'city', 'others', 'favorites'];
const INTERVALS = [1, 5, 15, 30, 60, 180, 360, 720, 1440];
const DEFAULT_ROTATION = { enabled: false, minutes: 30, category: 'all', random: false, nextAt: 0 };
const RULES = [
  ['animals', /\b(?:animals?|wildlife|birds?|eagles?|owls?|penguins?|puffins?|flamingos?|hummingbirds?|cranes?|herons?|kingfishers?|turkeys?|ducks?|swans?|whales?|dolphins?|seals?|otters?|turtles?|octopus|fish|jellyfish|butterfl(?:y|ies)|bees?|wolves?|wolf|fox(?:es)?|bears?|elephants?|lions?|tigers?|cheetahs?|leopards?|deer|reindeer|elk|moose|giraffes?|zebras?|horses?|pandas?|koalas?|monkeys?|apes?|porcupines?|squirrels?|frogs?|rabbits?)\b|動物|ペンギン|野生动物|企鹅|大象|熊猫|野生鸟/iu],
  ['city', /\b(?:city|cities|cityscape|town|village|urban|skyline|streets?|skyscrapers?|architecture|cathedrals?|castles?|palaces?|bridges?|temples?|mosques?|churches?|buildings?|rooftops?|market square|monuments?|plaza|lighthouses?)\b|都市|大聖堂|街並み|古城|城市|天际线|大桥/iu],
  ['nature', /\b(?:nature|landscapes?|mountains?|forests?|woodlands?|trees?|rivers?|lakes?|waterfalls?|oceans?|coasts?|beach(?:es)?|islands?|deserts?|dunes?|canyons?|valleys?|glaciers?|national park|meadows?|flowers?|volcano(?:es)?|reefs?|rocks?|aurora|northern lights|buttes?|peaks?|fjords?|caves?|sunsets?|sunrises?|autumn|dawn|cliffs?|waves?|gardens?)\b|自然|山脈|森林|滝|渓谷|海岸|荒漠|雪山|湖泊/iu]
];

/* Names (owner, 2026-12-23): every picture has an English one. Bing's editions share their pictures, so the text of an English edition
 * counts first. A picture only other editions have is translated (MyMemory: it gets the caption, nothing else), and until that is done
 * it is called by its file's name, which is English everywhere. Some editions call everything "Info": then the place is the name. */
const TRANSLATOR = 'https://api.mymemory.translated.net/get';
const FOREIGN = /[\u0400-\u04ff\u0600-\u06ff\u0900-\u097f\u3040-\u30ff\u3400-\u9fff\uac00-\ud7af]/;
const EDITION = /^en-/i;
// "Place (© Name)" and "Title · Place · © Name": the words, and whose picture it is.
const credit = text => { const at = String(text || '').search(/\s*(?:·\s*)?\(?©/); return at < 0 ? [String(text || '').trim(), ''] : [text.slice(0, at).trim(), text.slice(at)]; };
const tidy = text => String(text || '').replace(/^[\s:：·,，-]+|[\s:：·]+$/g, '').replace(/\s+/g, ' ');
const fileWords = item => tidy((IMAGE_NAME.exec(item.name)?.[1] || '').replace(/([a-z])([A-Z0-9])/g, '$1 $2').replace(/[_-]/g, ' ').replace(/\b(?:19|20)?\d\d\b/g, '')) || 'Wallpaper';
const nameless = title => !title || /^(?:info|image|photo)$/i.test(title);
function category(item) {
  const rule = RULES.find(([, pattern]) => pattern.test(fileWords(item) + ' ' + item.title + ' ' + credit(item.copyright)[0]));
  return rule ? rule[0] : 'others';
}
// The text of an English edition; anything else waits for its translation.
function inEnglish(item) {
  item.title = tidy(item.title);
  if (!EDITION.test(item.market) || FOREIGN.test(item.title + credit(item.copyright)[0])) return item;
  if (nameless(item.title)) item.title = credit(item.copyright)[0] || fileWords(item);
  item.english = true;
  return item;
}
function takeText(item, from) {
  Object.assign(item, { title: from.title, copyright: from.copyright, market: from.market, english: true });
  if (item.category === 'others') item.category = category(item);
}
function sourceItem(date, suppliedName, market, title, owner) {
  const name = String(suppliedName || '').replace(/_(?:UHD|\d+x\d+)\.jpg$/i, '');
  const match = IMAGE_NAME.exec(name);
  if (!/^\d{8}$/.test(date) || !match) return null;
  const key = match[1].toLowerCase();
  const id = date + '-' + key.replace(/_+/g, '-').slice(0, 96);
  const words = match[1].replace(/([a-z])([A-Z])/g, '$1 $2').replace(/[_-]/g, ' ') + ' ' +
    title + ' ' + owner.split('©')[0];
  const rule = RULES.find(([, pattern]) => pattern.test(words));
  return inEnglish({ id, key, date, name, market, title: title.slice(0, 240), copyright: owner.slice(0, 420),
    category: rule ? rule[0] : 'others', favorite: false });
}

function fromFeed(row, market) {
  if (!row || typeof row.urlbase !== 'string' || !row.urlbase.startsWith('/th?id=')) return null;
  return sourceItem(row.startdate, row.urlbase.slice(7), market, String(row.title || ''), String(row.copyright || ''));
}

function fromArchive(row, market) {
  if (!row || typeof row.bing_url !== 'string' || typeof row.date !== 'string') return null;
  let url;
  try { url = new URL(row.bing_url); } catch (_) { return null; }
  if (url.protocol !== 'https:' || !['bing.com', 'www.bing.com', 'cn.bing.com'].includes(url.hostname) || url.pathname !== '/th')
    return null;
  const title = String(row.caption || row.title || '');
  const detail = [row.title, row.copyright].filter(Boolean).join(' · ');
  return sourceItem(row.date.replace(/-/g, ''), url.searchParams.get('id'), market, title, detail);
}

function imageUrl(item, size) {
  return BING + '/th?id=' + encodeURIComponent(item.name + '_' + size + '.jpg');
}

function dailySlot(at) {
  const due = new Date(at);
  due.setHours(7, 0, 0, 0);
  if (due.getTime() > at) due.setDate(due.getDate() - 1);
  const key = String(due.getFullYear()) + String(due.getMonth() + 1).padStart(2, '0') + String(due.getDate()).padStart(2, '0');
  due.setDate(due.getDate() + 1);
  return { key, next: due.getTime() };
}

function is4K(buffer) {
  if (buffer.length < 4 || buffer.readUInt16BE(0) !== 0xffd8) return false;
  let offset = 2;
  while (offset + 4 < buffer.length && buffer[offset] === 0xff) {
    const marker = buffer[offset + 1];
    if (marker === 0xff) { offset++; continue; }
    if (marker === 0xda || marker === 0xd9) break;
    const length = buffer.readUInt16BE(offset + 2);
    if (length < 2 || offset + 2 + length > buffer.length) break;
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker) && length >= 8)
      return buffer.readUInt16BE(offset + 7) >= 3840 && buffer.readUInt16BE(offset + 5) >= 2160;
    offset += 2 + length;
  }
  return false;
}

async function readUrl(url, partial = false) {
  const response = await fetch(url, {
    headers: partial ? { Range: 'bytes=0-65535' } : {},
    signal: AbortSignal.timeout(10000)
  });
  if (!response.ok) {
    if (response.body) await response.body.cancel();
    throw new Error('HTTP ' + response.status);
  }
  const limit = partial ? 65536 : 32 * 1024 * 1024;
  const reader = response.body.getReader(), parts = [];
  let length = 0;
  try {
    for (;;) {
      const block = await reader.read();
      if (block.done) break;
      length += block.value.length;
      if (!partial && length > limit) throw new Error('Bing response exceeds the download limit');
      parts.push(Buffer.from(block.value).subarray(0, Math.max(0, limit - length + block.value.length)));
      if (length >= limit && partial) break;
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
  return Buffer.concat(parts);
}

async function inBatches(items, size, work) {
  const results = [];
  for (let i = 0; i < items.length; i += size)
    results.push(...await Promise.all(items.slice(i, i + size).map(work)));
  return results;
}

module.exports = function createWallpapers(options) {
  const { dir, market, publish, log } = options;
  const fetchBytes = options.fetchBytes || readUrl;
  const now = options.now || Date.now, random = options.random || Math.random;
  const storage = path.join(dir, 'library.json'), metaFile = path.join(dir, 'meta.json');
  const importLimit = options.importLimit || 50, libraryLimit = options.libraryLimit || 150;
  fs.mkdirSync(dir, { recursive: true });
  function read(file, fallback) {
    try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch (_) { return fallback; }
  }
  function write(file, data) {
    fs.writeFileSync(file + '.tmp', JSON.stringify(data, null, 2));
    fs.renameSync(file + '.tmp', file);
  }
  // One that cannot be read is set aside before a new one is written: the favourites are in it.
  try { JSON.parse(fs.readFileSync(storage, 'utf8')); } catch (err) {
    if (err.code !== 'ENOENT') try { fs.copyFileSync(storage, path.join(dir, 'library.damaged.json')); log('wallpapers: the library could not be read'); } catch (_) { /* nothing to keep */ }
  }
  const saved = read(storage, {}) || {};
  const previous = saved.entries || read(path.join(dir, 'list.json'), []);
  let entries = (Array.isArray(previous) ? previous : []).map(item => item && item.name
    ? (ID.test(item.id) && IMAGE_NAME.test(item.name) ? Object.assign(item, { key: item.key || IMAGE_NAME.exec(item.name)[1].toLowerCase() }) : null)
    : (item && fromFeed({ startdate: item.id, urlbase: item.urlbase, title: item.title, copyright: item.copyright }, market)))
    .filter(Boolean);
  if (!saved.entries) entries.forEach(item => { item.id = item.date; }); // reuse existing UHD cache files
  entries.forEach(item => { if (!item.english) inEnglish(item); });
  const removed = new Set(Array.isArray(saved.removed) ? saved.removed : []);
  let rotation = Object.assign({}, DEFAULT_ROTATION, saved.rotation);
  let dailyApplied = /^\d{8}$/.test(saved.dailyApplied || '') ? saved.dailyApplied : '';
  let meta = read(metaFile, undefined);
  let explicitlyEmpty = meta === null;
  const mylook = /^\d{8}-mylook$/.test(options.mylookWallpaper?.id || '') ? options.mylookWallpaper : null;
  const asset = id => mylook && id === mylook.id ? path.join(dir, 'mylook.uhd.jpg') :
    ID.test(id || '') ? path.join(dir, id + '.uhd.jpg') : '';
  if (meta && ID.test(meta.date) && fs.existsSync(asset(meta.date))) meta.file = asset(meta.date);
  else meta = null;
  // Older versions could mark today's slot applied after reusing the same Bing photo from a previous date.
  if (ID.test(meta?.latest || '') && dailyApplied > meta.latest.slice(0, 8)) dailyApplied = '';
  let refreshing = null, refreshResult = null, refreshTimer = null, rotateTimer = null, dailyTimer = null, dailyRead = null;
  let started = false, scheduleRevision = 0;
  let changes = Promise.resolve(), publication = Promise.resolve();

  /* One entry for each picture. The daily one came from one edition a day before the next had it, under another date, and both were
     kept until 2026-12-23. The one on screen stays, else the one in English; a favourite stays a favourite. */
  function mergeDuplicates() {
    const groups = new Map(), gone = [];
    for (const item of entries) groups.set(item.key, (groups.get(item.key) || []).concat(item));
    for (const group of groups.values()) {
      if (group.length < 2) continue;
      const keep = group.find(item => item.id === meta?.date) || group.find(item => item.english) || group.find(item => fs.existsSync(asset(item.id))) || group[0];
      const text = group.find(item => item.english);
      if (text && !keep.english) takeText(keep, text);
      keep.favorite = group.some(item => item.favorite);
      for (const item of group) {
        if (item === keep) continue;
        // A picture that was fetched already is not fetched again under the other name.
        if (!fs.existsSync(asset(keep.id)) && fs.existsSync(asset(item.id))) fs.renameSync(asset(item.id), asset(keep.id));
        gone.push(item);
      }
    }
    if (!gone.length) return;
    entries = entries.filter(item => !gone.includes(item));
    persist();
    gone.forEach(deleteFiles);
    log('wallpapers: ' + gone.length + ' that were there twice removed');
  }
  // What is on screen has the words of its entry, also when those came later.
  function sameWords() {
    const item = entries.find(entry => entry.id === meta?.date);
    if (!item || (meta.title === label(item) && meta.copyright === item.copyright)) return;
    Object.assign(meta, { title: label(item), copyright: item.copyright });
    write(metaFile, meta); publishCurrent();
  }
  async function translate(text, from) {
    const answer = await fetchList(TRANSLATOR + '?q=' + encodeURIComponent(text.slice(0, 450)) + '&langpair=' + encodeURIComponent(from + '|en'));
    const said = String(answer?.responseData?.translatedText || '').slice(0, 1000), status = Number(answer?.responseStatus);
    // The day's share is used up: its notice is no name, and nobody is asked again before the next hour.
    if (status === 429 || answer?.quotaFinished === true || /^\s*MYMEMORY WARNING/i.test(said)) throw new Error('the translator has no more for now');
    const out = tidy(said.replace(/&#39;|&apos;/g, '\'').replace(/&quot;/g, '"').replace(/&amp;/g, '&')).slice(0, 240);
    if (status !== 200 || !out || FOREIGN.test(out)) throw Object.assign(new Error('no translation of one name'), { refused: true });
    return out[0].toUpperCase() + out.slice(1);
  }
  /* What is not in English yet: a few at a time. A name the translator cannot do lets the others pass and is tried five times in all. */
  let naming = null;
  function nameAll() { return naming || (naming = nameSome().finally(() => { naming = null; })); }
  async function nameSome() {
    let done = 0;
    const todo = entries.filter(entry => !entry.english && (entry.tries || 0) < 5).sort((a, b) => (a.tries || 0) - (b.tries || 0)).slice(0, 20);
    for (const item of todo) {
      const from = /^zh/i.test(item.market) ? 'zh-CN' : String(item.market || '').slice(0, 2), [place, owner] = credit(item.copyright);
      try {
        // What the picture shows comes over reliably; the poetic titles do not (Valletta became a "Barrette").
        const where = place && await translate(tidy(place), from), title = where || nameless(item.title) ? '' : await translate(item.title, from);
        await mutate(() => {
          if (item.english) return;
          takeText(item, { title: where || title || fileWords(item), copyright: (where + owner).slice(0, 420), market: item.market });
          delete item.tries;
          persist(); done++; sameWords();
        });
      } catch (err) {
        log('wallpaper name:', err.message);
        if (!err.refused) break;
        await mutate(() => { item.tries = (item.tries || 0) + 1; persist(); });
      }
    }
    if (done) log('wallpapers: ' + done + ' names translated');
    return done;
  }
  const label = item => item.english ? item.title : fileWords(item);

  function persist() { write(storage, { entries, removed: [...removed], rotation, dailyApplied }); }
  function mutate(operation) {
    const result = changes.then(operation);
    changes = result.catch(() => {});
    return result;
  }
  function publishCurrent() {
    const latest = meta;
    publication = publication.then(() => latest === meta && publish(latest)).catch(err => log('wallpaper preview:', err.message));
  }
  function order(a, b) {
    return b.date.localeCompare(a.date) || Number(b.market === market) - Number(a.market === market) || a.id.localeCompare(b.id);
  }
  function deleteFiles(item) {
    if (!ID.test(item.id)) return;
    for (const suffix of ['.uhd.jpg', '.screen.jpg', '.preview.jpg', '.splash.png']) {
      try { fs.unlinkSync(path.join(dir, item.id + suffix)); }
      catch (err) { if (err.code !== 'ENOENT') log('wallpaper cleanup:', err.message); }
    }
  }
  function prune() {
    const excess = entries.length - libraryLimit;
    if (excess <= 0) return [];
    const evicted = entries.filter(item => !item.favorite && item.id !== meta?.date).slice(-excess);
    entries = entries.filter(item => !evicted.includes(item));
    return evicted;
  }
  function current() {
    return meta ? { id: meta.date, url: '/wallpaper.jpg?size=screen&id=' + encodeURIComponent(meta.date),
      title: meta.title, copyright: meta.copyright } : { id: '', url: '', pending: !explicitlyEmpty };
  }
  function snapshot() {
    return { current: meta?.date || '', rotation: { ...rotation }, refreshing: !!refreshing, refresh: refreshResult,
      list: entries.map(item => ({ id: item.id, date: item.date, market: item.market, title: label(item),
        copyright: item.copyright, thumb: imageUrl(item, '400x240'), category: item.category, favorite: !!item.favorite })) };
  }
  function file(id) {
    if (!id) return meta?.file;
    if (id === meta?.date || id === mylook?.id || entries.some(item => item.id === id)) return asset(id);
  }
  function matching(category) {
    return entries.filter(item => category === 'all' || (category === 'favorites' ? item.favorite : item.category === category));
  }
  function next(pool, shuffle, direction) {
    if (!pool.length) return null;
    const here = pool.findIndex(item => item.id === meta?.date);
    if (shuffle) {
      const choices = here >= 0 && pool.length > 1 ? pool.filter((_, i) => i !== here) : pool;
      return choices[Math.floor(random() * choices.length)];
    }
    if (here < 0) return pool[direction < 0 ? pool.length - 1 : 0];
    return pool[(here + direction + pool.length) % pool.length];
  }
  async function activate(item, latest) {
    const target = asset(item.id);
    if (!fs.existsSync(target)) {
      const data = await fetchBytes(imageUrl(item, 'UHD'));
      if (!is4K(data)) throw new Error('Bing returned a non-4K image');
      // Several megabytes to flash: never in the way of BACK, which this process answers.
      await fs.promises.writeFile(target + '.tmp', data);
      await fs.promises.rename(target + '.tmp', target);
    }
    const nextMeta = { date: item.id, file: target, title: item === mylook ? item.title : label(item), copyright: item.copyright, latest };
    write(metaFile, nextMeta);
    meta = nextMeta;
    explicitlyEmpty = false;
    publishCurrent();
    return { ok: true, ...current() };
  }
  function resetRotationTimer() {
    if (rotation.enabled) rotation.nextAt = now() + rotation.minutes * 60000;
  }
  function scheduleRotation() {
    clearTimeout(rotateTimer);
    if (!rotation.enabled) return;
    const due = rotation.nextAt;
    rotateTimer = setTimeout(() => mutate(async () => {
      if (!rotation.enabled || rotation.nextAt !== due) return;
      try {
        const choice = next(matching(rotation.category), rotation.random, 1);
        if (choice && choice.id !== meta?.date) await activate(choice, meta?.latest);
      } finally {
        resetRotationTimer(); persist(); scheduleRotation();
      }
    }).catch(err => log('wallpaper rotation:', err.message)), Math.max(0, due - now()));
    rotateTimer.unref();
  }

  async function fetchList(url) { return JSON.parse((await fetchBytes(url)).toString('utf8')); }
  async function regionalFeed(m, index, size) {
    const data = await fetchList(BING + '/HPImageArchive.aspx?format=js&n=' + size + '&idx=' + index + '&mkt=' + encodeURIComponent(m));
    return (Array.isArray(data.images) ? data.images : []).map(row => fromFeed(row, m)).filter(Boolean);
  }

  async function dailyCandidates(date) {
    const preferred = await regionalFeed(market, 0, 3).catch(() => []);
    const exact = preferred.filter(item => item.date === date);
    if (exact.some(item => !removed.has(item.key))) return exact;
    const markets = ['en-GB', 'de-DE', 'ja-JP'].filter(m => m !== market);
    const feeds = await Promise.all(markets.map(m => regionalFeed(m, 0, 1).catch(() => [])));
    const today = exact.concat(feeds.flat().filter(item => item.date === date));
    return today.length ? today : preferred.filter(item => item.date < date).sort(order);
  }

  function checkDaily() {
    const slot = dailySlot(now());
    if (dailyApplied >= slot.key) return Promise.resolve(true);
    if (dailyRead) return dailyRead;
    dailyRead = dailyCandidates(slot.key).then(feed => mutate(async () => {
      const today = dailySlot(now()).key;
      if (today !== slot.key) return false;
      // A picture that is there already is no new one: another edition may have one of its own today.
      const wanted = feed.filter(item => !removed.has(item.key));
      const candidate = wanted.find(item => !entries.some(entry => entry.key === item.key)) || wanted[0] || feed[0];
      if (!candidate || ((meta || explicitlyEmpty) && candidate.date < today)) return false;
      if (dailyApplied >= today) return true;
      if (!removed.has(candidate.key)) {
        const existing = entries.find(item => item.key === candidate.key);
        if (existing && !existing.english && candidate.english) takeText(existing, candidate);
        const item = existing || candidate;
        // Which edition was today's is noted by its own date, also when the picture was here before: a start later today then leaves
        // what the viewer picked since.
        if (!meta || meta.date !== item.id || meta.latest !== candidate.id) {
          await activate(item, candidate.id);
          if (rotation.enabled) resetRotationTimer();
        }
        if (!existing) { entries.push(item); entries.sort(order); }
      }
      if (candidate.date === today) dailyApplied = today;
      const evicted = prune();
      persist(); evicted.forEach(deleteFiles);
      if (rotation.enabled) scheduleRotation();
      return dailyApplied === today;
    })).finally(() => { dailyRead = null; });
    return dailyRead;
  }

  async function verifyCandidates(byImage, available, limit = importLimit) {
    // Try the preferred edition first and another regional copy only if Bing cannot supply it in UHD.
    const known = new Set(entries.map(item => item.key));
    const groups = [...byImage.values()].filter(group => !removed.has(group[0].key) &&
      !known.has(group[0].key) && !available.has(group[0].key))
      .sort((a, b) => order(a[0], b[0]));
    for (let offset = 0; offset < groups.length && available.size < limit; offset += 6) {
      const verified = await Promise.all(groups.slice(offset, offset + 6).map(async group => {
        for (const item of group.slice(0, 2)) {
          try { if (is4K(await fetchBytes(imageUrl(item, 'UHD'), true))) return item; } catch (_) {}
        }
      }));
      for (const item of verified) {
        if (item && available.size < limit) available.set(item.key, item);
      }
    }
  }
  function groupImages(groups, items) {
    // English editions first: their text is the one that is kept.
    for (const item of items.filter(Boolean).sort((a, b) => Number(!!b.english) - Number(!!a.english))) {
      if (!groups.has(item.key)) groups.set(item.key, []);
      const group = groups.get(item.key);
      if (!group.some(other => other.name === item.name)) group.push(item);
    }
  }

  async function collect(includeHistory) {
    const markets = [...new Set([market, ...MARKETS])];
    const feeds = await inBatches(markets.flatMap(m => [0, 8].map(index => ({ m, index }))), 7, async ({ m, index }) => {
      try { return await regionalFeed(m, index, 8); }
      catch (_) { return []; }
    });
    const regional = new Map(), verified = new Map();
    groupImages(regional, feeds.flat());
    if (!regional.size) throw new Error('Bing did not return a wallpaper feed');
    const primary = feeds[0][0] || feeds[1][0];
    await verifyCandidates(regional, verified);

    // Bing's recent feed repeats its last page. Use a small monthly index to discover older original Bing URLs.
    if (includeHistory && entries.length + verified.size < importLimit) {
      const date = new Date(now());
      for (let month = 0; month < 3 && entries.length + verified.size < importLimit; month++) {
        const key = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() - month, 1)).toISOString().slice(0, 7).replace('-', '.');
        const history = await inBatches(ARCHIVE_MARKETS, 7, async m => {
          try {
            const data = await fetchList(ARCHIVE + '/' + m + '.' + key + '.min.json');
            return (Array.isArray(data) ? data : []).map(row => fromArchive(row, m.slice(3) + '-' + m.slice(0, 2))).filter(Boolean);
          } catch (_) { return []; }
        });
        const groups = new Map();
        groupImages(groups, history.flat());
        await verifyCandidates(groups, verified, importLimit - entries.length);
      }
    }
    return { primary, regional, additions: [...verified.values()] };
  }

  function refresh(includeHistory = false) {
    if (refreshing) return refreshing;
    refreshResult = null;
    refreshing = collect(includeHistory).then(({ primary, regional, additions }) => mutate(async () => {
      const present = new Set(entries.map(item => item.key));
      const fresh = additions.filter(item => !removed.has(item.key) && !present.has(item.key));
      entries.push(...fresh); entries.sort(order);
      for (const item of entries) {
        const text = !item.english && regional.get(item.key)?.find(other => other.english);
        if (text) takeText(item, text);
      }
      sameWords();
      if (!meta && !explicitlyEmpty && !rotation.enabled) {
        const today = dailySlot(now()).key;
        const eligible = started ? entries.filter(item => item.date <= today) : entries;
        const daily = primary && eligible.find(item => item.key === primary.key);
        const item = daily || eligible[0];
        if (item) {
          try { await activate(item, daily?.id); } catch (err) { log('daily wallpaper:', err.message); }
        }
      }
      const evicted = prune();
      persist(); evicted.forEach(deleteFiles);
      refreshResult = { added: fresh.filter(item => entries.includes(item)).length };
      return refreshResult;
    })).catch(err => {
      log('wallpaper refresh:', err.message);
      refreshResult = { error: err.message }; return refreshResult;
    }).finally(() => { refreshing = null; nameAll().catch(err => log('wallpaper names:', err.message)); });
    return refreshing;
  }

  function pick(body) {
    return mutate(async () => {
      if (body.id && body.id === mylook?.id)
        return fs.existsSync(asset(mylook.id)) ? activate(mylook, meta?.latest) : { ok: false };
      const item = body.id ? entries.find(entry => entry.id === body.id)
        : next(entries, body.random === true, body.direction === -1 ? -1 : 1);
      if (!item) return { ok: false };
      const result = await activate(item, meta?.latest);
      if (rotation.enabled) { resetRotationTimer(); persist(); scheduleRotation(); }
      return result;
    });
  }

  function edit(body) {
    if (body.action === 'refresh') { refresh(true); return Promise.resolve(snapshot()); }
    return mutate(async () => {
      if (body.action === 'rotation') {
        const settings = body.rotation || {};
        if (typeof settings.enabled !== 'boolean' || !INTERVALS.includes(settings.minutes) ||
          !FILTERS.includes(settings.category) || typeof settings.random !== 'boolean') throw new Error('Invalid wallpaper rotation');
        rotation = { enabled: settings.enabled, minutes: settings.minutes, category: settings.category, random: settings.random, nextAt: 0 };
        resetRotationTimer(); persist(); scheduleRotation();
      } else if (body.action === 'favorite' || body.action === 'remove') {
        const item = entries.find(entry => entry.id === body.id);
        if (!item) return { ok: false, ...snapshot() };
        if (body.action === 'favorite') item.favorite = body.favorite === true;
        else {
          removed.add(item.key);
          entries = entries.filter(entry => entry !== item);
          if (item.id === meta?.date) {
            const nextItem = next(rotation.enabled ? matching(rotation.category) : entries, false, 1);
            if (nextItem) {
              try { await activate(nextItem, meta.latest); } catch (err) { log('wallpaper replacement:', err.message); }
            }
            if (item.id === meta?.date) { write(metaFile, null); meta = null; explicitlyEmpty = true; publishCurrent(); }
          }
        }
        const evicted = prune();
        if (body.action === 'remove') evicted.push(item);
        persist(); evicted.forEach(deleteFiles);
      } else throw new Error('Unknown wallpaper action');
      return snapshot();
    });
  }

  function start() {
    if (started) return;
    started = true;
    const revision = ++scheduleRevision;
    // The service starts without this too: a full storage must not take the remote's BACK away.
    try { mergeDuplicates(); sameWords(); } catch (err) { log('wallpapers: the library stays as it is:', err.message); }
    if (meta || explicitlyEmpty) publishCurrent();
    if (rotation.enabled && !rotation.nextAt) { resetRotationTimer(); persist(); }
    scheduleRotation();
    const poll = async () => {
      const result = await refresh(entries.length < importLimit);
      if (revision !== scheduleRevision) return;
      refreshTimer = setTimeout(poll, result.error ? 5 * 60000 : 60 * 60000);
      refreshTimer.unref();
    };
    const pollDaily = async () => {
      try { await checkDaily(); } catch (err) { log('daily wallpaper:', err.message); }
      if (revision !== scheduleRevision) return;
      const at = now(), slot = dailySlot(at);
      const delay = Math.min(slot.next - at, 5 * 60000);
      dailyTimer = setTimeout(pollDaily, delay);
      dailyTimer.unref();
    };
    pollDaily();
    // A cached picture is already available while the wider gallery imports in the background.
    refreshTimer = setTimeout(poll, 10000);
    refreshTimer.unref();
  }

  return { current, snapshot, file, edit, pick, refresh, checkDaily, nameAll, start,
    stop() { started = false; scheduleRevision++; clearTimeout(rotateTimer); clearTimeout(refreshTimer); clearTimeout(dailyTimer); } };
};
module.exports.dailySlot = dailySlot;
