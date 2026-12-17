/*
 * Movie / show metadata for aurorad, from The Movie Database (TMDB).
 * Where-to-watch data comes from JustWatch through TMDB. Nothing is streamed: the launcher only opens installed apps.
 * Needs the owner's own free TMDB key in <base>/tmdb.key (v3 key or v4 "read access token").
 */
'use strict';
const fs = require('fs');
const path = require('path');

const IMG = 'https://image.tmdb.org/t/p/';
const GENRES = {   // [movie genre id, tv genre id]
  animation: ['16', '16'], adventure: ['12', '10759'], comedy: ['35', '35'], fantasy: ['14', '10765'], drama: ['18', '18']
};

module.exports = function (opts) {
  const keyFile = path.join(opts.base, 'tmdb.key');
  const api = opts.apiBase || 'https://api.themoviedb.org/3';
  const region = /^[A-Z]{2}$/.test(opts.region || '') ? opts.region : 'IL';
  const cache = new Map();

  function key() {
    try { return fs.readFileSync(keyFile, 'utf8').trim(); } catch (e) { return ''; }
  }
  async function tmdb(route, params) {
    const k = key();
    const q = new URLSearchParams(params || {});
    const headers = { 'User-Agent': 'Aurora' };
    if (k.length > 40) headers.Authorization = 'Bearer ' + k; else q.set('api_key', k);
    const cacheKey = route + '?' + new URLSearchParams(params || {});
    const hit = cache.get(cacheKey);
    if (hit && Date.now() - hit.at < 30 * 60000) return hit.data;
    let data;
    try { data = JSON.parse(await opts.get(api + route + '?' + q, false, 0, headers)); }
    catch (e) { throw new Error(/HTTP 401/.test(e.message) ? 'TMDB rejected the key' : 'TMDB request failed: ' + e.message); }
    if (cache.size > 200) cache.clear();
    cache.set(cacheKey, { at: Date.now(), data: data });
    return data;
  }
  async function genreNames(type) {
    const r = await tmdb('/genre/' + type + '/list', { language: 'en-US' });
    const map = {};
    (r.genres || []).forEach(function (g) { map[g.id] = g.name; });
    return map;
  }
  async function toItems(list, forcedType) {
    const names = { movie: await genreNames('movie'), tv: await genreNames('tv') };
    return (list || []).map(function (x) {
      const type = forcedType || x.media_type;
      if (type !== 'movie' && type !== 'tv') return null;
      return {
        id: x.id, type: type, title: x.title || x.name || '',
        year: (x.release_date || x.first_air_date || '').slice(0, 4),
        overview: x.overview || '', rating: x.vote_average ? Math.round(x.vote_average * 10) / 10 : 0,
        poster: x.poster_path ? IMG + 'w342' + x.poster_path : '',
        backdrop: x.backdrop_path ? IMG + 'w1280' + x.backdrop_path : '',
        thumb: x.backdrop_path ? IMG + 'w500' + x.backdrop_path : '',
        genres: (x.genre_ids || []).map(function (g) { return names[type][g]; }).filter(Boolean).slice(0, 3)
      };
    }).filter(Boolean);
  }
  async function providerList(type) {
    const r = await tmdb('/watch/providers/' + type, { language: 'en-US', watch_region: region });
    return (r.results || []).map(function (p) { return { id: p.provider_id, name: p.provider_name }; });
  }

  async function discover(q) {
    const type = q.type === 'tv' ? 'tv' : 'movie';
    const p = { language: 'en-US', include_adult: 'false', sort_by: 'popularity.desc', page: String(Math.max(1, Math.min(20, +q.page || 1))) };
    const g = GENRES[q.mood];
    let genres = g ? [g[type === 'tv' ? 1 : 0]] : [];
    if (q.kids === '1') {
      if (type === 'movie') {                       // US age rating G or PG, and a family film
        p.certification_country = 'US'; p['certification.lte'] = 'PG';
        genres.push('10751');
      } else {
        genres.push('10762');                       // TV: must also be in TMDB's "Kids" genre
      }
    }
    if (genres.length) p.with_genres = genres.join(',');
    const dateField = type === 'tv' ? 'first_air_date' : 'primary_release_date';
    const year = new Date().getFullYear();
    if (q.era === 'new') { p[dateField + '.gte'] = (year - 2) + '-01-01'; p[dateField + '.lte'] = new Date().toISOString().slice(0, 10); }
    if (q.era === 'classic') { p[dateField + '.lte'] = (year - 20) + '-12-31'; p.sort_by = 'vote_count.desc'; }
    const providers = String(q.providers || '').split(',').filter(function (x) { return /^\d+$/.test(x); });
    if (providers.length) { p.with_watch_providers = providers.join('|'); p.watch_region = region; p.with_watch_monetization_types = 'flatrate'; }
    const r = await tmdb('/discover/' + type, p);
    return toItems(r.results, type);
  }

  async function title(type, id) {
    const r = await tmdb('/' + type + '/' + id, { language: 'en-US', append_to_response: 'videos,watch/providers' });
    const here = (((r['watch/providers'] || {}).results || {})[region]) || {};
    const trailer = (((r.videos || {}).results) || []).find(function (v) { return v.site === 'YouTube' && v.type === 'Trailer'; });
    return {
      providers: (here.flatrate || []).concat(here.free || [], here.ads || []).map(function (p) { return p.provider_name; }),
      runtime: r.runtime || 0, seasons: r.number_of_seasons || 0,
      trailer: trailer && /^[\w-]{5,20}$/.test(trailer.key) ? trailer.key : ''
    };
  }

  // handles /media/* ; returns [status, body]
  return async function handle(pathname, query) {
    if (pathname === '/media/status') return [200, { configured: !!key(), region: region }];
    if (!key()) return [200, { configured: false, items: [] }];
    try {
      if (pathname === '/media/search') {
        const text = String(query.q || '').trim().slice(0, 80);
        if (!text) return [200, { configured: true, items: [] }];
        const r = await tmdb('/search/multi', { query: text, language: 'en-US', include_adult: 'false' });
        return [200, { configured: true, items: await toItems(r.results) }];
      }
      if (pathname === '/media/trending') {
        const r = await tmdb('/trending/all/day', { language: 'en-US' });
        return [200, { configured: true, items: await toItems(r.results) }];
      }
      if (pathname === '/media/discover') return [200, { configured: true, items: await discover(query) }];
      if (pathname === '/media/providers') return [200, { configured: true, providers: await providerList(query.type === 'tv' ? 'tv' : 'movie') }];
      if (pathname === '/media/title') {
        if ((query.type !== 'movie' && query.type !== 'tv') || !/^\d+$/.test(query.id || '')) return [400, { error: 'expected type and id' }];
        return [200, Object.assign({ configured: true }, await title(query.type, query.id))];
      }
      return [404, { error: 'not found' }];
    } catch (e) {
      return [502, { configured: true, error: e.message }];     // never includes the request URL (it can hold the key)
    }
  };
};
