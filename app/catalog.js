// A local document keeps each catalog's styles, player and key handlers isolated.
// Only the selected catalog is loaded. Removing the layer releases the entire document.
(function (A) {
  'use strict';
  A.openCatalog = function (kind, initialId, episode, season, section, returnToScarlet, detailsOnly) {
    if (kind !== 'tv' && kind !== 'anime') return;
    const box = document.createElement('div'), frame = document.createElement('iframe');
    box.className = 'catalogLayer';
    frame.className = 'f';
    frame.title = kind === 'tv' ? 'ReWatched' : 'ReAnime';
    frame.allow = 'autoplay; fullscreen';
    box.appendChild(frame);
    let controller, timer, lastFocus, finalSync, closed = false;
    const layer = {
      el: box, instant: true, catalog: true, kind,
      onBack() {
        if (controller) controller.back();
        else if (returnToScarlet === true) closeCatalog();
        else return false;
        return true;
      },
      onFocus() { layer.syncFocus(true); },
      syncFocus(active) {
        if (!frame.isConnected) return;
        frame.inert = !active;
        if (!active) {
          lastFocus = frame.contentDocument?.activeElement;
          frame.blur();
        } else if (document.activeElement !== frame) {
          frame.focus();
          if (lastFocus?.isConnected) lastFocus.focus({ preventScroll: true });
        }
      },
      onClose() {
        closed = true;
        finalSync = A.syncList?.(kind,true);
        clearInterval(timer);
        observer.disconnect();
        document.documentElement?.classList?.remove('uiPlaying');
        frame.catalog = null;
      }
    };
    // Only an explicit catalog exit should return focus. Home, relaunch and
    // replacing this layer must never bring a background app to the front.
    function closeCatalog() {
      if (closed || A.topLayer() !== layer || document.hidden) return;
      A.popLayer(layer);
      if (returnToScarlet !== true) return;
      const version = A.actionVersion?.(), view = A.S.view;
      function resume() {
        if (document.hidden || A.topLayer() || A.S.cc || A.S.view !== view || A.actionVersion?.() !== version) return;
        A.tryLaunch('com.aurora.scarlet').catch(() => {});
      }
      if (!finalSync) return resume();
      let timeout;
      return Promise.race([finalSync,new Promise(resolve => { timeout = setTimeout(resolve, 2800); })])
        .finally(() => clearTimeout(timeout)).then(resume,resume);
    }
    function theme() {
      const root = frame.contentDocument?.documentElement;
      if (!root) return;
      const css = getComputedStyle(document.body);
      for (const prop of ['--glass-img','--glass-color','--liquid-edge','--liquid-depth','--liquid-plain',
        '--liquid-leaf','--liquid-leaf-on','--liquid-scrim','--glass-tint','--ta','--tk','--te','--ton','--td','--glass-keep','--ui-light']) {
        const value = css.getPropertyValue(prop).trim();
        const next = value === 'none' ? '' : value;
        if (root.style.getPropertyValue(prop) !== next) root.style.setProperty(prop, next);
      }
      const tinted = !!document.body.classList?.contains('tinted');
      if (root.classList && root.classList.contains('tinted') !== tinted) root.classList.toggle('tinted', tinted);
      const dim = !!document.documentElement?.classList?.contains('uiDim');
      if (root.classList && root.classList.contains('uiDim') !== dim) root.classList.toggle('uiDim', dim);
      if (root.style.getPropertyValue('--launcher-font') !== css.fontFamily) root.style.setProperty('--launcher-font', css.fontFamily);
    }
    const observer = new MutationObserver(theme);
    const valid = kind === 'tv' ? /^(tv|movie)-[0-9]{1,12}$/ : /^[a-z0-9-]{2,260}$/;
    const initial = typeof initialId === 'string' && valid.test(initialId) ? { id: initialId } : null;
    if (initial && Number.isSafeInteger(episode) && episode > 0 && episode <= 999999) {
      initial.ep = episode;
      if (!detailsOnly) initial.play = true;
    }
    if(initial){
      if (kind === 'tv' && Number.isSafeInteger(season) && season >= 0 && season < 10000) initial.season = season;
    }
    frame.catalog = {
      midnight: document.body?.dataset?.overallTheme === 'midnight',
      syncList() { if (!closed) A.syncList?.(kind,true); },
      syncPreferences(prefs) { if (!closed && A.syncCatalogOptions) A.syncCatalogOptions(kind,prefs); },
      initial,
      fromScarlet: returnToScarlet === true,
      section: ['Library','Search','Settings',...(kind === 'tv' ? ['Movies','Shows','Anime','Live TV','Schedule'] : ['Discover','Schedule'])].includes(section) ? section : '',
      async read(query) {
        if (closed) throw Error('Catalog closed');
        const reply = await A.api('/catalog/' + kind, query, 64000);
        if (reply.error) throw Error(reply.error);
        return reply.result;
      },
      browser(url) { return A.tryLaunch('com.webos.app.browser', { target: url }); },
      playTitle(path) {
        if (kind !== 'tv' || closed || document.hidden || A.topLayer() !== layer) return Promise.resolve(false);
        return A.api('/launch', { id: 'com.aurora.tvplayer', params: { path } }, 15000)
          .then(reply => reply.returnValue === true, () => false);
      },
      // The hosted player's last episode and position (aurorad, 2.6.3): { key, season, n, time, duration, at } or null.
      lastPlayback() {
        if (kind !== 'tv' || closed) return Promise.resolve(null);
        return A.api('/tvplayer/last', null, 3000).then(reply => reply && reply.last || null, () => null);
      },
      close: closeCatalog,
      ready(api) {
        controller = api;
        for (const event of ['keydown','pointerdown','wheel']) {
          frame.contentDocument.addEventListener(event, A.catalogActivity, { passive: true });
        }
        theme();
        observer.observe(document.body, { attributes: true, attributeFilter: ['data-glass-tint','data-glass-strength','class','style'] });
        observer.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'class'] });
        // The dark layer of Dim menus leaves the picture alone while a title is open.
        const player = frame.contentDocument.getElementById?.('player');
        const open = () => document.documentElement?.classList?.toggle('uiPlaying', !closed && !!player.firstElementChild);
        if (player) { new MutationObserver(open).observe(player, { childList: true }); open(); }
        layer.syncFocus(A.topLayer() === layer);
        timer = setInterval(() => {
          if (!document.hidden && api.playing()) A.api('/cmd/media-active', null, 2000).catch(() => {});
        }, 3000);
      }
    };
    frame.srcdoc = '<!doctype html><html lang="en"><head><meta charset="utf-8">' +
      '<meta http-equiv="Content-Security-Policy" content="default-src \'self\'; img-src https: data: \'self\'; media-src https: blob: http://127.0.0.1:7777; frame-src https://flixcloud.cc; style-src \'self\' \'unsafe-inline\'; object-src \'none\'; base-uri \'none\'">' +
      '<link rel="stylesheet" href="catalog/' + kind + '.css"><link rel="stylesheet" href="catalog/glass.css"></head>' +
      '<body class="glass aurora"><div id="app"><div class="startup" role="status" aria-label="Loading"><div class="spinner"></div></div></div>' +
      '<div id="overlay"></div><div id="player"></div><div id="notice" role="status"></div>' +
      '<script src="catalog/motion.js"></script><script src="catalog/' + kind + '.js"></script></body></html>';
    A.pushLayer(layer);
    A.S.okDown = false;
  };
})(window.Aurora);
