/* The optional themed catalog hands playback and titles to PlxNative. */
(function () {
  'use strict';
  var A = window.Aurora, el = A.el, button = A.button;
  var view = document.getElementById('viewPlex');
  var sections = [], selected = '', count = 0, total = 0, revision = 0, loading = false, launching = false;
  var list, more, lastTitle = null;

  function api(path, body) { return A.api('/plex/' + path, body, 25000); }
  function visible() { return A.S.view === 'plex' && !document.hidden; }
  function current(request) { return request === revision && A.S.view === 'plex'; }
  function focus(node) { if (node && visible() && !A.S.cc && !A.topLayer()) A.setFocus(node); }
  function native(params) { A.openNativePlex(params); }
  function nativeSettings() { return A.openPcSettings(); }
  function message(text, label, action) {
    view.textContent = '';
    var box = el('div', 'pcMessage');
    box.appendChild(el('p', '', text));
    if (label) box.appendChild(button('btn', label, action));
    box.appendChild(button('btn', 'Open PC player', function () { native(); }));
    view.appendChild(box); focus(box.querySelector('.f'));
    return box;
  }
  function pollLink(request) {
    if (!current(request)) return;
    api('status').then(function (status) {
      if (!current(request)) return;
      if (status.linked) return open();
      if (!status.linking) return message('The Plex code expired.', 'Get another code', link);
      setTimeout(function () { pollLink(request); }, 2000);
    }).catch(function () {
      if (current(request)) message('Could not check the Plex code.', 'Try again', open);
    });
  }
  function link() {
    libraries = null;
    var request = ++revision;
    message('Getting a Plex sign-in code…');
    api('link', {}).then(function (status) {
      if (!current(request)) return;
      message('Enter ' + status.code + ' at plex.tv/link.', 'Cancel', function () {
        revision++;
        message('Link your Plex account to use the themed catalog.', 'Link Plex', link);
      });
      setTimeout(function () { pollLink(request); }, 2000);
    }).catch(function () {
      if (current(request)) message('Could not get a Plex sign-in code.', 'Try again', link);
    });
  }
  /* next (2.5.5): the episodes after this one in a show Aurora grouped from file names (the Torrents library). Plex keeps
     those files as films with no queue, so the PC player shows Next in its bar only for the keys Aurora names
     (parameters.aurora.next, native/pc-next.patch). */
  function play(key, isShow, layer, next) {
    if (launching) return;
    var origin = revision;
    launching = true;
    api('native?key=' + encodeURIComponent(key) + (isShow ? '&action=open' : '')).then(function (params) {
      if (next && next.length && params && params.aurora) params.aurora.next = next.slice(0, 200);
      if (visible() && origin === revision && A.topLayer() === layer) return A.openNativePlex(params, true);
    }).catch(function () {
      if (visible() && origin === revision) A.toast('Could not open this title in PC player');
    }).then(function () { launching = false; });
  }
  function episodes(show) {
    var box = el('div', 'panel pcEpisodeList'), wrap = el('div', 'gridWrap panelWrap'), layer;
    box.appendChild(el('h3', '', show.title));
    box.appendChild(wrap);
    layer = A.pushLayer({ el: box });
    function load() {
      wrap.textContent = 'Loading episodes…';
      api('episodes?section=' + encodeURIComponent(selected) + '&group=' + encodeURIComponent(show.key)).then(function (reply) {
        if (!box.isConnected) return;
        wrap.textContent = '';
        var items = reply.items || [], rows = document.createDocumentFragment();
        items.forEach(function (episode, index) {
          var label = 'S' + episode.season + ' E' + episode.episode + ' · ' + (episode.title || show.title);
          rows.appendChild(button('row', label, function () {
            play(episode.key, false, layer, items.slice(index + 1).map(function (later) { return String(later.key); })
              .filter(function (later) { return /^\d{1,20}$/.test(later); }));
          }));
        });
        wrap.appendChild(rows);
        if (!wrap.children.length) wrap.textContent = 'No episodes found.';
        if (A.topLayer() === layer) A.setFocus(wrap.querySelector('.f'));
      }).catch(function () {
        if (!box.isConnected) return;
        wrap.textContent = '';
        wrap.appendChild(button('btn', 'Retry episodes', load));
        if (A.topLayer() === layer) A.setFocus(wrap.firstChild);
      });
    }
    load();
  }
  function poster(item) {
    var title = item.show || item.title || 'Untitled';
    var card = button('poster', undefined, function () {
      lastTitle = card;
      if (item.type === 'torrentShow') return episodes(item);
      return play(item.key, item.type === 'show', A.topLayer());
    });
    var art = el('div', 'pPic');
    art.appendChild(el('span', 'letter', title.charAt(0)));
    if (item.poster) {
      var picture = el('img');
      picture.alt = ''; picture.decoding = 'async'; picture.loading = 'lazy';
      picture.onerror = function () { picture.remove(); };
      picture.src = item.poster.charAt(0) === '/' ? A.API + item.poster : item.poster;
      art.appendChild(picture);
    }
    if (item.offset && item.duration && !item.watched) {
      var progress = el('span', 'pcProgress');
      progress.style.width = Math.min(100, Math.max(0, 100 * item.offset / item.duration)) + '%';
      art.appendChild(progress);
    }
    card.appendChild(art);
    card.appendChild(el('div', 'pName', title));
    var detail = item.show && item.season != null ? 'S' + item.season + (item.episode == null ? '' : ' E' + item.episode) : item.year;
    card.appendChild(el('div', 'pSub', detail == null ? '' : String(detail)));
    return card;
  }
  function page(request) {
    if (loading) return;
    loading = true; more.textContent = 'Loading…';
    api('items?section=' + encodeURIComponent(selected) + '&start=' + count + '&size=48').then(function (reply) {
      if (!current(request)) return;
      var items = Array.isArray(reply.items) ? reply.items : [];
      var first = count === 0, fragment = document.createDocumentFragment();
      items.forEach(function (item) { fragment.appendChild(poster(item)); });
      var firstCard = fragment.firstChild;
      list.insertBefore(fragment, more);
      count += items.length;
      total = Number(reply.total) || count;
      loading = false;
      more.textContent = count ? 'Load more' : 'No titles found';
      if (items.length && count >= total) {
        if (A.S.focus === more) focus(firstCard);
        more.remove();
      } else if (!items.length) {
        total = count; more.classList.add('hidden');
        if (!count) list.appendChild(el('p', 'empty', 'No titles found.'));
        if (A.S.focus === more) focus(view.querySelector('.pcLibraries .on'));
      }
      if (first && firstCard && !view.contains(A.S.focus)) focus(firstCard);
    }).catch(function () {
      if (!current(request)) return;
      loading = false; more.textContent = 'Retry library';
    });
  }
  function select(section) {
    var request = ++revision;
    selected = section; count = 0; total = 0; loading = false; lastTitle = null;
    view.textContent = '';
    var rail = el('nav', 'pills pcLibraries viewGlass'), wrapper = el('div', 'gridWrap pcPosters');
    sections.forEach(function (entry) {
      rail.appendChild(button('pillBtn' + (entry.key === selected ? ' on' : ''), entry.title, function () { select(entry.key); }));
    });
    rail.appendChild(button('pillBtn', 'Settings', nativeSettings));
    list = el('div', 'grid posters');
    more = button('btn pcMore', 'Loading…', function () { page(request); });
    list.appendChild(more); wrapper.appendChild(list);
    view.appendChild(rail); view.appendChild(wrapper);
    if (A.placeGlass) A.placeGlass();             // the rail's glass lines up with the wallpaper (pc-appearance.css)
    focus(rail.querySelector('.on')); page(request);
  }
  // Opening during prefetch shares the pending read. Never retain a failed or unlinked check.
  var libraryRead = null, libraries = null, librariesAt = 0;
  function readLibraries() {
    if (libraryRead) return libraryRead;
    var age = Date.now() - librariesAt;
    if (libraries && age >= 0 && age < 30000) return Promise.resolve(libraries);
    libraryRead = api('status').then(function (status) {
      if (!status.linked) return null;
      return api('sections').then(function (reply) {
        if (Array.isArray(reply.sections) && reply.sections.length) {
          libraries = reply; librariesAt = Date.now();
        }
        return reply;
      });
    }).finally(function () { libraryRead = null; });
    return libraryRead;
  }
  function open() {
    var request = ++revision;
    view.dataset.theme = A.cfg.pcTheme || 'classic';
    view.textContent = '';
    readLibraries().then(function (reply) {
      if (!current(request)) return;
      if (!reply) return message('Link your Plex account to use the themed catalog.', 'Link Plex', link);
      sections = Array.isArray(reply.sections) ? reply.sections : [];
      if (!sections.length) return message('No libraries were found.', 'Refresh', open);
      var saved = A.cfg.plexLibs || {}, order = Array.isArray(saved.order) ? saved.order : [];
      sections = sections.map(function (section, index) {
        var position = order.indexOf(section.key);
        return { key: section.key, title: (saved.names || {})[section.key] || section.title,
          position: position < 0 ? order.length + index : position };
      }).sort(function (a, b) { return a.position - b.position; });
      select(sections.some(function (entry) { return entry.key === selected; }) ? selected : sections[0].key);
    }).catch(function () {
      if (current(request)) message('Could not load your Plex libraries.', 'Try again', open);
    });
  }
  A.pcCatalog = { warm: readLibraries, open: open, resume: function () {
    if (!view.querySelector('.pcLibraries')) return open();
    focus(lastTitle && lastTitle.isConnected ? lastTitle : view.querySelector('.pcLibraries .on'));
  } };
})();
