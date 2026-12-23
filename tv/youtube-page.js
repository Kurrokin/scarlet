/* Runs inside YouTube's TV page (installed by tv/youtube.js while YouTube is in front). It changes the size of the thumbnails,
 * turns the brightness of YouTube's own menus down, and adds the size to the options the YouTube app opens with GREEN.
 *
 * YouTube places its tiles itself: every list (yt-virtual-list) asks for the size of each item and only draws those in view.
 * So the shelves are zoomed with CSS, and the lists are told the same factor: the page's list gets shelves that much taller,
 * a shelf gets a row that much longer. Focus, scrolling and loading then work as before. */
(function () {
  'use strict';
  // Only YouTube's own page, not the frames in it or an address it moves to.
  if (window !== window.top || !/^\/tv\b/.test(location.pathname)) return;
  var SIZES = { tiny: 0.6, small: 0.8, normal: 1, large: 1.25 };
  var NAMES = { tiny: 'Very small', small: 'Small', normal: 'Normal', large: 'Large' };
  // The rows under a playing title always hold three videos: those keep their size.
  var SECTION = 'YTLR-SECTION-LIST-RENDERER', PLAYER = 'ytlr-watch-page', LIST = 'yt-virtual-list';
  var old = window.__scarletYouTube;
  if (old) return;
  var state = { size: 'normal', light: 1 }, proto = null, broken = false, style = null, row = null, timer = 0;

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
    t += '.scarletSize{display:block;margin:0 0 .4em;padding:.25em .6em;border:0;border-radius:.3em;background:rgba(255,255,255,.14);color:inherit;font:inherit}' +
      '.scarletSize:focus{outline:0;background:#fff;color:#111}';
    if (!style || !style.isConnected) {
      if (!document.head) return;
      style = document.createElement('style');
      document.head.appendChild(style);
    }
    if (style.textContent !== t) style.textContent = t;
  }
  // The YouTube app's own options (GREEN): OK on this line goes to the next size.
  function option() {
    var panel = document.querySelector('.ytaf-ui-container');
    if (!panel) return;
    if (!row || !row.isConnected) {
      row = document.createElement('button');
      row.type = 'button'; row.className = 'scarletSize';
      row.addEventListener('click', function () {
        var keys = Object.keys(SIZES);
        set({ size: keys[(keys.indexOf(state.size) + 1) % keys.length] });
        if (window.scarletYouTubeSaved) window.scarletYouTubeSaved(JSON.stringify({ size: state.size }));
      });
      var title = panel.querySelector('h1');
      panel.insertBefore(row, title ? title.nextSibling : panel.firstChild);
    }
    var text = 'Thumbnail size: ' + NAMES[state.size];
    if (row.textContent !== text) row.textContent = text;
  }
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
    var size = SIZES[next.size] ? next.size : state.size, changed = size !== state.size;
    state = { size: size, light: next.light > 0 && next.light <= 1 ? next.light : state.light };
    patch(); css(); option();
    if (changed) relayout();
    return state;
  }
  // The lists and the options appear while the page loads; then this looks only now and again.
  var looks = 0;
  function look() {
    var had = !!proto;
    if (patch() && !had) { css(); relayout(); }
    css(); option(); settle();
    clearTimeout(timer);
    timer = setTimeout(look, ++looks < 40 || looks < 120 && !(proto && row) ? 250 : 5000);
  }
  window.__scarletYouTube = { set: set, state: function () { return Object.assign({ patched: !!proto, broken: broken }, state); } };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', look); else look();
})();
