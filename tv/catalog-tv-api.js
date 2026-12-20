'use strict';
/* The TV menu's "Watched API" mode (2.6.3, the owner's choice in the TV menu's Settings → Connection). watched.cx's app API
 * (the JSON its TV apps use: /api/tvapp/v1/...) instead of reading the website's pages. The owner supplied its
 * description (an OpenAPI file recovered from the Watched Fire TV app 1.0.17). Only the public catalog and playback calls
 * are used; no account, device session or sign-in. Results come back in the same shapes as tv/catalog-tv.js's page
 * reader, so the TV menu does not care which one answered. Playback: /play lists the servers, /server resolves one; a
 * direct source plays in Aurora's own player, anything else falls back to Aurora TV Player (the website). */
const https = require('https');

const HOSTS = ['watched.cx', 'www.watched.cx'];
const API = '/api/tvapp/v1';
const AGENT = 'Aurora/2.6.3 (webOS TV)';
const str = x => typeof x === 'string' ? x : '';
const img = v => /^https:\/\/[\w.-]+\/[^\s"'<>]+$/.test(str(v)) ? v : '';
const idOf = x => Number.isSafeInteger(x) && x > 0 ? x : 0;

function request(host, path, body, timeout = 14500) {
  return new Promise((resolve, reject) => {
    const data = body ? Buffer.from(JSON.stringify(body)) : null;
    const req = https.request({ host, path, method: data ? 'POST' : 'GET', family: 4, headers: Object.assign(
      { 'User-Agent': AGENT, 'Accept': 'application/json', 'Cache-Control': 'no-cache' },
      data ? { 'Content-Type': 'application/json', 'Content-Length': data.length, 'X-Watched-Provider-Routes': '1' } : {}) }, res => {
      let text = '';
      res.setEncoding('utf8');
      res.on('data', s => { text += s; if (text.length > 4e6) req.destroy(Error('Answer too large')); });
      res.on('end', () => {
        let json = null;
        try { json = JSON.parse(text); } catch (_) { /* not JSON */ }
        if (res.statusCode >= 200 && res.statusCode < 300 && json) resolve(json);
        else reject(Error((json && str(json.error)) || 'HTTP ' + res.statusCode));
      });
      res.on('error', reject);
    });
    const timer = setTimeout(() => req.destroy(Error('Connection timed out')), timeout);
    req.on('close', () => clearTimeout(timer));
    req.on('error', reject);
    if (data) req.write(data);
    req.end();
  });
}

// An app API title → the catalog's card.
function card(t) {
  const id = idOf(t && t.id), type = t && (t.type === 'movie' || t.type === 'tv') ? t.type : '';
  if (!id || !type || !str(t.title)) return null;
  const meta = Array.isArray(t.meta) ? t.meta.filter(m => typeof m === 'string') : [];
  const year = /^\d{4}$/.test(str(t.year)) ? t.year : (meta.find(m => /^\d{4}$/.test(m)) || '');
  const genres = meta.filter(m => m !== year && !/^(series|film|movie|tv)$/i.test(m)).slice(0, 4);
  return { key: type + '-' + id, title: { english: t.title, original: t.title }, format: type === 'tv' ? 'Series' : 'Movie',
    cover: img(t.poster), banner: img(t.backdrop), logo: img(t.logo), season_year: year,
    description: str(t.overview).slice(0, 1350), average_score: 0, votes: 0, genres, language: '', can_watch: true };
}
const cards = list => (Array.isArray(list) ? list : []).map(card).filter(Boolean);
function key(q) {
  const m = /^(movie|tv)-([1-9]\d{0,9})$/.exec(str(q.id));
  if (!m) throw Error('Invalid selection');
  return { type: m[1], id: +m[2] };
}
// Search filters the app API accepts (checked 2026-12-16): type movies|shows, genre as a lower-case name, year, sort
// rating|newest|popular, provider as a TMDB watch-provider number. Anything it refuses falls back to the page reader.
const SORTS = { 'Top rated': 'rating', 'Newest': 'newest' };
const NAMES = { netflix: 'Netflix', prime: 'Prime Video', disney: 'Disney+', hbomax: 'HBO Max', hulu: 'Hulu', paramount: 'Paramount+',
  apple: 'Apple TV+', peacock: 'Peacock', starz: 'Starz', amc: 'AMC+', discovery: 'Discovery+', crunchyroll: 'Crunchyroll' };
const PROVIDERS = { netflix: 8, prime: 9, disney: 337, hbomax: 1899, hulu: 15, paramount: 531, apple: 350, peacock: 386, starz: 43, amc: 526, discovery: 520, crunchyroll: 283 };

// Each request gets one time budget for all its calls (the catalog worker gives up on the whole worker after 62 s, and
// the page reader still needs time when the API fails).
const BUDGET = { play: 20000, detail: 25000, counts: 12000 };
async function read(q, ask = request) {
  let error;
  const deadline = Date.now() + (BUDGET[q.kind] || 15000);
  for (const host of new Set([q.host, ...HOSTS].filter(h => HOSTS.includes(h)))) {
    const get = (path, body) => {
      const left = deadline - Date.now();
      if (left < 1000) throw Error('The Watched API is too slow');
      return ask(host, path, body, Math.min(14500, left));
    };
    try { return Object.assign({ host }, await answer(q, get)); }
    catch (err) { error = err; if (q.single || q.kind === 'play' || Date.now() > deadline - 1000 || /isn't on watched|Invalid/.test(err.message)) break; }
  }
  throw error || Error('No site available');
}

async function answer(q, get) {
  switch (q.kind) {
    case 'home': {
      const d = await get(API + '/home');
      const trending = cards(d.hero);
      const rows = (Array.isArray(d.rails) ? d.rails : []).map(r => ({ title: str(r && r.title), items: cards(r && r.items) }))
        .filter(r => r.title && r.items.length);
      if (!trending.length || !rows.length) throw Error('No catalog');
      // The API has no list of services: the ones its search knows, by name (the TV menu shows a name without a logo).
      return { trending, rows, providers: Object.keys(PROVIDERS).map(key => ({ key, name: NAMES[key], logo: '' })) };
    }
    case 'movies': case 'shows': case 'provider': {
      const p = new URLSearchParams();
      if (q.kind !== 'provider') p.set('type', q.kind === 'shows' ? 'shows' : 'movies');
      if (q.kind === 'provider') { if (!PROVIDERS[q.provider]) throw Error('Not available from the Watched API'); p.set('provider', PROVIDERS[q.provider]); }
      if (str(q.genre)) p.set('genre', q.genre.toLowerCase().replace(/ & /g, '-').replace(/\s+/g, '-').slice(0, 40));
      if (/^(19|20)\d\d$/.test(str(q.year))) p.set('year', q.year);
      if (q.sort && !SORTS[q.sort]) throw Error('Not available from the Watched API');
      if (SORTS[q.sort]) p.set('sort', SORTS[q.sort]);
      const d = await get(API + '/search?' + p), results = cards(d.items);
      // A filter the API does not know comes back empty: let the page reader answer that one.
      if (!results.length && (q.genre || q.year || q.sort)) throw Error('No results from the Watched API');
      return { results, name: '' };
    }
    case 'counts': case 'detail': {
      const { type, id } = key(q);
      const d = await get(API + '/title/' + type + '/' + id);
      const a = card(d.title);
      if (!a || a.key !== q.id) throw Error('Title details unavailable');
      const seasons = (Array.isArray(d.seasons) ? d.seasons : [])
        .filter(s => Number.isInteger(s && s.number) && Number.isInteger(s.count) && s.count > 0 && s.count <= 5000)
        .map(s => ({ n: s.number, name: str(s.name), count: s.count }));
      a.episodeCount = seasons.reduce((n, s) => n + s.count, 0);
      if (q.kind === 'counts') return { episodeCount: a.episodeCount };
      const credits = (Array.isArray(d.credits) ? d.credits : []).filter(c => typeof c === 'string');
      const castLine = credits.find(c => /^cast:/i.test(c));
      a.cast = castLine ? castLine.replace(/^cast:\s*/i, '').split(/,\s*/).filter(Boolean).slice(0, 12) : [];
      // The API names the cast but has no photos or roles: the title page shows them as cards with initials.
      a.people = a.cast.map(name => ({ name, role: '', photo: '' }));
      if (str(d.genre) && !a.genres.length) a.genres = [d.genre];
      a.relations = cards(d.similar);
      a.rated = str(d.rating);
      a.extent = str(d.extent);
      const length = /^(?:(\d{1,2})h)?\s*(?:(\d{1,2})m)?$/.exec(a.extent.trim());
      if (type === 'movie' && length && (length[1] || length[2])) a.runtime = (+length[1] || 0) * 60 + (+length[2] || 0);
      if (type === 'movie') { a.season = 1; return { title: a, seasons, episodes: [{ n: 1, t: a.title.english, play: true }] }; }
      const wanted = Number.isInteger(+q.season) && q.season !== null && q.season !== undefined ? +q.season : seasons[0]?.n ?? 1;
      a.season = seasons.some(s => s.n === wanted) ? wanted : seasons[0]?.n ?? wanted;
      const episodes = [], have = new Set();
      for (let page = 1, pages = 1; page <= pages && page <= 8; page++) {
        let s;
        try { s = await get(API + '/title/tv/' + id + '/season/' + a.season + '?page=' + page); }
        catch (err) { if (page === 1) throw err; break; }     // later pages: keep what came, the rest as plain numbers
        pages = Number.isInteger(s.pages) && s.pages > 0 ? s.pages : 1;
        for (const e of Array.isArray(s.episodes) ? s.episodes : []) {
          if (!Number.isInteger(e && e.number) || e.number < 0 || have.has(e.number)) continue;
          have.add(e.number);
          episodes.push({ n: e.number, t: str(e.title), runtime: Number.isInteger(e.runtime) && e.runtime > 0 ? e.runtime : undefined,
            still: img(e.still), overview: str(e.overview).slice(0, 420), play: true });
        }
      }
      // A season longer than the pages read (or a page that failed): the rest as numbers, like the page reader.
      const count = (seasons.find(s => s.n === a.season) || {}).count || 0;
      for (let n = 1; n <= Math.min(count, 2500); n++) if (!have.has(n)) episodes.push({ n, t: 'Episode ' + n, play: true });
      episodes.sort((x, y) => x.n - y.n);
      return { title: a, seasons, episodes };
    }
    case 'play': {
      const { type, id } = key(q);
      const target = { tmdbId: id, mediaType: type, season: type === 'tv' ? Number(q.season ?? 1) : null, episode: type === 'tv' ? +q.ep : null };
      if(type==='tv' && (!Number.isInteger(target.season)||target.season<0||target.season>9999))throw Error('Invalid season');
      if (type === 'tv' && (!Number.isInteger(target.episode)||target.episode<1||target.episode>999999)) throw Error('Invalid episode');
      const plan = await get(API + '/play', target);
      const servers = (Array.isArray(plan.servers) ? plan.servers : [])
        .filter(s => s && s.online !== false && s.resolver === 'api' && /^[a-z0-9_-]{1,30}$/i.test(str(s.id)));
      const sources = [], tracks = [];
      const take = stream => {
        for (const s of Array.isArray(stream && stream.sources) ? stream.sources : []) {
          if (!img(s && s.url)) continue;
          sources.push({ url: s.url, name: str(s.name) || str(stream.server) || 'Source', quality: str(s.quality) || 'Auto',
            language: str(s.language) || str(stream.language) || 'Original', kind: str(s.kind) || str(stream.kind) });
        }
        for (const t of Array.isArray(stream && stream.subtitles) ? stream.subtitles : [])
          if (img(t && t.url) && tracks.length < 20) tracks.push({ url: t.url, label: str(t.label) || str(t.language), lang: str(t.language).slice(0, 8) });
      };
      take(plan.stream);
      for (const s of servers) {
        if (sources.length) break;
        try { take((await get(API + '/server', Object.assign({ server: s.id }, target))).stream); } catch (_) { /* the next server */ }
      }
      return { sources, tracks, api: true };
    }
  }
  throw Error('Not available from the Watched API');
}

module.exports = { read, card, answer };
