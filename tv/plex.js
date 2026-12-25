'use strict';
/*
 * Aurora's Plex library: sign-in by code (plex.tv/link), the user's server, its libraries, posters and playback URLs.
 *
 * No password ever passes through Aurora: the launcher shows a 4-character code, the user enters it at plex.tv/link,
 * and Plex hands this TV a token. The token is kept in plex.json (root only) next to aurorad and is never committed.
 * Playback URLs carry the server's token because the launcher's <video> element fetches them from the server directly;
 * they are only given to the local launcher (aurorad listens on 127.0.0.1). Posters go through aurorad (/plex/img), which
 * keeps them on the TV, so the launcher never sees the token for them.
 *
 * Endpoints (under /plex/): status, link, unlink, sections, items?section=&start=&size=, ondeck, episodes?show=,
 * play?key= (POST playback options), progress (POST {key, time, duration, state}).
 */
const crypto = require('crypto');
const http = require('http');
const https = require('https');
const { isIPv4 } = require('net');

const PRODUCT = 'Aurora';
const VERSION = require('./release.json').version;
const PLEX_TV = 'https://plex.tv';
const CLIENTS = 'https://clients.plex.tv';
const DISCOVER = 'https://discover.provider.plex.tv';
// Containers and codecs the TV's own player takes as they are; anything else goes through the server's transcoder
const DIRECT_CONTAINERS = ['mp4', 'm4v', 'mov', 'mkv', 'webm'];
const DIRECT_VIDEO = ['h264', 'hevc', 'h265', 'vp9', 'av1', 'mpeg4'];
const DIRECT_AUDIO = ['aac', 'ac3', 'eac3', 'mp3', 'opus', 'flac', 'mp2', 'vorbis'];
// Items in a library without a metadata agent (Plex's "Other videos") have a frame of the file as their picture
const UNMATCHED = /^(tv\.plex\.agents\.none|com\.plexapp\.agents\.none|local):\/\//;
const POSTER_W = 300, POSTER_H = 450;
const VIDEO_QUALITY = [
  { id: 'original', label: 'Original' },
  { id: '1080p', label: '1080p · 10 Mbps', bitrate: 10000, resolution: '1920x1080' },
  { id: '720p', label: '720p · 2 Mbps', bitrate: 2000, resolution: '1280x720' },
  { id: '480p', label: '480p · 1 Mbps', bitrate: 1000, resolution: '720x480' }
];
const TEXT_SUBTITLES = /^(srt|subrip|ass|ssa|text|mov_text|tx3g|vtt|webvtt|smi)$/i;

// Some webOS Node builds ship without global fetch.
function nodeRequest(url, options, redirects = 0) {
  return new Promise((resolve, reject) => {
    const address = new URL(url);
    const transport = address.protocol === 'https:' ? https : http;
    const request = transport.request(address, options, response => {
      const status = response.statusCode;
      const location = response.headers.location;
      if ([301, 302, 303, 307, 308].includes(status) && location && redirects < 3) {
        let next;
        try { next = new URL(location, address); } catch (_) { /* report the redirect as an HTTP error */ }
        if (next && next.origin === address.origin) {
          response.resume();
          return resolve(nodeRequest(next, options, redirects + 1));
        }
      }
      async function bytes() {
        const chunks = [];
        for await (const chunk of response) chunks.push(chunk);
        return Buffer.concat(chunks);
      }
      resolve({ ok: status >= 200 && status < 300, status, body: response,
        text: async () => (await bytes()).toString('utf8'), arrayBuffer: bytes });
    });
    request.on('error', reject);
    request.setTimeout(options.timeout, () => request.destroy(new Error('Plex request timed out')));
    request.end();
  });
}

