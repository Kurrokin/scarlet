/* Runs inside the watched.cx pages that Aurora TV Player (com.aurora.tvplayer) opens. tv/tvplayer-guard.js installs it
 * over the TV's own DevTools port (127.0.0.1:9998); the page gets nothing else from Aurora: no key, no launcher API.
 * It reads only the <video> element and the address, and talks back through one binding (window.auroraTvPlayer).
 *
 * 1. False ends (the "next episode on its own" bug, 2.6.3). On the C4, a seek in some providers' progressive streams can
 *    make the media pipeline report the end: the position jumps to the duration and the video fires pause + ended, with
 *    no error and no seek. Recorded on 2026-12-16 (A Quiet Series S6 E4): a click at 6:35 on the seek bar,
 *    playing at 6:35, then 1.8 s later pause + ended at 33:58 of 33:58. watched.cx takes ended as the end of the episode
 *    and opens the next one at once (its ended handler skips the Up next countdown). Such an end is stopped here, before
 *    the site sees it, and playback goes on from the last real position.
 * 2. BACK asks "Leave this episode?" (Stay / Back to episodes), like Aurora's own players; Back to episodes returns to
 *    Aurora's episode list. Anywhere else on the site BACK goes straight back to Aurora. */
(function () {
  'use strict';
  if (window.__auroraTv || (window.top && window.top !== window)) return;   // the player page only, not its frames
  var api = window.__auroraTv = {};
  var positions = new WeakMap();
  var send = function (type, data) {
    try { if (typeof window.auroraTvPlayer === 'function') window.auroraTvPlayer(JSON.stringify(Object.assign({ type: type }, data))); }
    catch (e) { /* Aurora is not listening: nothing to do */ }
  };
  var video = function () { return document.querySelector('video'); };
  var place = function () { return location.pathname + location.search; };
  var onPlayer = function () { return /^\/(?:tv|movie)\/\d+/.test(location.pathname) && !!video(); };
  function state(v) {
    var s = positions.get(v);
    if (!s) { s = { last: 0, lastAt: 0, target: null, targetAt: 0, rescues: 0, rescueAt: 0, blockedAt: 0, reloading: false, pending: false }; positions.set(v, s); }
    return s;
  }
  function media(e) { return e.target && e.target.tagName === 'VIDEO' ? e.target : null; }

  /* ---- 0. The stream relay (the root-cause fix, see tv/stream-relay.js) ---------------------------------------------
   * The provider's server answers a seek's open range with a few MB only; the C4's media pipeline takes that for the end
   * of the file. Progressive (non-HLS) video addresses the site gives the <video> element are handed to the pipeline
   * through aurorad's relay on 127.0.0.1, which keeps asking the server until the range is complete. The site still
   * reads back its own address (src, currentSrc). aurorad puts the relay's address of this start in place of the
   * marker below; without it nothing is changed. */
  var RELAY = '__AURORA_RELAY__';
  var RELAY_FORM = /^http:\/\/127\.0\.0\.1:\d+\/relay\/[0-9a-f]+\/$/;
  var originals = new WeakMap();
  var failed = new Set();      // addresses the relay could not serve: played directly from then on
  var relayOn = RELAY_FORM.test(RELAY) && typeof HTMLMediaElement !== 'undefined';
  // The same addresses the relay accepts (tv/stream-relay.js target()): https on a named host, port 443, no manifests.
  function relayable(url) {
    return relayOn && url.length <= 4096 && !failed.has(url) && /^https:\/\/[a-z0-9.-]+\.[a-z]{2,}(?::443)?\/./i.test(url) &&
      !/\.(m3u8|mpd)(\?|#|$)/i.test(url);
  }
  function relayed(real) { return /^http:\/\/127\.0\.0\.1:\d+\/relay\//.test(real); }
  function toRelay(url) {
    return RELAY + btoa(unescape(encodeURIComponent(url))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '') + '/video.mp4';
  }
  function setRelayed(v, url) { originals.set(v, url); srcProp.set.call(v, toRelay(url)); }
  api.setRelay = function (base) { if (relayOn && RELAY_FORM.test(base)) RELAY = base; };
  var srcProp = relayOn && Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, 'src');
  var currentProp = relayOn && Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, 'currentSrc');
  if (srcProp && srcProp.set && srcProp.get && currentProp && currentProp.get) {
    // The site reads back its own address everywhere (src, currentSrc, getAttribute), never the relay's.
    var shown = function (v, real) { var o = originals.get(v); return o && relayed(real) ? o : real; };
    Object.defineProperty(HTMLMediaElement.prototype, 'src', { configurable: true, enumerable: srcProp.enumerable,
      get: function () { return shown(this, srcProp.get.call(this)); },
      set: function (value) {
        var url = String(value);
        if (this.tagName === 'VIDEO' && relayable(url)) setRelayed(this, url);
        else { originals.delete(this); srcProp.set.call(this, value); }
      } });
    Object.defineProperty(HTMLMediaElement.prototype, 'currentSrc', { configurable: true, enumerable: currentProp.enumerable,
      get: function () { return shown(this, currentProp.get.call(this)); } });
    var setAttr = Element.prototype.setAttribute;
    Element.prototype.setAttribute = function (name, value) {
      if (this.tagName === 'VIDEO' && String(name).toLowerCase() === 'src' && relayable(String(value))) return setRelayed(this, String(value));
      return setAttr.apply(this, arguments);
    };
    var getAttr = Element.prototype.getAttribute;
    Element.prototype.getAttribute = function (name) {
      var value = getAttr.apply(this, arguments);
      return this.tagName === 'VIDEO' && typeof value === 'string' && String(name).toLowerCase() === 'src' ? shown(this, value) : value;
    };
    // The relay could not serve the address. After an aurorad restart (the guard handed over a new relay address) the
    // stream goes through the new relay once; otherwise (a redirect, a host it refuses) the site's own address plays
    // directly from where the video was, once. A further failure reaches the site as before.
    window.addEventListener('error', function (e) {
      var v = media(e), url = v && originals.get(v), real = v && srcProp.get.call(v);
      if (!url || !relayed(real)) return;
      e.stopImmediatePropagation();
      var s = state(v), at = s.target !== null ? s.target : s.last;
      if (real.indexOf(RELAY) !== 0 && !s.relayAgain) { s.relayAgain = true; return reloadAt(v, at, null, true); }
      failed.add(url); originals.delete(v);
      reloadAt(v, at, url);
    }, true);
  } else relayOn = false;
  var play = function (v) { var p = v.play(); if (p && p.catch) p.catch(function () { /* the site's controls take over */ }); };

  /* ---- 1. False ends -------------------------------------------------------------------------------------------- */
  /* What the pipeline log showed (C4, 2026-12-16, a 1.36 GB MP4 the provider serves as image/png): after a seek its
   * demuxer restarts at the old position, its input reaches end-of-stream within a second, the buffered seconds play
   * out and the video reports ended at its full duration. A later seek on the same pipeline does the same, so a false
   * end is answered with a fresh load of the same address at the wanted position (a new request from the pipeline).
   * s.last: the position the video really played; s.target: where the viewer last asked to go (kept 20 s). A move is
   * "real play" when it is no longer than the wall-clock time since the last one allows (so a page that was suspended
   * for a while, or a stall, does not freeze s.last). */
  window.addEventListener('seeking', function (e) {
    var v = media(e); if (!v) return;
    var s = state(v);
    if (s.reloading || Date.now() - s.blockedAt < 400) return;     // our own seek
    s.target = v.currentTime; s.targetAt = Date.now();
    // A seek in a progressive stream the page set before this script came in: go to the relay right there (the
    // pipeline's own seek would end the video a few seconds later).
    // After the site's own seeking handlers: a load inside this event would show them position 0.
    var src = v.currentSrc || v.src;
    if (relayable(src) && originals.get(v) !== src && v.duration > 120 && !s.switching) {
      var at = s.target;
      s.switching = true;
      setTimeout(function () { s.switching = false; if (v.isConnected) reloadAt(v, at); }, 0);
    }
  }, true);
  window.addEventListener('timeupdate', function (e) {
    var v = media(e); if (!v) return;
    var s = state(v);
    // The jump to the end, and the zero positions while the stream reloads, never reach the site (it would save them).
    if (s.reloading || falseEnd(v)) { e.stopImmediatePropagation(); return; }
    if (v.seeking) return;
    var t = v.currentTime, now = Date.now();
    var budget = s.lastAt ? (now - s.lastAt) / 1000 * Math.max(1, v.playbackRate || 1) + 2 : 4;
    if (s.target !== null && Math.abs(t - s.target) < 8) { s.last = t; s.target = null; }
    else if (t >= s.last - 1 && t - s.last <= budget) s.last = t;   // continuous play (also a seek that did not take)
    s.lastAt = now;
    if (s.target !== null && now - s.targetAt > 20000) s.target = null;
  }, true);
  ['emptied', 'loadstart'].forEach(function (name) {
    window.addEventListener(name, function (e) {
      var v = media(e); if (!v) return;
      var s = state(v);
      if (!s.reloading) { s.last = 0; s.lastAt = 0; s.target = null; s.rescues = 0; }
    }, true);
  });
  function falseEnd(v) {
    var d = v.duration, s = state(v);
    if (!isFinite(d) || d < 120 || v.currentTime < d - 1.5) return false;
    var real = Math.max(s.last, s.target === null ? 0 : s.target);
    return real > 0 && real < d - 30;
  }
  function settle(v) {
    var s = state(v);
    setTimeout(function () {
      s.reloading = false;
      // A false end that came while the stream was reloading is answered now.
      if (s.pending) { s.pending = false; if (v.isConnected && falseEnd(v)) { s.blockedAt = Date.now(); rescue(v); } }
    }, 1500);
  }
  function reloadAt(v, at, direct, again) {
    var s = state(v), src = direct || v.currentSrc || v.src, done = false;
    s.reloading = true; s.blockedAt = Date.now();
    if (!src || /^(blob|mediasource):/i.test(src)) {   // a stream the site feeds itself: a seek is all there is
      try { v.currentTime = at; } catch (err) { /* not seekable */ }
      s.last = at; s.lastAt = Date.now(); s.target = null; play(v); settle(v);
      return;
    }
    function go() {
      if (done) return;
      done = true; v.removeEventListener('loadedmetadata', go);
      // The site moved on (another episode or server) meanwhile: leave that load alone.
      if (!v.isConnected || (v.currentSrc || v.src) !== src) { s.reloading = false; return; }
      try { v.currentTime = at; } catch (err) { /* not seekable */ }
      s.last = at; s.lastAt = Date.now(); s.target = null; play(v); settle(v);
    }
    v.addEventListener('loadedmetadata', go);
    setTimeout(function () { if (!done) { done = true; v.removeEventListener('loadedmetadata', go); s.reloading = false; } }, 15000);
    // Not on the relay yet (an address set before this script came in): move it there, which is the actual remedy.
    // Otherwise the same source again, a fresh request from the pipeline. direct: the site's own address, off the relay.
    if (direct) srcProp.set.call(v, direct);
    else if (again || (relayable(src) && originals.get(v) !== src)) setRelayed(v, src);
    else v.load();
  }
  function rescue(v) {
    var s = state(v), now = Date.now();
    s.rescues = now - s.rescueAt < 60000 ? s.rescues + 1 : 1;
    s.rescueAt = now;
    // First where the viewer asked to go; when that keeps failing, where the video really was.
    var wanted = s.target !== null && s.rescues < 3 ? s.target : s.last;
    var at = Math.max(0, Math.min(wanted, v.duration - 40));
    send('rescue', { path: place(), at: Math.round(at), from: Math.round(s.last), duration: Math.round(v.duration), count: s.rescues });
    setTimeout(function () { if (v.isConnected) reloadAt(v, at); }, 0);
  }
  ['pause', 'ended'].forEach(function (name) {
    window.addEventListener(name, function (e) {
      var v = media(e); if (!v || !falseEnd(v)) return;
      var s = state(v);
      // Five rescues in a minute: give up and let the site see the end (its own handling) rather than loop.
      if (s.rescues >= 5 && Date.now() - s.rescueAt < 60000) return;
      e.stopImmediatePropagation();
      if (s.reloading || Date.now() - s.blockedAt <= 1500) { s.pending = true; return; }
      s.blockedAt = Date.now(); rescue(v);
    }, true);
  });

  /* ---- Where the viewer is: Aurora's episode list follows the site to a next episode -------------------------------- */
  var lastPlace = '';
  function noteRoute() { var p = place(); if (p !== lastPlace) { lastPlace = p; send('route', { path: p }); } }
  ['pushState', 'replaceState'].forEach(function (name) {
    var original = history[name];
    history[name] = function () { var r = original.apply(this, arguments); setTimeout(noteRoute, 0); return r; };
  });
  window.addEventListener('popstate', function () { setTimeout(noteRoute, 0); });
  noteRoute();
  function progress() {
    var v = video();
    if (!v || !onPlayer() || !(v.duration > 0) || falseEnd(v)) return null;
    return { path: place(), time: Math.round(v.currentTime), duration: Math.round(v.duration) };
  }
  setInterval(function () { var p = progress(); if (p && p.time > 0) send('progress', p); }, 10000);

  /* ---- 2. BACK: "Leave this episode?" ---------------------------------------------------------------------------- */
  var dialog = null;
  function clock(n) {
    n = Math.max(0, Math.floor(n || 0));
    var h = Math.floor(n / 3600), m = Math.floor(n % 3600 / 60), s = n % 60;
    return (h ? h + ':' + String(m).padStart(2, '0') : m) + ':' + String(s).padStart(2, '0');
  }
  function episodeLabel() {
    var m = /^\/tv\/\d+/.test(location.pathname) && /[?&]s=(\d+)&e=(\d+)/.exec(location.search);
    return m ? 'Season ' + m[1] + ' · Episode ' + m[2] : 'Movie';
  }
  var CSS = ':host{all:initial}' +
    '.scrim{position:fixed;inset:0;z-index:2147483647;display:flex;align-items:center;justify-content:center;' +
    'background:radial-gradient(ellipse at 50% 55%,rgba(5,5,8,.55),rgba(5,5,8,.82));opacity:0;transition:opacity .22s ease-out;' +
    'font-family:"DM Sans","LG Smart UI",system-ui,sans-serif;color:#fff;-webkit-font-smoothing:antialiased}' +
    '.scrim.on{opacity:1}' +
    '.card{width:640px;box-sizing:border-box;padding:44px 48px 40px;border-radius:28px;' +
    'background:linear-gradient(160deg,rgba(255,255,255,.13),rgba(255,255,255,.04) 46%,rgba(255,255,255,.07)),rgba(22,23,31,.94);' +
    'border:1px solid rgba(255,255,255,.14);box-shadow:0 40px 90px rgba(0,0,0,.55),inset 0 1px rgba(255,255,255,.16);' +
    'transform:translateY(14px) scale(.97);transition:transform .32s cubic-bezier(.2,.85,.25,1)}' +
    '.scrim.on .card{transform:none}' +
    '.kicker{font-size:15px;font-weight:600;letter-spacing:.16em;text-transform:uppercase;color:rgba(255,255,255,.6);margin:0 0 14px}' +
    'h2{font-size:40px;line-height:1.1;font-weight:700;letter-spacing:-.01em;margin:0 0 10px}' +
    '.show{font-size:21px;color:rgba(255,255,255,.78);margin:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}' +
    '.time{display:flex;align-items:center;gap:16px;margin:26px 0 34px;font-size:18px;font-variant-numeric:tabular-nums;color:rgba(255,255,255,.7)}' +
    '.bar{flex:1;height:6px;border-radius:3px;background:rgba(255,255,255,.16);overflow:hidden}' +
    '.bar i{display:block;height:100%;border-radius:3px;background:#f4eef0}' +
    '.actions{display:flex;gap:16px}' +
    'button{all:unset;box-sizing:border-box;display:inline-flex;align-items:center;justify-content:center;gap:12px;height:64px;' +
    'padding:0 34px;border-radius:999px;font-size:20px;font-weight:600;letter-spacing:.02em;cursor:pointer;color:#fff;' +
    'background:rgba(255,255,255,.08);border:1px solid rgba(255,255,255,.16);' +
    'transition:background-color .18s,color .18s,transform .18s cubic-bezier(.2,.85,.25,1),box-shadow .18s}' +
    'button.sel{background:#f4eef0;color:#1a1014;border-color:transparent;transform:scale(1.04);box-shadow:0 10px 30px rgba(0,0,0,.35)}' +
    'button svg{width:20px;height:20px;fill:currentColor}' +
    '@media (prefers-reduced-motion:reduce){.scrim,.card,button{transition:none}}';
  function openDialog() {
    wakePointer();
    var v = video();
    var host = document.createElement('div');
    var root = host.attachShadow({ mode: 'closed' });
    var duration = v && v.duration > 0 ? v.duration : 0, time = v ? v.currentTime : 0;
    var name = (document.title || '').replace(/\s*[·|-]\s*watched\s*$/i, '');
    root.innerHTML = '<style>' + CSS + '</style><div class="scrim"><section class="card" role="dialog" aria-label="Leave episode">' +
      '<p class="kicker"></p><h2>Leave this ' + (/^\/movie\//.test(location.pathname) ? 'movie' : 'episode') + '?</h2><p class="show"></p>' +
      '<div class="time"><span class="now"></span><div class="bar"><i></i></div><span class="end"></span></div>' +
      '<div class="actions"><button class="stay"><svg viewBox="0 0 24 24"><path d="M7 4.5v15l12.5-7.5z"/></svg>Stay</button>' +
      '<button class="leave">Back to episodes</button></div></section></div>';
    root.querySelector('.kicker').textContent = episodeLabel();
    root.querySelector('.show').textContent = name;
    root.querySelector('.now').textContent = clock(time);
    root.querySelector('.end').textContent = duration ? clock(duration) : '';
    root.querySelector('.bar i').style.width = duration ? Math.min(100, time * 100 / duration).toFixed(2) + '%' : '0';
    if (/^\/movie\//.test(location.pathname)) root.querySelector('.leave').textContent = 'Back to the movie page';
    var buttons = [root.querySelector('.stay'), root.querySelector('.leave')];
    dialog = { host: host, root: root, buttons: buttons, index: 0, playing: !!(v && !v.paused), video: v };
    buttons.forEach(function (b, i) {
      b.addEventListener('mouseenter', function () { select(i); });
      b.addEventListener('click', function (e) { e.stopPropagation(); i ? leave() : stay(); });
    });
    root.querySelector('.scrim').addEventListener('click', function (e) { if (e.target === e.currentTarget) stay(); });
    select(0);
    if (v && !v.paused) v.pause();
    // Over the site's fullscreen player too: a fullscreen element is drawn above everything else in the page.
    (document.fullscreenElement && document.fullscreenElement.tagName !== 'VIDEO' ? document.fullscreenElement : document.documentElement).appendChild(host);
    if (document.fullscreenElement && document.fullscreenElement.tagName === 'VIDEO' && document.exitFullscreen) document.exitFullscreen().catch(function () {});
    void root.querySelector('.scrim').offsetWidth;
    root.querySelector('.scrim').classList.add('on');
  }
  function select(i) {
    if (!dialog) return;
    dialog.index = i;
    dialog.buttons.forEach(function (b, n) { b.classList.toggle('sel', n === i); });
  }
  function closeDialog() {
    if (!dialog) return;
    var d = dialog; dialog = null;
    var scrim = d.root.querySelector('.scrim');
    scrim.classList.remove('on');
    setTimeout(function () { d.host.remove(); }, 240);
    return d;
  }
  function stay() {
    var d = closeDialog();
    if (d && d.playing && d.video && d.video.isConnected) { var p = d.video.play(); if (p && p.catch) p.catch(function () {}); }
    return 'stay';
  }
  function leave() {
    var d = closeDialog(), p = progress() || { path: place() };
    if (d && d.video && !d.video.paused) d.video.pause();
    send('leave', p);
    // Aurora's service closes the player. If it is not listening (restarting), go back to the player's own first page,
    // which closes the player as in 2.6.2.
    setTimeout(function () { if (!document.hidden && history.length > 1) history.go(1 - history.length); }, 1500);
    return 'leave';
  }
  /* The site's settings, in the look of the wheel in the Anime submenu (app/catalog/anime.css, #overlay.small): a small panel of plain
   * rows, white under focus. Only its looks: what the rows do is the site's. A site with other names keeps its own look. */
  var ROOT = '[class*="player-settings_panel"]', GEAR = 'button[aria-label="Playback settings"]';
  function part(name) { return ROOT + ' [class*="player-settings_' + name + '__"]'; }
  var rows = [part('tile'), part('row'), part('listRow')], all3 = function (tail) { return rows.map(function (r) { return r + (tail || ''); }).join(','); };
  var LOOK =
    ROOT + '{position:fixed!important;right:3.4vw!important;left:auto!important;top:auto!important;bottom:7.4vw!important;width:23vw!important;max-width:none!important;max-height:36vw!important;box-sizing:border-box!important;overflow-y:auto!important;scroll-padding:3vw 0;padding:1vw!important;border:1px solid rgba(255,255,255,.2)!important;border-radius:1.35vw!important;background:linear-gradient(155deg,#4a4a4af0,#2c2c2cf4 62%,#232323f6)!important;box-shadow:0 1vw 3vw #0009!important;backdrop-filter:none!important;color:#fff!important;font-size:1.06vw!important}' +
    ROOT + '::-webkit-scrollbar{display:none}' +
    part('tiles') + '{display:block!important;padding:0!important;margin:0!important;border:0!important}' +
    part('tiles') + '::before{content:"Player settings";display:block;font-size:1.32vw;font-weight:600;letter-spacing:-.02vw;line-height:1.2;margin:.35vw .3vw .85vw}' +
    all3() + '{display:flex!important;flex-direction:row!important;align-items:center!important;justify-content:space-between!important;gap:.8vw!important;width:100%!important;height:auto!important;min-height:2.42vw!important;box-sizing:border-box!important;margin:.2vw 0!important;padding:.45vw .85vw!important;border:1px solid transparent!important;border-radius:.75vw!important;background:rgba(255,255,255,.09)!important;box-shadow:none!important;outline:none!important;color:#fff!important;font-size:1.06vw!important;line-height:1.3!important;text-align:left!important;transform:none!important}' +
    all3(' *') + '{color:inherit!important}' +
    [part('tileLabel'), part('rowLabel'), part('listName')].join(',') + '{font-size:1.06vw!important;font-weight:500!important;line-height:1.35!important;letter-spacing:0!important;text-transform:none!important;white-space:nowrap!important;overflow:hidden!important;text-overflow:ellipsis!important;opacity:1!important}' +
    part('tileLabel') + ' svg,' + part('rowLabel') + ' svg,' + part('row') + '>svg:first-child{display:none!important}' +
    part('tileValue') + '{margin-left:auto!important;max-width:55%!important;line-height:1.35!important;font-size:.96vw!important;font-weight:500!important;opacity:.75!important;white-space:nowrap!important;overflow:hidden!important;text-overflow:ellipsis!important}' +
    part('listLabel') + '{flex:1!important;min-width:0!important}' + part('listMeta') + '{font-size:.88vw!important;opacity:.7!important}' +
    ROOT + ' button svg{width:.95vw!important;height:.95vw!important;flex:none!important;opacity:.75}' +
    'html body ' + ROOT + ROOT + ROOT + ROOT + ' button:focus{background:rgba(255,255,255,.94)!important;color:#131313!important;outline:none!important;box-shadow:0 .4vw 1.1vw rgba(0,0,0,.26)!important}' +
    ROOT + ' button:focus *{color:inherit!important}' +
    ROOT + ' [class*="player-settings_divider"],' + ROOT + ' hr{display:none!important}' +
    part('navHeader') + '{display:flex!important;align-items:center!important;gap:.6vw!important;margin:0 0 .55vw!important;padding:0!important;border:0!important;background:none!important;position:static!important}' +
    part('navBack') + '{display:flex!important;align-items:center!important;justify-content:center!important;width:2.1vw!important;height:2.1vw!important;border:0!important;border-radius:50%!important;background:rgba(255,255,255,.09)!important;color:#fff!important}' +
    part('navTitle') + '{font-size:1.32vw!important;font-weight:600!important;letter-spacing:-.02vw!important;margin:0!important;color:#fff!important}' +
    part('sectionLabel') + '{font-size:.96vw!important;font-weight:500!important;letter-spacing:0!important;text-transform:none!important;color:rgba(255,255,255,.72)!important;margin:.8vw .3vw .4vw!important}' +
    part('options') + '{display:flex!important;flex-wrap:wrap!important;gap:.4vw!important;padding:0!important;margin:0!important}' +
    part('empty') + ',' + part('sectionNote') + '{font-size:.96vw!important}' +
    ROOT + ' :has(>input[type=range])>*{font-size:.96vw!important}' +
    part('opt') + '{min-height:2.1vw!important;padding:.3vw .8vw!important;border:1px solid transparent!important;border-radius:.65vw!important;background:rgba(255,255,255,.09)!important;color:#fff!important;font-size:1vw!important;font-weight:500!important}' +
    ROOT + ' [class*="player-settings_optOn"]:not(:focus){border-color:rgba(255,255,255,.75)!important;background:rgba(255,255,255,.2)!important}' +
    part('toggle') + '{border-radius:2vw!important;background:none!important;box-shadow:none!important}' +
    'html body ' + ROOT + ROOT + ROOT + ROOT + ' [class*="player-settings_toggle__"]:focus{background:none!important;outline:.16vw solid #fff!important;outline-offset:.12vw!important}' +
    part('search') + '{display:none!important}';
  var dressed = null;
  function dress() {
    if (!document.head || dressed && dressed.isConnected) return;
    var s = dressed = document.createElement('style'); s.textContent = LOOK; document.head.appendChild(s);
  }
  dress(); window.addEventListener('DOMContentLoaded', dress);
  function panel() { var p = document.querySelector(ROOT); return p && (!p.getClientRects || p.getClientRects().length) ? p : null; }
  function gear() { var b = document.querySelector(GEAR); if (b) b.click(); return !!b; }
  // Focus goes to the first row, or the one in use, so that the arrows and OK start there.
  function into() {
    var p = panel(), b = p && (p.querySelector('[class*="player-settings_listRowOn"]') || p.querySelector('[class*="player-settings_tile__"],[class*="player-settings_listRow__"],[class*="player-settings_optOn"]') || p.querySelector('button'));
    if (b) b.focus();
  }
  // A list opens on its row in use; the site itself starts on its Back button.
  window.addEventListener('click', function (e) {
    var p = panel(); if (!p || !e.target || !p.contains(e.target)) return;
    var head = function () { var q = panel(), h = q && q.querySelector('h3'); return h ? h.textContent : ''; }, was = head();
    [120, 400].forEach(function (ms) { setTimeout(function () { var now = document.activeElement; if (panel() && head() !== was && (!now || now === document.body || now.getAttribute('aria-label') === 'Back')) into(); }, ms); });
  }, true);
  // One page back, or shut. False: it was not open.
  var shut = null;
  function panelBack() {
    var p = panel(); if (!p) return false;
    var b = p.querySelector('button[aria-label="Back"]');
    if (b) { b.click(); setTimeout(into, 60); return true; }
    if (shut === p || !gear()) return false;   // it does not go: BACK asks to leave, as always
    shut = p; setTimeout(function () { if (!panel()) shut = null; }, 400);
    return true;
  }
  function openPanel(tile) {
    dress(); wakePointer();
    if (panel()) return void gear();
    if (!gear()) return void siteKey(404, 900);
    setTimeout(function () {
      var p = panel(), t = tile && p && Array.from(p.querySelectorAll('button')).filter(function (b) { return b.textContent.trim().indexOf(tile) === 0; })[0];
      if (!t) return into();
      t.click();
    }, 80);
  }
  function lines(name) {
    var s = String(name || ''), n = /(\d{3,4})\s*p?/i.exec(s);
    return /4k|uhd|2160/i.test(s) ? 2160 : /2k|qhd|1440/i.test(s) ? 1440 : /fhd|full ?hd/i.test(s) ? 1080 : n ? +n[1] : /\bhd\b/i.test(s) ? 720 : /\bsd\b/i.test(s) ? 480 : 0;
  }
  // The highest quality: chosen in the site's own list, which stays out of sight meanwhile.
  function best() {
    if (panel() || !gear()) return;
    var veil = document.createElement('style'); veil.textContent = ROOT + '{opacity:0!important;pointer-events:none!important}'; document.head.appendChild(veil);
    var done = function () { if (panel()) gear(); setTimeout(function () { veil.remove(); if (document.activeElement) document.activeElement.blur(); }, 200); };
    setTimeout(function () {
      var p = panel(), t = p && Array.from(p.querySelectorAll('button')).filter(function (b) { return /^quality/i.test(b.textContent.trim()); })[0];
      if (!t) return done();
      t.click();
      setTimeout(function () {
        var q = panel(), rows = q ? Array.from(q.querySelectorAll('[class*="player-settings_listRow__"]')) : [];
        var top = rows.reduce(function (a, b) { return !a || lines(b.textContent) > lines(a.textContent) ? b : a; }, null);
        if (top && lines(top.textContent) && !/listRowOn/.test(top.className)) top.click();
        setTimeout(done, 150);
      }, 180);
    }, 120);
  }
  api.back = function () {
    if (dialog) return stay();
    if (picker) { closePicker(); return 'stay'; }
    if (panelBack()) return 'stay';
    if (!onPlayer()) return leave();
    openDialog();
    return 'dialog';
  };
  api.progress = progress;
  /* The remote's coloured buttons, by way of Scarlet's service (scarletd/src/buttons.rs). The site owns its bar and its settings: it gets
   * the button it knows for them. Subtitles and soundtracks are the video's own where it has them. "bar" answers whether the bar shows. */
  var lastTrack = null, picker = null;
  var ours = false;      // a button sent from here does not put the pointer to sleep
  function siteKey(code, hold) {
    var fire = function (type) {
      var e = new KeyboardEvent(type, { bubbles: true, cancelable: true });
      Object.defineProperty(e, 'keyCode', { value: code }); Object.defineProperty(e, 'which', { value: code });
      ours = true;
      try { (document.activeElement || document.body).dispatchEvent(e); } finally { ours = false; }
    };
    fire('keydown'); setTimeout(function () { fire('keyup'); }, hold || 60);
  }
  function captions(v) { return Array.from(v.textTracks || []).filter(function (t) { return t.kind === 'subtitles' || t.kind === 'captions'; }); }
  function showTrack(v, one) { captions(v).forEach(function (t) { t.mode = t === one ? 'showing' : 'disabled'; }); if (one) lastTrack = one; }
  function closePicker() { if (picker) { picker.host.remove(); picker = null; } }
  function drawPicker() {
    picker.box.innerHTML = '';
    picker.rows.forEach(function (r, i) {
      var d = document.createElement('div'); d.textContent = r.name; d.className = i === picker.at ? 'on' : '';
      d.addEventListener('click', function () { picker.at = i; choose(); });
      picker.box.appendChild(d);
    });
  }
  function choose() { var r = picker.rows[picker.at], v = video(); closePicker(); if (v) showTrack(v, r.track); }
  function openPicker(v) {
    var host = document.createElement('div'), root = host.attachShadow({ mode: 'closed' });
    root.innerHTML = '<style>section{position:fixed;right:64px;bottom:150px;width:440px;max-height:700px;overflow:auto;box-sizing:border-box;padding:22px;border-radius:25px;background:rgba(16,18,27,.96);color:#fff;z-index:2147483647;font:22px/1 "DM Sans",sans-serif}h2{font-size:29px;font-weight:500;margin:10px 16px 18px}.on{background:#fff;color:#111}section div div{padding:19px 16px;border-radius:13px}</style><section><h2>Subtitles</h2><div></div></section>';
    var all = captions(v), on = all.findIndex(function (t) { return t.mode === 'showing'; });
    picker = { host: host, box: root.querySelector('section div'), at: on + 1, rows: [{ name: 'Off', track: null }].concat(all.map(function (t, i) { return { name: t.label || t.language || 'Track ' + (i + 1), track: t }; })) };
    (document.fullscreenElement && document.fullscreenElement.tagName !== 'VIDEO' ? document.fullscreenElement : document.documentElement).appendChild(host);
    drawPicker();
  }
  var cueStyle = null, small = 0;
  api.key = function (name) {
    var v = video();
    if (!onPlayer() || dialog || !v) return null;
    if (name === 'bar') {
      var asleep = pointerAsleep();
      closePicker(); siteKey(404);
      if (asleep) wakePointer(); else sleepPointer();
      return asleep;
    }
    if (name === 'settings') { closePicker(); openPanel(); return null; }
    if (name === 'best') { best(); return null; }
    var all = captions(v), now = all.filter(function (t) { return t.mode === 'showing'; })[0];
    if (name === 'subs') {
      if (!all.length) siteKey(406);
      else if (now) { lastTrack = now; showTrack(v, null); }
      else showTrack(v, all.indexOf(lastTrack) >= 0 ? lastTrack : all.filter(function (t) { return /^en/i.test(t.language || t.label); })[0] || all[0]);
    } else if (name === 'list') {
      if (picker) closePicker();
      else if (document.querySelector(GEAR)) openPanel('Subtitles');   // the site's own list has every language
      else if (all.length) { wakePointer(); openPicker(v); } else siteKey(406);
    } else if (name === 'size') {
      small = small === 50 ? 75 : 50;
      if (!cueStyle) { cueStyle = document.createElement('style'); document.head.appendChild(cueStyle); }
      cueStyle.textContent = 'video::cue{font-size:' + small + '%}';
    } else if (name === 'audio') {
      var tracks = Array.from(v.audioTracks || []), en = function (t) { return /^en/i.test(t.language || t.label || ''); };
      if (tracks.length < 2) siteKey(405);
      else {
        var playing = tracks.filter(function (t) { return t.enabled; })[0], to = tracks.filter(function (t) { return playing && en(playing) ? !en(t) : en(t); })[0];
        if (to) tracks.forEach(function (t) { t.enabled = t === to; });
      }
    }
    return null;
  };
  // The hosted fallback owns its controls. Pass Green through unchanged,
  // but keep incidental Magic Remote movement from revealing them again.
  var pointerVideo, pointerPath, cursorStyle;
  function wakePointer() {
    if (!pointerVideo) return;
    pointerVideo = null;
    if (cursorStyle) { cursorStyle.remove(); cursorStyle = null; }
  }
  function sleepPointer() {
    if (pointerVideo || !onPlayer()) return;
    pointerVideo = video();
    pointerPath = place();
    if (!document.head) return;
    cursorStyle = document.createElement('style');
    cursorStyle.textContent = 'html,html *{cursor:none!important}';
    document.head.appendChild(cursorStyle);
  }
  function pointerAsleep() {
    if (!pointerVideo) return false;
    if (!pointerVideo.isConnected || pointerPath !== place()) wakePointer();
    return !!pointerVideo;
  }
  ['mousemove','mouseover','pointermove','pointerover'].forEach(function (name) {
    window.addEventListener(name, function (e) {
      if (pointerAsleep()) e.stopImmediatePropagation();
    }, true);
  });
  ['pointerdown','mousedown','wheel','pagehide','popstate'].forEach(function (name) {
    window.addEventListener(name, wakePointer, true);
  });
  // Keys: while the question is up it takes every key; BACK on its own (when Aurora does not take BACK) opens it.
  window.addEventListener('keydown', function (e) {
    var k = e.keyCode;
    if (dialog) {
      e.preventDefault(); e.stopImmediatePropagation();
      if (e.repeat && k === 13) return;
      if (k === 37 || k === 39) select(k === 37 ? 0 : 1);
      else if (k === 13) dialog.index ? leave() : stay();
      else if (k === 461 || k === 27 || k === 8) stay();
      return;
    }
    if (picker && e.isTrusted) {
      e.preventDefault(); e.stopImmediatePropagation();
      if (k === 38 || k === 40) { picker.at = Math.max(0, Math.min(picker.rows.length - 1, picker.at + (k === 38 ? -1 : 1))); drawPicker(); }
      else if (k === 13 && !e.repeat) choose();
      else if (k === 461 || k === 27 || k === 8) closePicker();
      return;
    }
    if (k === 404 || e.key === 'ColorF1Green') {
      if (!e.repeat && !ours) sleepPointer();
      return;
    }
    if (pointerAsleep()) {
      if (k === 1536 || k === 1537) { e.stopImmediatePropagation(); return; }
      if (k === 13 || (k >= 37 && k <= 40)) wakePointer();
    }
    if (k === 461 || k === 27) { e.preventDefault(); e.stopImmediatePropagation(); api.back(); }
  }, true);
  ['keyup', 'keypress'].forEach(function (name) {
    window.addEventListener(name, function (e) { if (dialog) { e.preventDefault(); e.stopImmediatePropagation(); } }, true);
  });
})();
