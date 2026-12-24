/* Runs inside YouTube's TV page (installed by scarletd/src/tube.rs, or tv/youtube.js, while YouTube is in front). It changes the size of
 * the thumbnails, turns the brightness of YouTube's own menus down, adds the size to the extended settings the YouTube app has, starts a
 * video that stayed black, and does what the remote's coloured buttons stand for in Scarlet. The app's own coloured buttons are off: its
 * extended settings open with BLUE.
 *
 * YouTube places its tiles itself: every list (yt-virtual-list) asks for the size of each item and only draws those in view.
 * So the shelves are zoomed with CSS, and the lists are told the same factor: the page's list gets shelves that much taller,
 * a shelf gets a row that much longer. Focus, scrolling and loading then work as before. */
(function () {
  'use strict';
  // Only YouTube's own page, not the frames in it or an address it moves to.
  if (window !== window.top || !/^\/tv\b/.test(location.pathname)) return;
  // Ten sizes: 9 is YouTube's own.
  var SIZES = { 1: 0.5, 2: 0.6, 3: 0.65, 4: 0.7, 5: 0.75, 6: 0.8, 7: 0.85, 8: 0.9, 9: 1, 10: 1.25 };
  var NAMES = { 1: 'Tiny', 2: 'Very small', 3: 'Very small', 4: 'Small', 5: 'Small', 6: 'Small', 7: 'Medium', 8: 'Medium', 9: 'Normal', 10: 'Large' };
  var OLD = { tiny: '2', small: '6', normal: '9', large: '10' };   // the four sizes before 2026-12-24
  // The rows under a playing title always hold three videos: those keep their size.
  var SECTION = 'YTLR-SECTION-LIST-RENDERER', PLAYER = 'ytlr-watch-page', LIST = 'yt-virtual-list';
  var old = window.__scarletYouTube;
  if (old) return;
  var state = { size: '9', light: 1 }, proto = null, broken = false, style = null, row = null, timer = 0;

  function factor() { return broken ? 1 : SIZES[state.size] || 1; }
  function fit(p, el) {
    var s = factor();
    if (s === 1 || !p || (el && el.closest(PLAYER))) return p;
    if (p.layout === 'vertical' && typeof p.getSize === 'function') {
      // Known once the list is in the page; until then it is not laid out for good.
      if (!el || !el.parentElement || el.parentElement.tagName !== SECTION) return p;
      var size = p.getSize;
      return Object.assign({}, p, { getSize: function (a, b) { return size(a, b) * s; } });
    }
    // A shelf as wide as the screen (80 rem). One outside the pages' lists stays as it is.
    if (p.layout === 'horizontal' && p.size === 80 && (!el || !el.isConnected || el.closest(SECTION)))
      return row80(p, s);
    return p;
  }
  // YouTube shortens its names anew with every release: the space before the first tile is found by its 6.5 rem.
  function row80(p, s) {
    var next = Object.assign({}, p, { size: 80 / s });
    for (var k in p) if (p[k] === 6.5) next[k] = 6.5 / s;
    return next;
  }
  function patch() {
    var any = document.querySelector(LIST), one = any && any.__instance;
    if (!one || proto) return !!proto;
    var P = Object.getPrototypeOf(one);
    if (!('el' in one) || !one.props || !one.props.layout) { broken = true; return false; }
    broken = false;
    Object.defineProperty(P, 'props', {
      configurable: true,
      get: function () {
        var el = this.el, where = !!(el && el.isConnected);
        if (this.__fit && this.__for === factor() && this.__in === where) return this.__fit;
        this.__for = factor(); this.__in = where;
        return (this.__fit = fit(this.__raw, el));
      },
      set: function (v) { this.__raw = v; this.__fit = null; }
    });
    proto = P;
    each(function (list) {
      var own = Object.getOwnPropertyDescriptor(list, 'props');
      if (own && 'value' in own) { delete list.props; list.props = own.value; }
    });
    return true;
  }
  function each(f) {
    var all = document.querySelectorAll(LIST);
    for (var i = 0; i < all.length; i++) if (all[i].__instance) f(all[i].__instance);
  }
  function css() {
    var s = factor(), t = '';
    if (s !== 1 && proto) {
      var list = 'body:not(.WEB_PAGE_TYPE_WATCH) ytlr-section-list-renderer>yt-virtual-list>div>div>*';
      t += list + '{zoom:' + s + '}' + list + ' ytlr-shelf-header{margin-left:' + (6.5 / s - 6.5).toFixed(4) + 'rem}' +
        list + ' yt-virtual-list[style*="width: 80rem"]{width:' + (80 / s) + 'rem!important}';
    }
    if (state.light < 1) {
      // Menus get a dark layer. Over a playing title only the controls get darker, never the picture.
      t += 'body:not(.WEB_PAGE_TYPE_WATCH)::after{content:"";position:fixed;left:0;top:0;right:0;bottom:0;background:rgba(0,0,0,' + (1 - state.light).toFixed(2) + ');z-index:2147483647;pointer-events:none}' +
        'body.WEB_PAGE_TYPE_WATCH ytlr-watch-page,body.WEB_PAGE_TYPE_WATCH yt-unified-overlay-stage,body.WEB_PAGE_TYPE_WATCH .ytaf-ui-container{filter:brightness(' + state.light + ')}';
    }
    t += '.scarletList{position:fixed;right:3rem;bottom:8rem;width:26rem;padding:1.4rem;border-radius:1.4rem;background:rgba(16,18,27,.96);color:#fff;z-index:2147483646;font:1.5rem/1 sans-serif}.scarletList b{display:block;padding:.4rem .9rem 1rem;font-size:1.7rem}.scarletList div{padding:.95rem;border-radius:.8rem;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.scarletList .on{background:#fff;color:#111}' +
      '.scarletSay{position:fixed;left:50%;bottom:6rem;transform:translateX(-50%);padding:.9rem 1.6rem;border-radius:3rem;background:rgba(16,18,27,.92);color:#fff;font:1.4rem/1 sans-serif;z-index:2147483646;transition:opacity .2s;pointer-events:none}' +
      '.scarletSize{display:block;margin:0 0 .4em;padding:.25em .6em;border:0;border-radius:.3em;background:rgba(255,255,255,.14);color:inherit;font:inherit}' +
      '.scarletSize:focus{outline:0;background:#fff;color:#111}';
    if (!style || !style.isConnected) {
      if (!document.head) return;
      style = document.createElement('style');
      document.head.appendChild(style);
    }
    if (style.textContent !== t) style.textContent = t;
  }
  // The YouTube app's extended settings: ◀ ▶ on this line change the size, OK goes to the next one.
  function step(by) {
    var next = String(Math.max(1, Math.min(10, +state.size + by)));
    if (next === state.size) return;
    set({ size: next });
    if (window.scarletYouTubeSaved) window.scarletYouTubeSaved(JSON.stringify({ size: state.size }));
  }
  function option() {
    var panel = document.querySelector('.ytaf-ui-container');
    if (!panel) return;
    if (!row || !row.isConnected) {
      row = document.createElement('button');
      row.type = 'button'; row.className = 'scarletSize';
      row.addEventListener('click', function () { if (state.size === '10') { set({ size: '1' }); step(0); if (window.scarletYouTubeSaved) window.scarletYouTubeSaved('{"size":"1"}'); } else step(1); });
      row.addEventListener('keydown', function (e) {
        if (e.keyCode !== 37 && e.keyCode !== 39) return;
        e.preventDefault(); e.stopPropagation(); step(e.keyCode === 37 ? -1 : 1);
      }, true);
      var title = panel.querySelector('h1');
      panel.insertBefore(row, title ? title.nextSibling : panel.firstChild);
    }
    var text = 'Thumbnail size  ◀ ' + new Array(+state.size + 1).join('■') + new Array(11 - state.size).join('□') + ' ▶  ' + NAMES[state.size] + ' ' + Math.round(SIZES[state.size] * 100) + '%';
    if (row.textContent !== text) row.textContent = text;
  }

  /* ---- the player ---- */
  function player() { return document.querySelector('.html5-video-player'); }
  function watching() { return /WEB_PAGE_TYPE_WATCH/.test(document.body && document.body.className); }
  function video() { var p = player(); return p && p.querySelector('video') || document.querySelector('video'); }
  /* A video sometimes opens and stays black until Play is pressed. One that has not played yet, two seconds after its page came and
   * without a key from the viewer, is started; three times at most. */
  var film = { id: '', at: 0, played: false, tries: 0, held: false };
  function place() { var m = /[?&]v=([\w-]+)/.exec(location.hash); return m ? m[1] : ''; }
  function wake() {
    var id = watching() && !document.hidden ? place() : '';
    if (id !== film.id) film = { id: id, at: Date.now(), played: false, tries: 0, held: false };
    var v = id && video(), p = id && player();
    if (!v || !p || film.played || film.held) return;
    if (!v.paused && v.currentTime > 0) { film.played = true; return; }
    if (film.tries >= 3 || Date.now() - film.at < 2000 + film.tries * 2500) return;
    var s = typeof p.getPlayerState === 'function' ? p.getPlayerState() : 0;
    if (s === 1 || s === 3 || s === 0) return;      // it plays, it loads, it ended
    film.tries++;
    try { p.playVideo(); } catch (e) { /* the page's own Play stays */ }
  }

  /* ---- the coloured buttons ---- */
  var list = null, said = 0, sayer = null;
  function say(text) {
    if (!sayer || !sayer.isConnected) {
      sayer = document.createElement('div'); sayer.className = 'scarletSay';
      document.body.appendChild(sayer);
    }
    sayer.textContent = text; sayer.style.opacity = 1;
    clearTimeout(said); said = setTimeout(function () { sayer.style.opacity = 0; }, 1800);
  }
  function tracks(p) { try { return p.getOption('captions', 'tracklist', { includeAsr: true }) || []; } catch (e) { return []; } }
  function trackName(t) { return t.displayName || t.languageName || t.languageCode || 'Subtitles'; }
  function current(p) { try { var t = p.getOption('captions', 'track'); return t && t.languageCode ? t : null; } catch (e) { return null; } }
  var last = null;
  function caption(p, t) {
    try { p.loadModule('captions'); } catch (e) { /* it is there */ }
    p.setOption('captions', 'track', t || {});
    if (t) last = t;
    say(t ? 'Subtitles · ' + trackName(t) : 'Subtitles off');
  }
  function subs(p) {
    var now = current(p), on = typeof p.isSubtitlesOn === 'function' ? p.isSubtitlesOn() : !!now;
    if (on) { last = now || last; return caption(p, null); }
    try { p.loadModule('captions'); } catch (e) { /* it is there */ }
    // The list of tracks comes with the module, a moment later.
    setTimeout(function () {
      var all = tracks(p);
      if (!all.length) return say('This video has no subtitles');
      caption(p, last && all.filter(function (t) { return t.vssId === last.vssId; })[0] || all.filter(function (t) { return /^en/.test(t.languageCode); })[0] || all[0]);
    }, tracks(p).length ? 0 : 500);
  }
  function close() { if (list) { list.el.remove(); list = null; } }
  function draw() {
    list.el.innerHTML = '';
    var head = document.createElement('b'); head.textContent = 'Subtitles'; list.el.appendChild(head);
    var from = Math.max(0, Math.min(list.at - 4, list.rows.length - 9));
    list.rows.slice(from, from + 9).forEach(function (r, i) {
      var d = document.createElement('div'); d.textContent = (r.on ? '✓ ' : '') + r.name;
      if (from + i === list.at) d.className = 'on';
      d.addEventListener('click', function () { list.at = from + i; pick(); });
      list.el.appendChild(d);
    });
  }
  function pick() { var r = list.rows[list.at], p = player(); close(); if (p) caption(p, r.track); }
  function captionList(p) {
    if (list) return close();
    try { p.loadModule('captions'); } catch (e) { /* it is there */ }
    setTimeout(function () {
      var all = tracks(p), now = current(p), on = typeof p.isSubtitlesOn === 'function' ? p.isSubtitlesOn() : !!now;
      if (!all.length) return say('This video has no subtitles');
      var rows = [{ name: 'Off', track: null, on: !on }].concat(all.map(function (t) { return { name: trackName(t), track: t, on: !!(on && now && (t.vssId ? t.vssId === now.vssId : t.languageCode === now.languageCode)) }; }));
      list = { el: document.createElement('div'), rows: rows, at: Math.max(0, rows.findIndex(function (r) { return r.on; })) };
      list.el.className = 'scarletList'; document.body.appendChild(list.el); draw();
    }, tracks(p).length ? 0 : 500);
  }
  function smaller(p) {
    if (typeof p.getSubtitlesUserSettings !== 'function') return;
    // YouTube's steps: -2 is 50 %, -1 is 75 %.
    var now = p.getSubtitlesUserSettings() || {}, to = now.fontSizeIncrement === -2 ? -1 : -2;
    p.updateSubtitlesUserSettings({ fontSizeIncrement: to });
    say('Subtitle size · ' + (to === -2 ? 50 : 75) + '%');
  }
  function soundtrack(p) {
    var all = typeof p.getAvailableAudioTracks === 'function' ? p.getAvailableAudioTracks() : [], info = function (t) { return t && t.getLanguageInfo ? t.getLanguageInfo() : {}; };
    var now = info(p.getAudioTrack && p.getAudioTrack()), english = function (i) { return /^en/i.test(i.id || '') || /^english/i.test(i.name || ''); };
    if (all.length < 2) return say('This video has one soundtrack');
    var own = all.filter(function (t) { return info(t).isDefault || /original/i.test(info(t).name || ''); })[0];
    var en = all.filter(function (t) { return english(info(t)); })[0];
    var to = english(now) ? own && !english(info(own)) ? own : all.filter(function (t) { return !english(info(t)); })[0] : en;
    if (!to) return say(english(now) ? 'The original is English' : 'No English soundtrack');
    p.setAudioTrack(to); say('Soundtrack · ' + (info(to).name || 'changed'));
  }
  /* The bar under a playing video. YouTube shows it at any arrow key and takes it away with BACK. */
  function barShown() {
    var c = document.querySelector('ytlr-watch-default, [idomkey="controls"]');
    if (!c) return false;
    for (var e = c; e && e !== document.body; e = e.parentElement) { var s = getComputedStyle(e); if (s.display === 'none' || s.visibility === 'hidden' || +s.opacity < 0.05) return false; }
    return c.getBoundingClientRect().height > 0;
  }
  function press(code) {
    ['keydown', 'keyup'].forEach(function (type) {
      var e = new KeyboardEvent(type, { bubbles: true, cancelable: true });
      Object.defineProperty(e, 'keyCode', { value: code }); Object.defineProperty(e, 'which', { value: code });
      (document.activeElement || document.body).dispatchEvent(e);
    });
  }
  function key(name) {
    var p = player(), panel = document.querySelector('.ytaf-ui-container');
    if (name === 'settings') {
      close();
      if (panel && window.ytaf_showOptionsPanel) window.ytaf_showOptionsPanel(panel.style.display === 'none');
      return null;
    }
    if (!p || !watching()) return null;
    if (name === 'bar') { close(); var on = barShown(); press(on ? 27 : 40); return !on; }
    if (name === 'subs') subs(p);
    else if (name === 'list') captionList(p);
    else if (name === 'size') smaller(p);
    else if (name === 'audio') soundtrack(p);
    return null;
  }
  // Before the app's own listener, which has its settings on GREEN and "audio only" on BLUE.
  var COLOURS = { 403: 'bar', 404: 'subs', 405: 'list', 406: 'settings', 172: 'subs', 170: 'list', 167: 'settings', 191: 'settings' };
  ['keydown', 'keypress', 'keyup'].forEach(function (type) {
    window.addEventListener(type, function (e) {
      var code = e.keyCode || e.charCode, name = COLOURS[code];
      if (name && (code > 400 || e.charCode === code && !/INPUT|TEXTAREA/.test(e.target && e.target.tagName))) {
        e.preventDefault(); e.stopImmediatePropagation();
        if (type === 'keydown' && !e.repeat) key(name);
        return;
      }
      if (list) {
        e.preventDefault(); e.stopImmediatePropagation();
        if (type !== 'keydown') return;
        if (code === 38 || code === 40) { list.at = Math.max(0, Math.min(list.rows.length - 1, list.at + (code === 38 ? -1 : 1))); draw(); }
        else if (code === 13 && !e.repeat) pick();
        else if (code === 27 || code === 461 || code === 8) close();
        return;
      }
      // Play or OK pressed on a video that has not started: the viewer decides from here on.
      if (type === 'keydown' && watching() && e.isTrusted && (code === 13 || code === 19 || code === 413 || code === 415)) film.held = true;
    }, true);
  });
  function relayout() {
    if (!proto) return;
    each(function (list) { list.__fit = null; });
    // The page's list first: it makes or drops the shelves that lay themselves out next.
    if (typeof proto.A !== 'function') return;      // then the change shows on the next page
    ['vertical', 'horizontal'].forEach(function (way) {
      each(function (list) {
        if (list.__raw && list.__raw.layout === way && list.el && list.el.isConnected && list.el.closest(SECTION)) {
          try { list.A(); } catch (e) { /* a shelf that just left the page */ }
        }
      });
    });
  }
  /* A row YouTube laid out before this script came keeps its old places, and at the start YouTube puts them back once more: a row
   * whose first tile still stands at YouTube's own 6.5 rem is laid out again until it does not. */
  function settle() {
    if (!proto || typeof proto.A !== 'function') return;
    var s = factor();
    each(function (list) {
      if (!list.el || !list.el.isConnected || !list.__raw || list.__raw.layout !== 'horizontal' ||
        !list.el.closest(SECTION) || list.el.closest(PLAYER)) return;
      if (list.__laid !== s) list.__again = 0;
      // Only a row that is scaled, and 40 times at most: one YouTube means to stand there is left alone.
      var stale = s !== 1 && list.__raw.size === 80 && list.__again < 40 && list.el.querySelector('[style*="translateX(6.5rem)"]');
      if (!stale && (list.__laid === s || (s === 1 && !list.__laid))) return;
      if (list.__laid === s) list.__again++;
      list.__laid = s; list.__fit = null;
      try { list.A(); } catch (e) { /* a shelf that just left the page */ }
    });
  }
  function set(next) {
    var size = OLD[next.size] || (SIZES[next.size] ? String(next.size) : state.size), changed = size !== state.size;
    state = { size: size, light: next.light > 0 && next.light <= 1 ? next.light : state.light };
    patch(); css(); option();
    if (changed) relayout();
    return state;
  }
  // The app says at its start which button opens its settings.
  function notice() {
    var all = document.querySelectorAll('.ytaf-notification-container *');
    for (var i = 0; i < all.length; i++) if (!all[i].children.length && /\[GREEN\]/.test(all[i].textContent)) all[i].textContent = all[i].textContent.replace('[GREEN]', '[BLUE]').replace('YTAF configuration screen', 'the extended settings');
  }
  // The lists and the options appear while the page loads; then this looks only now and again.
  var looks = 0;
  function take() {
    var had = !!proto;
    if (patch() && !had) { css(); relayout(); }
  }
  function look() {
    take(); css(); option(); settle(); wake();
    clearTimeout(timer);
    timer = setTimeout(look, ++looks < 40 || looks < 120 && !(proto && row) ? 250 : film.id && !film.played ? 500 : 5000);
  }
  /* The flicker at the start (the owner, 2026-12-24): YouTube drew its first rows in its own size, and up to a quarter of a second later
   * they got the chosen one. Each change of the page is looked at before it is drawn, for the first half minute. */
  if (window.MutationObserver) {
    var watcher = new MutationObserver(function () { if (!proto) take(); if (proto) settle(); notice(); });
    var begin = function () { watcher.observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ['style'] }); };
    if (document.documentElement) begin(); else document.addEventListener('readystatechange', begin, { once: true });
    setTimeout(function () { watcher.disconnect(); }, 30000);
  }
  window.addEventListener('hashchange', function () { setTimeout(look, 0); });
  window.__scarletYouTube = { set: set, key: key, state: function () { return Object.assign({ patched: !!proto, broken: broken }, state); } };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', look); else look();
})();