/* ---------------- names: "quiet.valley.s05e01.1080p.web.h264-abc[site.to]" -> Quiet Valley, S5 E1 ---------------- */
const QUALITY = /\b(2160p|1080p|720p|576p|480p|4k|uhd|hdr10?|dv|web[ -]?dl|web[ -]?rip|web|hdtv|bluray|blu[ -]?ray|brrip|bdrip|dvdrip|remux|x26[45]|h ?26[45]|hevc|avc|aac\d?|ddp?\d?|atmos|proper|repack|extended|unrated|imax|10bit)\b/i;
function titleCase(s) {
  return s.toLowerCase().replace(/(^|\s)([a-z])/g, function (m, sp, c) { return sp + c.toUpperCase(); });
}
function parseName(raw) {
  if (!raw) return null;
  let s = String(raw).replace(/\.(mkv|mp4|m4v|avi|mov|ts|webm)$/i, '');
  s = s.replace(/\[[^\]]*\]|\{[^}]*\}/g, ' ').replace(/[._]+/g, ' ').replace(/\s+/g, ' ').trim();
  const tidy = function (t) { t = t.replace(/[\s\-–(]+$/, '').replace(/^[\s\-–]+/, '').trim(); return t && t === t.toLowerCase() ? titleCase(t) : t; };
  // a show's year often sits between its name and the episode ("Lanterns 2021 S06E02"): kept apart from the name
  const show = function (t, extra) {
    const y = /^(.+?)[\s(]+((?:19|20)\d{2})\)?$/.exec(t.trim());
    const out = { name: tidy(y ? y[1] : t) };
    if (y) out.year = +y[2];
    return Object.assign(out, extra, { tv: true });
  };
  let m = /^(.*?)[\s(-]*\bS(\d{1,2})\s?E(\d{1,3})\b/i.exec(s) || /^(.*?)[\s(-]*\b(\d{1,2})x(\d{2,3})\b/i.exec(s);
  if (m && m[1].trim()) return show(m[1], { season: +m[2], episode: +m[3] });
  m = /^(.*?)[\s(-]*\bseason\s?(\d{1,2})\b/i.exec(s);
  if (m && m[1].trim()) return show(m[1], { season: +m[2] });
  m = /^(.+?)[\s(\[]+((?:19|20)\d{2})(?:[\s)\]]|$)/.exec(s);
  if (m && m[1].trim()) return { name: tidy(m[1]), year: +m[2], tv: false };
  m = QUALITY.exec(s);
  if (m && m.index > 0) return { name: tidy(s.slice(0, m.index)), tv: false };
  return { name: tidy(s), tv: false };
}
// "Harbor: Seven Lights" and "Harbor Seven Lights" are the same key; "Lanterns (US)" also answers to "lanterns"
function norm(t) {
  return String(t || '').toLowerCase().normalize('NFD').replace(/[̀-ͯ]/g, '').replace(/&/g, 'and')
    .replace(/^the\s+/, '').replace(/[^a-z0-9]+/g, '');
}
function keysFor(title) {
  const out = [norm(title)];
  const bare = String(title || '').replace(/\s*\((?:\d{4}|[A-Za-z]{2,3})\)\s*$/, '');
  if (bare !== title) out.push(norm(bare));
  return out.filter(Boolean);
}

function create(opts) {
  opts = opts || {};
  const fs = opts.fs || require('fs');
  const path = opts.path || require('path');
  const base = opts.base || '/media/developer/aurora';
  const log = opts.log || function () { console.log.apply(console, ['[plex]'].concat([].slice.call(arguments))); };
  const doFetch = opts.fetch || globalThis.fetch || nodeRequest;
  const FILE = path.join(base, 'plex.json');
  const POSTERS_FILE = path.join(base, 'plex-posters.json');
  const CACHE_DIR = path.join(base, 'plex-cache');

  function load(f) {
    try {
      const value = JSON.parse(fs.readFileSync(f, 'utf8'));
      return value && typeof value === 'object' && !Array.isArray(value) ? value : {};
    } catch (e) { return {}; }
  }
  let st = load(FILE);
  let accountRevision = 0;
  function save() {
    try {
      fs.writeFileSync(FILE + '.tmp', JSON.stringify(st, null, 2), { mode: 0o600 });
      fs.chmodSync(FILE + '.tmp', 0o600);
      fs.renameSync(FILE + '.tmp', FILE);
    } catch (e) { log('could not save', e.message); }
  }
  if (!st.clientId) { st.clientId = 'aurora-' + crypto.randomBytes(12).toString('hex'); save(); }

  function headers(token) {
    const h = { Accept: 'application/json', 'X-Plex-Product': PRODUCT, 'X-Plex-Version': VERSION,
      'X-Plex-Client-Identifier': st.clientId, 'X-Plex-Platform': 'webOS', 'X-Plex-Device': 'LG TV', 'X-Plex-Device-Name': 'Aurora (LG TV)' };
    if (token) h['X-Plex-Token'] = token;
    return h;
  }
  async function fetchOk(url, o) {
    o = o || {};
    const timeout = o.timeout || 10000;
    const r = await doFetch(url, { method: o.method || 'GET', headers: o.headers || headers(o.token), timeout,
      signal: typeof AbortSignal !== 'undefined' && typeof AbortSignal.timeout === 'function' ? AbortSignal.timeout(timeout) : undefined });
    if (!r.ok) {
      if (r.body?.cancel) r.body.cancel().catch(() => {});
      else if (r.body?.resume) r.body.resume();
      const e = new Error('HTTP ' + r.status); e.status = r.status; throw e;
    }
    return r;
  }
  async function req(url, o) {
    const text = await (await fetchOk(url, o)).text();
    return text ? JSON.parse(text) : {};
  }
  async function reqBin(url, o) { return Buffer.from(await (await fetchOk(url, o)).arrayBuffer()); }
  function netError(e) {
    return e.name === 'TimeoutError' || e.name === 'AbortError' ||
      /fetch failed|timed out|ECONN|ENOTFOUND|EAI_AGAIN|EHOST|ENETUNREACH|socket/i.test([e.message, e.code, e.cause?.code].join(' '));
  }

  /* ---------------- sign-in by code ---------------- */
  let pin = null, pinTimer = null, pollingPin = false, linkRevision = 0;
  async function startLink() {
    const revision = ++linkRevision;
    const j = await req(PLEX_TV + '/api/v2/pins?strong=false', { method: 'POST' });
    if (linkRevision !== revision) throw Object.assign(new Error('Plex sign-in was replaced'), { status: 409 });
    pin = { id: j.id, code: j.code, expiresAt: Date.now() + (j.expiresIn || 900) * 1000 };
    clearInterval(pinTimer);
    pinTimer = setInterval(pollLink, 2000);
    return { code: pin.code, url: 'plex.tv/link', expiresIn: Math.round((pin.expiresAt - Date.now()) / 1000) };
  }
  async function pollLink() {
    if (!pin) return clearInterval(pinTimer);
    if (Date.now() > pin.expiresAt) { pin = null; return clearInterval(pinTimer); }
    if (pollingPin) return;
    const current = pin;
    pollingPin = true;
    try {
      const j = await req(PLEX_TV + '/api/v2/pins/' + current.id);
      if (pin !== current || !j.authToken) return;
      clearInterval(pinTimer); pin = null;
      resetAccount(j.authToken);
      log('linked to Plex');
      chooseServer().catch(function (e) { log('no server yet:', e.message); });
    } catch (e) {
      if (pin === current && e.status === 404) { pin = null; clearInterval(pinTimer); }
    } finally {
      pollingPin = false;
    }
  }

  /* ---------------- the server ----------------
   * Every address of the server is tried at once: on the home network (as plex.direct, and as plain http://<ip>:32400 in
   * case the router blocks plex.direct names), through the internet, and through Plex's relay. The best one that answers
   * within 5 s wins (home network > internet > relay). The relay works anywhere but is slow, so while on it, the home
   * addresses are tried again every 5 minutes. One search runs at a time; callers share it. */
  let choosing = null, recoverAfter = 0;
  function chooseServer(failed, cause) {
    if (!st.token) return Promise.reject(new Error('not linked'));
    if (failed && st.server && st.server !== failed) return Promise.resolve(st.server);
    if (choosing) return choosing;
    if (Date.now() < recoverAfter) return Promise.reject(cause || new Error('Plex server is temporarily unavailable'));
    const revision = accountRevision;
    const pending = findServer(st.token, st.server, failed, cause).then(server => {
      if (accountRevision !== revision) throw new Error('Plex account changed');
      const was = st.server;
      if (JSON.stringify(was) === JSON.stringify(server)) return was;
      st.server = server;
      save();
      if (was?.uri !== server.uri) log('server', server.name, server.local ? '(home network)' : server.relay ? '(Plex relay)' : '(internet)');
      return server;
    }).catch(err => {
      if (accountRevision === revision) recoverAfter = Date.now() + 2500;
      throw err;
    }).finally(() => { if (choosing === pending) choosing = null; });
    choosing = pending;
    return pending;
  }
  function probeAll(cands, token, expectedId) {
    return new Promise(function (resolve) {
      let pending = cands.length, best = null, done = false;
      const finish = function () { if (!done) { done = true; clearTimeout(timer); resolve(best); } };
      const timer = setTimeout(finish, 5000);
      if (!pending) return finish();
      cands.forEach(function (c) {
        req(c.uri + '/identity', { token: token, timeout: 4500 }).then(function (identity) {
          const id = identity.MediaContainer?.machineIdentifier || identity.machineIdentifier;
          if (id && expectedId && id !== expectedId) return;
          if (!best || c.rank < best.rank) best = c;
          if (c.rank === 0) finish();                    // nothing beats it
        }, function () {}).then(function () { if (--pending === 0) finish(); });
      });
    });
  }
  function connections(resource) {
    const seen = new Map();
    let lan = '';
    function add(raw, rank, local, relay) {
      let url;
      try { url = new URL(raw); } catch (_) { return; }
      if (!['http:', 'https:'].includes(url.protocol) || url.username || url.password || url.search || url.hash) return;
      const uri = url.href.replace(/\/+$/, '');
      if (!seen.has(uri) || seen.get(uri).rank > rank) seen.set(uri, { uri, rank, local, relay });
    }
    for (const c of resource.connections || []) {
      if (!c) continue;
      add(c.uri, c.relay ? 3 : c.local ? 0 : 2, !!c.local, !!c.relay);
      if (c.local && isIPv4(c.address || '')) {
        lan = lan || c.address;
        add('http://' + c.address + ':' + (c.port || 32400), 1, true, false);
      }
    }
    return { candidates: [...seen.values()], lan };
  }
  async function findServer(token, previous, failed, cause) {
    if (failed && netError(cause)) {
      const cached = Array.isArray(failed.candidates) ? failed.candidates : [];
      const direct = isIPv4(failed.lan || '') ? [{ uri: 'http://' + failed.lan + ':32400', rank: 1, local: true, relay: false }] : [];
      const repaired = opts.checkRoute && await opts.checkRoute();
      const routes = (cached.length ? cached : direct).filter(c => c.uri !== failed.uri);
      if (repaired && failed.local) routes.unshift({ uri: failed.uri, rank: 0, local: true, relay: false });
      const alternate = await probeAll(routes, failed.token, failed.id);
      if (alternate) return { ...failed, uri: alternate.uri, local: alternate.local, relay: alternate.relay };
    }
    const list = await req(CLIENTS + '/api/v2/resources?includeHttps=1&includeRelay=1', { token, timeout: 12000 });
    const servers = (Array.isArray(list) ? list : []).filter(r => r &&
      (!previous?.id || r.clientIdentifier === previous.id) && String(r.provides || '').split(',').includes('server'))
      .sort(function (a, b) { return (b.owned ? 1 : 0) - (a.owned ? 1 : 0); });
    for (const s of servers) {
      const { candidates, lan } = connections(s);
      const serverToken = s.accessToken || token;
      const routes = failed && failed.token === serverToken ? candidates.filter(c => c.uri !== failed.uri) : candidates;
      const best = await probeAll(routes, serverToken, s.clientIdentifier) ||
        (failed && await probeAll(candidates.filter(c => c.uri === failed.uri), serverToken, s.clientIdentifier));
      if (best) return { name: s.name, id: s.clientIdentifier, uri: best.uri, token: serverToken,
        local: best.local, relay: best.relay, lan, candidates };
    }
    throw new Error('no reachable Plex server on this account');
  }
  async function server() {
    if (!st.token) throw new Error('not linked');
    return st.server?.uri ? st.server : chooseServer();
  }
  async function pmsRequest(reader, p, o) {
    const revision = accountRevision;
    const s = await server();
    const run = async connection => {
      if (accountRevision !== revision) throw new Error('Plex account changed');
      const result = await reader(connection.uri + p, { ...o, token: connection.token });
      if (accountRevision !== revision) throw new Error('Plex account changed');
      return result;
    };
    try { return await run(s); }
    catch (e) {
      if (accountRevision !== revision || !([401, 403, 502, 503, 504].includes(e.status) || netError(e))) throw e;
      return run(await chooseServer(s, e));
    }
  }
  function pms(p, o) { return pmsRequest(req, p, o); }
  function pmsBin(p, o) { return pmsRequest(reqBin, p, o); }
  const recheck = setInterval(function () {
    if (st.token && st.server && !st.server.local) chooseServer().catch(function () {});
  }, 5 * 60000);
  if (recheck.unref) recheck.unref();

  /* ---------------- posters ----------------
   * The launcher gets /plex/img?src=<where the picture is>&w=&h= links. image() fetches each picture once, resized by the
   * Plex server (or the right size from TMDB's own image server), and keeps it in plex-cache/, so posters come up at once
   * the next time, even over the slow relay. Only the server's own /library/ pictures and the two poster sites are
   * fetched. */
  function imgLink(src, w, h) {
    if (!src) return '';
    return '/plex/img?src=' + encodeURIComponent(src) + '&w=' + w + '&h=' + h;
  }
  const IMG_SERVER = /^\/library\/[\w\/.:-]+$/;
  const IMG_TMDB = /^https:\/\/image\.tmdb\.org\/t\/p\/[a-z0-9]+\/[\w.-]+$/;
  const IMG_PLEX = /^https:\/\/(metadata-static\.plex\.tv|images\.plex\.tv)\/[\w\/.%-]+$/;
  const inflight = {};
  let active = 0, writes = 0;
  const waiting = [];
  function slot() { return new Promise(function (r) { if (active < 6) { active++; r(); } else waiting.push(r); }); }
  function free() { const w = waiting.shift(); if (w) w(); else active--; }
  function prune() {
    try {
      const names = fs.readdirSync(CACHE_DIR).filter(function (f) { return /\.jpg$/.test(f); });
      if (names.length <= 2500) return;      // before every file is looked at: that holds up the remote's keys
      const files = names.map(function (f) { const p = path.join(CACHE_DIR, f); return { p: p, t: fs.statSync(p).mtimeMs }; });
      files.sort(function (a, b) { return a.t - b.t; }).slice(0, files.length - 2000).forEach(function (f) { try { fs.unlinkSync(f.p); } catch (e) { /* gone */ } });
    } catch (e) { /* next time */ }
  }
  function num(v, lo, hi, d) { v = parseInt(v, 10); return isNaN(v) ? d : Math.max(lo, Math.min(hi, v)); }
  async function image(q) {
    const src = String(q.src || ''), w = num(q.w, 40, 1920, POSTER_W), h = num(q.h, 40, 1080, POSTER_H);
    const kind = IMG_SERVER.test(src) ? 'server' : IMG_TMDB.test(src) ? 'tmdb' : IMG_PLEX.test(src) ? 'plex' : '';
    if (!kind) throw Object.assign(new Error('not a picture Aurora fetches'), { status: 400 });
    const key = crypto.createHash('sha1').update(src + '|' + w + 'x' + h).digest('hex');
    const file = path.join(CACHE_DIR, key + '.jpg');
    if (fs.existsSync(file)) return file;
    if (inflight[key]) return inflight[key];
    inflight[key] = (async function () {
      await slot();
      try {
        let buf;
        if (kind === 'tmdb') {
          const size = w <= 342 ? 'w342' : w <= 780 ? 'w780' : 'w1280';
          buf = await reqBin(src.replace(/\/t\/p\/[a-z0-9]+\//, '/t/p/' + size + '/'), { headers: { Accept: 'image/*' }, timeout: 15000 });
        } else {
          buf = await pmsBin('/photo/:/transcode?width=' + w + '&height=' + h + '&minSize=1&upscale=1&url=' + encodeURIComponent(src), { timeout: 20000 });
        }
        if (!buf.length) throw new Error('empty picture');
        fs.mkdirSync(CACHE_DIR, { recursive: true });
        fs.writeFileSync(file + '.tmp', buf); fs.renameSync(file + '.tmp', file);
        if (++writes % 50 === 0) prune();
        return file;
      } finally { free(); delete inflight[key]; }
    })();
    return inflight[key];
  }

  /* Real posters for files that Plex has no metadata for: first from the user's own libraries that do have it (an episode
   * file of "Quiet Valley" gets the poster of the show "Quiet Valley"), then from Plex's search (cached in
   * plex-posters.json; a miss is asked again after a day). Without either, the frame from the file stays. */
  let posterCache = load(POSTERS_FILE), posterDirty = false, libIndex = null, libIndexAt = 0, libIndexing = null;
  function savePosters() {
    if (!posterDirty) return;
    posterDirty = false;
    try { fs.writeFileSync(POSTERS_FILE, JSON.stringify(posterCache)); } catch (e) { /* next time */ }
  }
  // An old index is used at once while a new one is built in the background (building it over the relay takes seconds)
  async function libraryIndex() {
    if (libIndex && Date.now() - libIndexAt < 10 * 60000) return libIndex;
    if (libIndex) { buildIndex().catch(function () {}); return libIndex; }
    return buildIndex();
  }
  function buildIndex() {
    if (libIndexing) return libIndexing;
    const pending = (async function () {
      const idx = { tv: {}, movie: {} };
      const secs = await sectionList();
      await Promise.all(secs.filter(function (d) { return !UNMATCHED.test((d.agent || '') + '://'); }).map(async function (d) {
        try {
          const j = await pms('/library/sections/' + d.key + '/all', { timeout: 20000 });
          ((j.MediaContainer && j.MediaContainer.Metadata) || []).forEach(function (m) {
            if (!m.thumb || UNMATCHED.test(m.guid || '')) return;
            const bucket = m.type === 'show' ? idx.tv : m.type === 'movie' ? idx.movie : null;
            if (!bucket) return;
            const hit = { thumb: m.thumb, title: m.title, year: m.year || 0 };
            keysFor(m.title).forEach(function (k) { if (!bucket[k]) bucket[k] = hit; });
            if (m.originalTitle) keysFor(m.originalTitle).forEach(function (k) { if (!bucket[k]) bucket[k] = hit; });
          });
        } catch (e) { log('library index:', d.title, e.message); }
      }));
      if (libIndexing === pending) { libIndex = idx; libIndexAt = Date.now(); }
      return idx;
    })().finally(() => { if (libIndexing === pending) libIndexing = null; });
    libIndexing = pending;
    return pending;
  }
  async function searchPoster(p) {
    const ck = (p.tv ? 'tv:' : 'movie:') + norm(p.name) + (p.year ? ':' + p.year : '');
    const c = posterCache[ck];
    // a miss is asked again after a day, and at once if it was recorded under the older, stricter rule (no v)
    if (c && (c.thumb || (c.v === 2 && Date.now() - c.at < 24 * 3600000))) return c.thumb ? c : null;
    let hit = null;
    try {
      const j = await req(DISCOVER + '/library/search?query=' + encodeURIComponent(p.name) + '&limit=8&searchTypes=' + (p.tv ? 'tv' : 'movies') +
        '&searchProviders=discover&includeMetadata=1', { token: st.token, timeout: 8000 });
      const want = p.tv ? 'show' : 'movie', key = norm(p.name);
      const results = ((j.MediaContainer && j.MediaContainer.SearchResults) || []).reduce(function (a, r) { return a.concat(r.SearchResult || []); }, [])
        .filter(function (r) { return r.Metadata && r.Metadata.type === want && r.Metadata.thumb; })
        .sort(function (a, b) { return (b.score || 0) - (a.score || 0); });
      const yearOk = function (m) { return !p.year || !m.year || Math.abs(m.year - p.year) <= 1; };
      // the same title (and year, when the file has one)...
      const same = results.filter(function (r) { return keysFor(r.Metadata.title).indexOf(key) >= 0 && yearOk(r.Metadata); })[0];
      // ...or a clear winner, as for a show filed under its Japanese name (0.88 against 0.57). Otherwise nothing: a wrong poster is worse than a frame.
      const top = results[0], second = results[1];
      const clear = top && (top.score || 0) >= 0.8 && (top.score || 0) - ((second && second.score) || 0) >= 0.2 && yearOk(top.Metadata);
      hit = same ? same.Metadata : clear ? top.Metadata : null;
    } catch (e) {
      if (netError(e)) return null;               // offline: ask again next time, don't remember a miss
    }
    posterCache[ck] = hit ? { thumb: hit.thumb, title: hit.title, year: hit.year || 0, at: Date.now(), v: 2 } : { thumb: '', at: Date.now(), v: 2 };
    posterDirty = true;
    return hit ? posterCache[ck] : null;
  }
  // Adds posters and readable names to items from libraries without metadata. Waits at most ~3 s for Plex's search; what
  // isn't found by then shows the frame now and its poster next time.
  async function decorate(list, raw) {
    const todo = [];
    raw.forEach(function (m, i) {
      if (!UNMATCHED.test(m.guid || '') || (m.type !== 'movie' && m.type !== 'episode' && m.type !== 'clip')) return;
      const file = m.Media && m.Media[0] && m.Media[0].Part && m.Media[0].Part[0] && m.Media[0].Part[0].file;
      const name = parseName(m.title);
      const fileName = parseName(file && path.basename(file));
      const p = name && name.tv ? name : fileName && fileName.tv ? fileName : name || fileName;
      if (!p || !p.name) return;
      const it = list[i];
      it.fileName = m.title;
      if (p.tv) { it.show = p.name; it.showYear = p.year; it.season = p.season; it.episode = p.episode; it.title = p.name; }
      else { it.title = p.name; it.year = it.year || p.year || null; }
      todo.push({ it: it, p: p });
    });
    if (!todo.length) return list;
    // 3 s at most for all of it (the library index on a first visit, then Plex's search)
    const deadline = Date.now() + 3000;
    const until = function (p) { return Promise.race([p, new Promise(function (r) { setTimeout(r, Math.max(0, deadline - Date.now())); })]); };
    let idx = null;
    try { idx = await until(libraryIndex()); } catch (e) { /* posters stay frames */ }
    const misses = [];
    todo.forEach(function (t) {
      const b = idx && (t.p.tv ? idx.tv : idx.movie);
      const hit = b && (b[norm(t.p.name)] || (t.p.year && b[norm(t.p.name + ' ' + t.p.year)]));
      if (hit) apply(t, hit, true); else misses.push(t);
    });
    function apply(t, hit, own) {
      t.it.poster = imgLink(hit.thumb, POSTER_W, POSTER_H);
      if (t.p.tv) t.it.show = hit.title; else { t.it.title = hit.title; t.it.year = hit.year || t.it.year; }
      if (t.p.tv) t.it.title = hit.title;
      t.it.matched = own ? 'library' : 'search';
    }
    if (misses.length && st.token) {
      const byKey = {};
      misses.forEach(function (t) { const k = (t.p.tv ? 'tv:' : 'm:') + norm(t.p.name) + ':' + (t.p.year || ''); (byKey[k] = byKey[k] || []).push(t); });
      const groups = Object.keys(byKey).map(function (k) { return byKey[k]; });
      let next = 0;
      const worker = async function () {
        while (next < groups.length) {
          const g = groups[next++];
          const hit = await searchPoster(g[0].p);
          if (hit) g.forEach(function (t) { apply(t, hit, false); });
        }
      };
      await until(Promise.all([worker(), worker(), worker(), worker()]).then(savePosters));
    }
    return list;
  }

  /* After aurorad starts, the first page of every library is looked through once and its posters fetched into the cache, so
   * the Plex tab opens with its posters already on the TV (only pictures not yet cached are fetched). */
  const warm = setTimeout(async function () {
    if (!st.token) return;
    try {
      const secs = await sections();
      for (const d of secs.concat([{ key: 'ondeck' }])) {
        const r = d.key === 'ondeck' ? await ondeck() : await items({ section: d.key, start: 0, size: 60 });
        await Promise.all(r.items.map(function (it) {
          const q = /[?&]src=([^&]+)&w=(\d+)&h=(\d+)/.exec(it.poster || '');
          return q ? image({ src: decodeURIComponent(q[1]), w: q[2], h: q[3] }).catch(function () {}) : null;
        }));
      }
      log('posters ready for', secs.length, 'libraries');
    } catch (e) { log('poster warm-up stopped:', e.message); }
  }, 60000);
  if (warm.unref) warm.unref();

  /* ---------------- library ---------------- */
  function item(m) {
    const show = m.type === 'show', ep = m.type === 'episode';
    // the poster of the film or show; an episode shows its show's poster, not a frame of the episode
    const poster = ep ? (m.grandparentThumb || m.parentThumb || m.thumb) : m.type === 'season' ? (m.thumb || m.parentThumb) : m.thumb;
    return {
      key: m.ratingKey, type: m.type, title: m.title, year: m.year || null,
      show: ep ? m.grandparentTitle : undefined, season: ep ? m.parentIndex : undefined, episode: ep ? m.index : undefined,
      summary: m.summary || '', duration: m.duration || 0, offset: m.viewOffset || 0,
      watched: show ? (m.leafCount && m.viewedLeafCount >= m.leafCount) : !!m.viewCount,
      left: show ? Math.max(0, (m.leafCount || 0) - (m.viewedLeafCount || 0)) : undefined,
      poster: imgLink(poster, POSTER_W, POSTER_H),
      art: imgLink(m.art || m.grandparentArt, 1280, 720),
      still: ep ? imgLink(m.thumb, 480, 270) : undefined
    };
  }
  let sectionCache = null, sectionAt = 0, sectionRead = null;
  function sectionList() {
    if (sectionCache && Date.now() - sectionAt < 5 * 60000) return Promise.resolve(sectionCache);
    if (sectionRead) return sectionRead;
    const pending = pms('/library/sections').then(j => {
      const list = (j.MediaContainer?.Directory || []).filter(d => d.type === 'movie' || d.type === 'show')
        .map(d => ({ key: d.key, title: d.title, type: d.type, agent: d.agent || '' }));
      if (sectionRead === pending) { sectionCache = list; sectionAt = Date.now(); }
      return list;
    }).finally(() => { if (sectionRead === pending) sectionRead = null; });
    sectionRead = pending;
    return pending;
  }
  // Libraries with "torrent" in their name come first (the films one, then the shows one), then the others in the server's order
  async function sections() {
    const list = await sectionList();
    // The owner's order: Torrent, TV Torrent, Torrent Movie(s), TV Shows, Movies, then any other library
    const rank = function (d) {
      const t = d.title.toLowerCase().replace(/[^a-z]+/g, ' ').trim();
      if (/^torrents?$/.test(t)) return 0;
      if (/\btv\b/.test(t) && /torrent/.test(t)) return 1;
      if (/torrent/.test(t) && /movie|film/.test(t)) return 2;
      if (/torrent/.test(t)) return 3;
      if (/^tv shows?$|^shows?$|^tv$/.test(t)) return 4;
      if (/^movies?$|^films?$/.test(t)) return 5;
      return 6;
    };
    return list.map(function (d, i) { return { d: d, i: i }; })
      .sort(function (a, b) { return rank(a.d) - rank(b.d) || a.i - b.i; })
      .map(function (x) { return { key: x.d.key, title: x.d.title, type: x.d.type }; });
  }
  async function items(q) {
    const start = Math.max(0, parseInt(q.start, 10) || 0), size = Math.min(120, Math.max(1, parseInt(q.size, 10) || 60));
    if (!/^\d+$/.test(String(q.section || ''))) throw Object.assign(new Error('section must be a number'), { status: 400 });
    const section = (await sectionList()).find(d => String(d.key) === String(q.section));
    if (section && /torrent/i.test(section.title) && section.type === 'movie') {
      if (q.fresh === '1' && !start) torrentCache.delete(q.section);     // the PC was just asked to look for new files
      const result = await torrentLibrary(q.section);
      return { total: result.cards.length, items: result.cards.slice(start, start + size) };
    }
    const j = await pms('/library/sections/' + q.section + '/all?sort=addedAt:desc&X-Plex-Container-Start=' + start + '&X-Plex-Container-Size=' + size, { timeout: 20000 });
    const mc = j.MediaContainer || {}, raw = mc.Metadata || [];
    return { total: mc.totalSize || raw.length, items: await decorate(raw.map(item), raw) };
  }
  /* A name searched in every library of films and shows. A show grouped from file names is found by its own name, as its
     library shows it; a title that lies in two libraries comes once. */
  async function search(q) {
    // A name is compared without its leading "the", so that word finds nothing by itself.
    const typed = String(q.query || '').slice(0, 80).split(/\s+/).map(norm).filter(Boolean);
    const words = typed.some(w => w !== 'the') ? typed.filter(w => w !== 'the') : typed;
    if (!words.length) return { total: 0, items: [] };
    const found = [], seen = new Set(), shows = new Map();
    const lists = await Promise.all((await sections()).map(async s => {
      try {
        if (/torrent/i.test(s.title) && s.type === 'movie') return (await torrentLibrary(s.key)).cards.map(card => ({ ...card, section: s.key }));
        const j = await pms('/library/sections/' + s.key + '/all?title=' + encodeURIComponent(String(q.query).trim().slice(0, 80)) + '&X-Plex-Container-Start=0&X-Plex-Container-Size=40', { timeout: 15000 });
        const raw = j.MediaContainer?.Metadata || [];
        return await decorate(raw.map(item), raw);
      } catch (e) { log('search', s.title, 'failed:', e.message); return null; }
    }));
    if (lists.every(list => !list)) throw new Error('The PC did not answer');
    for (const it of lists.flatMap(list => list || [])) {
      const name = norm(it.show || it.title);
      if (!words.every(w => name.includes(w))) continue;
      if (it.type === 'torrentShow' || it.type === 'show') {
        // The same show unless both say another year: two shows can have one name.
        const years = shows.get(name) || [];
        if (years.some(y => !y || !it.year || y === Number(it.year))) continue;
        shows.set(name, [...years, Number(it.year) || 0]);
      } else {
        const once = name + ':' + (it.year || it.key);
        if (seen.has(once)) continue;
        seen.add(once);
      }
      found.push(it);
    }
    const start = q => norm(q.show || q.title).startsWith(words.join('')) ? 0 : 1;
    found.sort((a, b) => start(a) - start(b));
    const items = found.slice(0, 120);
    return { total: items.length, items };
  }
  const torrentCache = new Map();
  async function torrentLibrary(section) {
    const cached = torrentCache.get(section);
    if (cached && Date.now() - cached.at < 90000) return cached.data;
    const data = (async function () {
      const result = await pms('/library/sections/' + section + '/all?sort=addedAt:desc', { timeout: 20000 });
      const raw = (result.MediaContainer && result.MediaContainer.Metadata) || [];
      const list = await decorate(raw.map(item), raw);
      const groups = new Map(), cards = [];
      for (const it of list) {
        if (!it.show || it.season == null) { cards.push(it); continue; }
        const id = norm(it.show) + ':' + (it.showYear || '');
        let group = groups.get(id);
        if (!group) {
          const card = { type: 'torrentShow', key: id, title: it.show, year: it.showYear, poster: it.poster, art: it.art, left: 0 };
          group = { card: card, items: [] };
          cards.push(card);
          groups.set(id, group);
        }
        group.items.push(it);
        if (!it.watched) group.card.left++;
      }
      for (const group of groups.values()) {
        group.items.sort((a, b) => a.season - b.season || (a.episode || 0) - (b.episode || 0));
        const poster = group.items.find(it => it.matched && it.poster);
        if (poster) group.card.poster = poster.poster;
        group.card.watched = group.card.left === 0;
      }
      return { cards, groups };
    })();
    torrentCache.set(section, { at: Date.now(), data });
    try { return await data; }
    catch (error) {
      if (torrentCache.get(section)?.data === data) torrentCache.delete(section);
      throw error;
    }
  }
  async function ondeck() {
    const j = await pms('/library/onDeck', { timeout: 20000 });
    const raw = (j.MediaContainer && j.MediaContainer.Metadata) || [];
    return { items: await decorate(raw.map(item), raw) };
  }
  async function episodes(q) {
    if (q.group && /^\d+$/.test(String(q.section || ''))) {
      const section = (await sectionList()).find(d => String(d.key) === String(q.section));
      if (!section || !/torrent/i.test(section.title) || section.type !== 'movie') {
        throw Object.assign(new Error('not a Torrent library'), { status: 400 });
      }
      const group = (await torrentLibrary(q.section)).groups.get(q.group);
      const list = group ? group.items : [];
      return { items: list, next: Math.max(0, list.findIndex(e => !e.watched)) };
    }
    if (!/^\d+$/.test(String(q.show || ''))) throw Object.assign(new Error('show must be a number'), { status: 400 });
    const j = await pms('/library/metadata/' + q.show + '/allLeaves', { timeout: 20000 });
    const list = ((j.MediaContainer && j.MediaContainer.Metadata) || []).map(item);
    // The specials come last.
    const proper = list.findIndex(function (e) { return !e.watched && e.season > 0; });
    const next = proper < 0 ? list.findIndex(function (e) { return !e.watched; }) : proper;
    return { items: list, next: next < 0 ? 0 : next };
  }

  // PlxNative resolves rating keys against its own signed-in account. Scope the key to Aurora's server.
  async function nativeLink(q) {
    const key = String(q.key || '');
    if (!/^\d{1,20}$/.test(key)) throw Object.assign(new Error('key must be a number'), { status: 400 });
    const s = await server();
    if (!s.id) throw Object.assign(new Error('Plex server identity is unavailable'), { status: 409 });
    // aurora.returnOnStop (2.5.3, native/pc-return.patch): when its film ends the PC player quits and Aurora is back,
    // and until the film is up its screen stays black (no PC player Home in between).
    return { plex: { server: s.id, ratingKey: key, action: q.action === 'open' ? 'open' : 'play' }, aurora: { returnOnStop: true } };
  }

  /* ---------------- playback ---------------- */
  function canDirectPlay(media) {
    if (!media) return false;
    return DIRECT_CONTAINERS.indexOf(String(media.container || '').toLowerCase()) >= 0 &&
      DIRECT_VIDEO.indexOf(String(media.videoCodec || '').toLowerCase()) >= 0 &&
      DIRECT_AUDIO.indexOf(String(media.audioCodec || '').toLowerCase()) >= 0;
  }
  function dolbyVision(media, part) {
    const video = ((part && part.Stream) || []).find(track => Number(track.streamType) === 1) || {};
    const fields = [video.displayTitle, video.extendedDisplayTitle, video.videoDynamicRange, media && media.videoProfile, media && media.videoDynamicRange];
    const profile = Number(video.DOVIProfile || video.doviProfile || video.dvProfile || media?.DOVIProfile) || null;
    const isDolby = [video.DOVIPresent, video.doviPresent, media?.DOVIPresent].some(value => value === true || Number(value) === 1) ||
      fields.some(value => /dolby\s*vision|\bdovi\b|\b(?:dvhe|dvh1)\b/i.test(String(value || '')));
    return profile || isDolby ? { profile: profile } : null;
  }
  function hlsUrl(s, key, offsetSec, session, playback) {
    playback = playback || {};
    const quality = playback.quality || VIDEO_QUALITY[s.relay ? 2 : 0];
    const burn = !!playback.subtitleId;
    const convert = quality.id !== 'original' || burn;
    const p = new URLSearchParams({
      path: '/library/metadata/' + key, mediaIndex: '0', partIndex: '0', protocol: 'hls', fastSeek: '1',
      directPlay: '0', directStream: convert || s.relay ? '0' : '1', directStreamAudio: '0', videoQuality: s.relay ? '60' : '100',
      subtitleSize: String(playback.subtitleSize || 100),
      audioBoost: '100', location: s.local ? 'lan' : 'wan',
      offset: String(Math.max(0, Math.floor(offsetSec || 0))), session: session, 'X-Plex-Session-Identifier': session,
      'X-Plex-Client-Identifier': st.clientId, 'X-Plex-Product': 'Plex Web', 'X-Plex-Platform': 'Chrome', 'X-Plex-Device': 'webOS',
      'X-Plex-Token': s.token
    });
    if (quality.bitrate) {
      p.set('maxVideoBitrate', String(quality.bitrate));
      p.set('videoResolution', quality.resolution);
    }
    p.set('subtitleStreamID', burn ? playback.subtitleId : '0');
    p.set('subtitles', burn ? 'burn' : 'none');
    if (playback.audioId) p.set('audioStreamID', playback.audioId);
    return s.uri + '/video/:/transcode/universal/start.m3u8?' + p.toString();
  }
  function tracks(part, type) {
    return ((part && part.Stream) || []).filter(function (track) {
      return +track.streamType === type && /^[1-9]\d*$/.test(String(track.id));
    }).map(function (track, index) {
      const language = track.language || track.languageTag || track.languageCode;
      const label = track.extendedDisplayTitle || track.displayTitle || track.title || language || 'Track ' + (index + 1);
      const code = String(track.languageCode || track.languageTag || '').toLowerCase();
      const english = /^en(?:g|glish)?(?:$|[-_ ])/i.test(code || language || '');
      return { id: String(track.id), label: label, code: code, english: english,
        text: type === 3 && TEXT_SUBTITLES.test(track.codec || ''), selected: track.selected === true || Number(track.selected) === 1 };
    });
  }
  async function play(q, options) {
    if (!/^\d+$/.test(String(q.key || ''))) throw Object.assign(new Error('key must be a number'), { status: 400 });
    options = options || {};
    const j = await pms('/library/metadata/' + q.key + '?includeChapters=1&includeMarkers=1', { timeout: 20000 });
    let s = await server();
    const m = ((j.MediaContainer && j.MediaContainer.Metadata) || [])[0];
    if (!m) throw Object.assign(new Error('not found'), { status: 404 });
    const media = (m.Media || [])[0], part = media && (media.Part || [])[0];
    if (!part || !/^\/library\/parts\//.test(part.key || '')) throw Object.assign(new Error('no playable file'), { status: 404 });
    const dv = dolbyVision(media, part);
    if (dv && s.id && options.preferNativeDolbyVision === true && (!options.quality || options.quality === 'original')) {
      return { native: { plex: { server: s.id, ratingKey: String(m.ratingKey), action: 'play' } }, dolbyVision: dv };
    }
    const audio = tracks(part, 2), subtitles = tracks(part, 3);
    const qualities = s.relay ? VIDEO_QUALITY.slice(2) : VIDEO_QUALITY;
    const quality = qualities.find(function (entry) { return entry.id === options.quality; }) || qualities[0];
    const subtitleSize = Number.isInteger(options.subtitleSize) && options.subtitleSize >= 25 && options.subtitleSize <= 200
      ? options.subtitleSize : 100;
    const currentAudio = audio.find(function (track) { return track.selected; }) || audio[0];
    const preferredAudio = options.audioLanguage === 'default' ? currentAudio : audio.find(function (track) {
      return options.audioLanguage && options.audioLanguage !== 'eng' ? track.code === options.audioLanguage : track.english;
    }) || currentAudio;
    const currentSubtitle = subtitles.find(function (track) { return track.selected; });
    const preferredSubtitle = options.subtitleLanguage === 'off' ? undefined : options.subtitleLanguage && options.subtitleLanguage !== 'default'
      ? subtitles.find(track => track.code === options.subtitleLanguage) : currentSubtitle;
    const audioId = options.audioId === undefined ? (preferredAudio ? preferredAudio.id : '') : String(options.audioId);
    const subtitleId = options.subtitleId === undefined ? (preferredSubtitle ? preferredSubtitle.id : '0') : String(options.subtitleId);
    const selectedSubtitle = subtitles.find(track => track.id === subtitleId);
    const burnSubtitle = selectedSubtitle && !selectedSubtitle.text ? subtitleId : '';
    const selection = new URLSearchParams();
    if ((audioId || audio.length) && !audio.some(function (track) { return track.id === audioId; })) {
      throw Object.assign(new Error('unknown audio track'), { status: 400 });
    }
    if (currentAudio && currentAudio.id !== audioId) {
      selection.set('audioStreamID', audioId);
    }
    if (subtitleId !== '0' && !selectedSubtitle) throw Object.assign(new Error('unknown subtitle track'), { status: 400 });
    if ((burnSubtitle || (options.subtitleId === '0' && currentSubtitle && !currentSubtitle.text)) &&
        subtitleId !== (currentSubtitle ? currentSubtitle.id : '0')) selection.set('subtitleStreamID', subtitleId);
    if (selection.size) {
      if (!/^\d+$/.test(String(part.id))) throw Object.assign(new Error('track selection is unavailable'), { status: 409 });
      // Plex remembers each user's chosen track on the media part.
      await pms('/library/parts/' + part.id + '?' + selection.toString(), { method: 'PUT', timeout: 10000 });
      s = await server();
    }
    const session = crypto.randomBytes(8).toString('hex');
    const offset = (m.viewOffset || 0) / 1000;
    let title = m.type === 'episode' ? m.grandparentTitle + ' · S' + m.parentIndex + ' E' + m.index + ' · ' + m.title : m.title;
    if (UNMATCHED.test(m.guid || '')) {
      const p = parseName(m.title);
      if (p && p.tv && p.season) title = p.name + ' · S' + p.season + (p.episode ? ' E' + p.episode : '');
      else if (p && p.name) title = p.name + (p.year ? ' (' + p.year + ')' : '');
    }
    const directUrl = new URL(part.key, s.uri);
    directUrl.searchParams.set('X-Plex-Token', s.token);
    const container = String(media?.container || '').toLowerCase();
    // webOS can play Dolby Vision in ISOBMFF and MPEG-TS. MKV can look like SDR
    // or show the Profile 5 colors incorrectly, so it needs the native engine or Plex conversion.
    const supportsDirect = dv
      ? /^(mp4|m4v|mov|mpegts|mpegtsraw|ts|m2ts)$/.test(container) &&
        ['hevc', 'h265', 'av1'].includes(String(media?.videoCodec || '').toLowerCase()) &&
        DIRECT_AUDIO.includes(String(media?.audioCodec || '').toLowerCase())
      : canDirectPlay(media);
    const chapters = (m.Chapter || []).filter(c => Number.isFinite(+c.startTimeOffset) && +c.startTimeOffset >= 0)
      .map((c, i) => ({ at: +c.startTimeOffset / 1000, title: c.tag || 'Chapter ' + (i + 1) }));
    const markers = (m.Marker || []).filter(c => ['intro', 'credits'].includes(c.type) && +c.endTimeOffset > +c.startTimeOffset)
      .map(c => ({ type: c.type, start: +c.startTimeOffset / 1000, end: +c.endTimeOffset / 1000 }));
    return {
      key: m.ratingKey, title: title,
      duration: m.duration || (media && media.duration) || 0, offset: offset, session: session, relay: !!s.relay,
      // a whole file does not fit through the relay: the server converts it instead
      direct: quality.id === 'original' && !burnSubtitle && (!audio.length || audioId === audio[0].id)
        && supportsDirect && !s.relay ? directUrl.toString() : null,
      hls: hlsUrl(s, m.ratingKey, offset, session, { quality: quality, subtitleId: burnSubtitle, subtitleSize: subtitleSize, audioId: audioId }),
      audio: audio, subtitles: subtitles, qualities: qualities.map(function (entry) { return { id: entry.id, label: entry.label }; }),
      settings: { audioId: audioId, subtitleId: subtitleId, quality: quality.id, subtitleSize: subtitleSize },
      media: media ? { container: media.container, video: media.videoCodec, audio: media.audioCodec, resolution: media.videoResolution } : null,
      dolbyVision: dv, chapters: chapters, markers: markers
    };
  }
  async function subtitle(q, body) {
    const key = String(q.key || ''), id = String(body && body.id || '');
    if (!/^\d+$/.test(key) || !/^\d+$/.test(id)) throw Object.assign(new Error('invalid subtitle'), { status: 400 });
    const meta = await pms('/library/metadata/' + key);
    const movie = (meta.MediaContainer?.Metadata || [])[0];
    const track = movie?.Media?.[0]?.Part?.[0]?.Stream?.find(t => +t.streamType === 3 && String(t.id) === id);
    if (!track || !TEXT_SUBTITLES.test(track.codec || '')) throw Object.assign(new Error('text subtitle is unavailable'), { status: 404 });
    const params = new URLSearchParams({ path: '/library/metadata/' + key, mediaIndex: '0', partIndex: '0',
      subtitleStreamID: id, subtitles: 'sidecar', advancedSubtitles: 'text' });
    const sidecar = new RegExp('^/library/streams/' + id + '(?:\\.[a-z0-9]+)?$', 'i').test(track.key || '');
    const route = sidecar ? '/library/streams/' + id + '.srt?format=srt&encoding=utf-8'
      : '/video/:/transcode/universal/subtitles?' + params.toString();
    const res = await pmsRequest(fetchOk, route, { timeout: 20000 });
    const chunks = [];
    let size = 0;
    for await (const chunk of res.body || []) {
      size += chunk.length;
      if (size > 2 * 1024 * 1024) throw Object.assign(new Error('subtitle too large'), { status: 413 });
      chunks.push(chunk);
    }
    return { text: Buffer.concat(chunks).toString('utf8') };
  }
  // Where the user is, so Plex shows "continue watching" and marks things watched
  async function progress(b) {
    if (!b || !/^\d+$/.test(String(b.key || ''))) throw Object.assign(new Error('key must be a number'), { status: 400 });
    const state = ['playing', 'paused', 'stopped'].indexOf(b.state) >= 0 ? b.state : 'playing';
    const time = Math.max(0, Math.round(+b.time || 0)), duration = Math.max(0, Math.round(+b.duration || 0));
    await pms('/:/timeline?ratingKey=' + b.key + '&key=' + encodeURIComponent('/library/metadata/' + b.key) +
      '&state=' + state + '&time=' + time + '&duration=' + duration + '&identifier=com.plexapp.plugins.library', { timeout: 6000 });
    if (state === 'stopped' && duration && time / duration > 0.92) {
      await pms('/:/scrobble?identifier=com.plexapp.plugins.library&key=' + b.key, { timeout: 6000 });
      return { ok: true, watched: true };
    }
    return { ok: true };
  }

  async function status() {
    return { linked: !!st.token, linking: pin ? { code: pin.code, url: 'plex.tv/link' } : null,
      server: st.server ? { name: st.server.name, local: st.server.local, relay: st.server.relay, lan: st.server.lan || '' } : null };
  }

  function clearLibraries() {
    sectionCache = null; sectionRead = null;
    libIndex = null; libIndexing = null;
    torrentCache.clear();
  }
  function resetAccount(token) {
    accountRevision++;
    st.token = token; st.server = null; choosing = null; recoverAfter = 0;
    clearLibraries();
    save();
  }

  // [httpStatus, body]
  async function handle(name, q, body) {
    try {
      switch (name) {
        case 'status': return [200, await status()];
        case 'link': return [200, await startLink()];
        case 'unlink':
          linkRevision++; pin = null; clearInterval(pinTimer);
          resetAccount(null);
          return [200, { ok: true }];
        case 'sections': return [200, { sections: await sections() }];
        case 'items': return [200, await items(q)];
        case 'search': return [200, await search(q)];
        case 'ondeck': return [200, await ondeck()];
        case 'episodes': return [200, await episodes(q)];
        case 'native': return [200, await nativeLink(q)];
        case 'play': return [200, await play(q, body)];
        case 'subtitle': return [200, await subtitle(q, body)];
        case 'progress': return [200, await progress(body)];
        // "Sync library" in the control center: the server scans every library for new files
        case 'refresh':
          await pms('/library/sections/all/refresh', { timeout: 15000 });
          clearLibraries();
          log('library scan started');
          return [200, { ok: true }];
        default: return [404, { error: 'unknown' }];
      }
    } catch (e) {
      if (/not linked/.test(e.message)) return [409, { error: 'not linked' }];
      log(name, 'failed:', e.message);
      return [e.status && e.status < 500 ? e.status : 502, { error: e.message }];
    }
  }

  return { handle: handle, image: image, canDirectPlay: canDirectPlay, hlsUrl: hlsUrl, item: item, _state: function () { return st; } };
}

module.exports = create;
create.parseName = parseName;
create.norm = norm;
