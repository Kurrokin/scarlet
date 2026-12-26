/* Scarlet's web player (2026-12-23): the one part of Scarlet that is a web page, because the servers behind Anime and most of TV
 * only play in a page of their own. It shows no menus: Scarlet's title page opens an episode here, and leaving the episode goes
 * straight back to that title page. The player itself is the one of the shared catalogs (catalog/anime.js and catalog/tv.js).
 * The library, the positions and every preference belong to Scarlet's service; this page only holds a copy while it plays. */
(function () {
  'use strict';
  var API = 'http://127.0.0.1:7777', SCARLET = 'com.aurora.scarlet';
  var frame = null, controller = null, open = null, settings = {}, turn = 0, pulse = 0, dropping = 0, empty = 0, blanks = 0;
  var lists = {}, seeded = '', pushing = Promise.resolve(), pushAt = 0, pushLater = 0;

  function api(path, body, wait) {
    var stop = new AbortController(), timer = setTimeout(function () { stop.abort(); }, wait || 8000);
    return fetch(API + path, { method: body ? 'POST' : 'GET', signal: stop.signal,
      headers: body ? { 'Content-Type': 'application/json' } : undefined, body: body ? JSON.stringify(body) : undefined })
      .then(function (r) { if (!r.ok) throw Error('The TV service answered ' + r.status); return r.json(); })
      .finally(function () { clearTimeout(timer); });
  }
  var store = function (kind, key, value) { localStorage.setItem('aurora.' + kind + '.' + key, JSON.stringify(value)); };
  var stored = function (kind, key, other) { try { return JSON.parse(localStorage.getItem('aurora.' + kind + '.' + key)) || other; } catch (e) { return other; } };
  var prefsKey = function (kind) { return kind === 'tv' ? 'scarletTvPrefs' : 'scarletAnimePrefs'; };
  var field = function (kind) { return kind === 'tv' ? 'key' : 'anime_id'; };

  /* What the player needs, from the service: preferences, the wheel's order, the library and the positions. */
  function seed(kind) {
    return Promise.all([api('/settings'), api('/catalog-list/' + kind)]).then(function (r) {
      settings = r[0];
      var list = lists[kind] = r[1], prefs = settings[prefsKey(kind)];
      if (prefs) store(kind, 'preferences', Object.assign({}, stored(kind, 'preferences', {}), prefs, { pageVersion: 2 }));
      if (settings.wheel && settings.wheel[kind]) store(kind, 'wheelLayout', settings.wheel[kind]);
      if (list.ready) {
        store(kind, 'saved', list.items || []);
        store(kind, 'ratings', list.ratings || {});
        store(kind, 'watchedTitles', list.watchedTitles || {});
      }
      if (Array.isArray(list.recent)) store(kind, 'recent', list.recent);
      seeded = JSON.stringify(first(kind));
    });
  }
  var first = function (kind) { return stored(kind, 'recent', [])[0] || null; };
  var sameSeason = function (a, b) { return a.season == null || b.season == null || a.season === b.season; };
  /* The title that plays goes back with its position, and nothing else: the list, the ratings and what is still to be told to
     Aurora stay the service's. When the list changed meanwhile, the position goes out once more with the new one. */
  function push(kind) {
    clearTimeout(pushLater); pushLater = 0;
    return pushing = pushing.then(function () {
      var now = first(kind), id = now && now[field(kind)];
      if (!id || JSON.stringify(now) === seeded) return;
      var send = function (again) {
        return api('/catalog-list/' + kind, null, 3000).then(function (list) {
          var known = (list.recent || []).find(function (x) { return x[field(kind)] === id; }) || {};
          // A title handed to the TV player comes without a position: the known one when it is the same episode, else the start.
          var at = known.n === now.n && sameSeason(known, now) ? known : {};
          return api('/catalog-list/' + kind, { revision: list.revision, previous: { n: known.n, season: known.season, time: known.time },
            progress: Object.assign({}, known, { time: at.time || 0, durationSec: at.durationSec || 0 }, now) }, 3000);
        }).catch(function (e) { if (again) return send(false); throw e; });
      };
      return send(true).then(function () { seeded = JSON.stringify(now); pushAt = Date.now(); });
    }).catch(function () { /* the next position, or leaving, tries again */ });
  }
  function options(prefs, kind) {
    var out = {};
    ['layout', 'episodeLayout', 'theme', 'font', 'bar', 'titles', 'lang', 'auto', 'nextSeason', 'autoplay', 'showLive', 'showAnime', 'showFallback', 'skip', 'api', 'size', 'player', 'nativeVideo', 'hero', 'heroEvery'].forEach(function (k) {
      var v = prefs[k];
      if (typeof v === 'boolean' || (typeof v === 'string' && v.length < 64) || (k === 'size' && isFinite(v))) out[k] = v;
    });
    var hosts = kind === 'tv' ? ['watched.cx', 'www.watched.cx'] : ['reanime.cz', 'reanime.bz', 'reanime.wtf', 'reanime.to'];
    if (hosts.indexOf(prefs.host) >= 0) out.host = prefs.host;
    return out;
  }
  /* What can be changed in the player itself, and what this page began with. Everything else is Scarlet's: an old copy of it must not
     go back over what the viewer changed in Launcher settings meanwhile. */
  var OWN = { size: 50, auto: true, nextSeason: true, autoplay: true, skip: false, lang: 'dub' }, known = {}, keeping = Promise.resolve();
  function keepOwn(prefs, kind) {
    var now = options(prefs, kind), change = {}, key = prefsKey(kind);
    Object.keys(OWN).forEach(function (k) { if (k in now && now[k] !== known[k]) change[k] = known[k] = now[k]; });
    if (!Object.keys(change).length) return;
    // One after the other: a second change must not read the settings before the first one has written.
    keeping = keeping.then(function () { return api('/settings', null, 3000); }).then(function (s) {
      var all = {};
      settings = s;
      all[key] = Object.assign({}, s[key], change);
      return save(all);
    }).catch(function () { /* it stays so in this page */ });
  }
  function save(change) { Object.assign(settings, change); return api('/settings', change).catch(function () {}); }

  /* Dim menus: the player's own menus follow the setting, the picture stays as it is. */
  function light() {
    var root = frame && frame.contentDocument && frame.contentDocument.documentElement, value = settings.uiLight < 100 ? settings.uiLight / 100 : 1;
    if (!root) return;
    root.classList.add('scarlet'); root.classList.toggle('uiDim', value < 1); root.style.setProperty('--ui-light', value);
  }
  function drop() {
    clearInterval(pulse); clearTimeout(dropping);
    turn++;   // a title that is still being asked for does not open any more
    if (frame) { frame.catalog = null; frame.remove(); }
    frame = controller = open = null;
    notEmpty();
  }
  /* In front with nothing to show, because Scarlet did not open or the app over this one ended: on to Scarlet. The wait is for the
     title that may still come with the launch. Three times, then the remote's keys have to do it. */
  function notEmpty(ms) {
    clearTimeout(empty);
    empty = setTimeout(function () { if (!document.hidden && !open && blanks++ < 3) leaveEmpty(); }, ms || 1500);
  }
  function leave() {
    var kind = open && open.catalog;
    if (!kind) return;
    // What is still loading here ends now, not once Scarlet is there: it could open the TV player over it.
    var mine = ++turn;
    controller = null;
    // The position first: Scarlet reads it as it comes back. A slow service does not hold the viewer here.
    Promise.race([push(kind), new Promise(function (r) { setTimeout(r, 900); })]).then(function () {
      return api('/launch', { id: SCARLET, leaving: true, params: {} }, 5000);
    }).catch(function () {}).then(function () {
      if (mine === turn) setTimeout(function () { if (mine === turn) drop(); }, 400);
    });
  }
  /* The player goes on to the next episode, or the next season's title, by itself: only it knows what is on screen now. It names
     nothing once a title or its video failed. */
  function onScreen(p) {
    var now = controller && controller.now();
    return !!now && open.catalog === p.catalog && now.id === p.initialId && now.episode === p.episode && sameSeason(now, p);
  }
  function show(p) {
    if (!p || (p.catalog !== 'tv' && p.catalog !== 'anime')) { if (!frame) leaveEmpty(); return; }
    var id = p.catalog === 'tv' ? /^(tv|movie)-[0-9]{1,12}$/ : /^[a-z0-9-]{2,260}$/;
    if (!id.test(p.initialId || '')) return leaveEmpty();
    // The same episode still waits here: it goes on exactly where it was left.
    if (onScreen(p)) return frame.contentWindow.focus();
    drop();
    var mine = ++turn, kind = p.catalog;
    open = p; blanks = 0;
    // Only what is watched from here on goes to the service, never an older copy this page still has.
    seeded = JSON.stringify(first(kind));
    seed(kind).catch(function () { /* plays with what this page still knows */ }).then(function () {
      if (mine !== turn) return;
      known = Object.assign({}, OWN, options(stored(kind, 'preferences', {}), kind));
      frame = document.createElement('iframe');
      frame.title = kind === 'tv' ? 'TV' : 'Anime';
      frame.allow = 'autoplay; fullscreen';
      var initial = { id: p.initialId };
      if (Number.isSafeInteger(p.episode) && p.episode > 0) { initial.ep = p.episode; initial.play = true; }
      if (kind === 'tv' && Number.isSafeInteger(p.season) && p.season >= 0) initial.season = p.season;
      var alive = function () { return mine === turn; };
      frame.catalog = {
        solo: true, fromScarlet: true, section: '', initial: initial, midnight: settings.overallTheme === 'midnight',
        read: function (query) {
          if (!alive()) return Promise.reject(Error('Player closed'));
          return api('/catalog/' + kind, query, 64000).then(function (r) { if (r.error) throw Error(r.error); return r.result; });
        },
        syncList: function () {},
        syncRecent: function () {
          if (!alive()) return;
          if (Date.now() - pushAt > 30000) push(kind);
          else if (!pushLater) pushLater = setTimeout(function () { push(kind); }, 30000);
        },
        syncPreferences: function (prefs) { keepOwn(prefs, kind); },
        syncWheel: function (layout) { var wheel = Object.assign({}, settings.wheel); wheel[kind] = layout; save({ wheel: wheel }); },
        browser: function () { return Promise.resolve(false); },
        // A page that only plays in its own window: Scarlet's title page is what comes back after it.
        playTitle: function (path) {
          return api('/launch', { id: 'com.aurora.tvplayer', params: { path: path } }, 15000).then(function (r) { return r.returnValue === true; }, function () { return false; });
        },
        played: function () { push(kind).then(function () { if (alive()) setTimeout(function () { if (alive()) { drop(); notEmpty(10000); } }, 1500); }); },   // the player that takes over may still be starting
        lastPlayback: function () { return Promise.resolve(null); },
        close: leave,
        ready: function (c) {
          if (!alive()) return;
          controller = c;
          light();
          frame.contentWindow.focus();
          pulse = setInterval(function () { if (!document.hidden && c.playing()) api('/cmd/media-active', null, 2000).catch(function () {}); }, 3000);
        }
      };
      frame.srcdoc = '<!doctype html><html lang="en"><head><meta charset="utf-8">' +
        '<meta http-equiv="Content-Security-Policy" content="default-src \'self\'; img-src https: data: \'self\'; media-src https: blob: http://127.0.0.1:7777; frame-src https://flixcloud.cc; style-src \'self\' \'unsafe-inline\'; object-src \'none\'; base-uri \'none\'">' +
        '<link rel="stylesheet" href="catalog/' + kind + '.css"><link rel="stylesheet" href="catalog/glass.css"><style>html,body{background:#000!important}</style></head>' +
        '<body class="glass aurora"><div id="app"><div class="startup" role="status" aria-label="Loading"><div class="spinner"></div></div></div>' +
        '<div id="overlay"></div><div id="player"></div><div id="notice" role="status"></div>' +
        '<script src="catalog/motion.js"><\/script><script src="catalog/' + kind + '.js"><\/script></body></html>';
      document.body.appendChild(frame);
    });
  }
  function leaveEmpty() {
    if (!open) { open = { catalog: 'anime' }; seeded = JSON.stringify(first('anime')); }
    leave();
  }

  function params() { try { return JSON.parse(window.PalmSystem && PalmSystem.launchParams || '{}'); } catch (e) { return {}; } }
  document.addEventListener('webOSLaunch', function (e) { show(e.detail && Object.keys(e.detail).length ? e.detail : params()); });
  document.addEventListener('webOSRelaunch', function (e) {
    var p = e.detail && Object.keys(e.detail).length ? e.detail : params();
    // The Guide button: only the light changed, nothing opens.
    if (p.uiLight) return api('/settings').then(function (s) { settings = s; light(); }).catch(function () {});
    if (window.PalmSystem && PalmSystem.activate) PalmSystem.activate();
    if (p.resume && frame) return frame.contentWindow.focus();
    show(p);
  });
  // The remote's BACK while the page still loads, before the player listens itself.
  document.addEventListener('keydown', function (e) {
    if (e.keyCode !== 461 && e.keyCode !== 27) return;
    e.preventDefault();
    if (controller) controller.back(); else if (open) leave(); else leaveEmpty();
  });
  document.addEventListener('visibilitychange', function () {
    clearTimeout(dropping);
    if (!open) { if (!document.hidden) { blanks = 0; notEmpty(); } return; }
    if (!document.hidden) { if (frame) frame.contentWindow.focus(); return; }
    push(open.catalog);
    // "PC, TV and Anime keep their place" is off: nothing waits in the background.
    if (settings.keepPlaces === false) dropping = setTimeout(function () { if (document.hidden) drop(); }, 4000);
  });
  // The remote's coloured buttons, from the service: they answer whether the playback bar shows now.
  function key(name) { return controller && controller.key ? controller.key(name) : null; }
  window.scarletPlayer = { show: show, key: key, state: function () { return { open: open, ready: !!controller }; } };
  if (!window.PalmSystem) show(Object.fromEntries(Array.from(new URLSearchParams(location.search), function (p) { return [p[0], /^\d+$/.test(p[1]) ? +p[1] : p[1]]; })));
  else if (Object.keys(params()).length) show(params());
})();
