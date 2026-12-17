/* Search, the content shelf and Cinema Mode. Information comes from TMDB (through aurorad); nothing is streamed here. */
(function () {
  'use strict';
  var A = window.Aurora, S = A.S, hooks = A.hooks, el = A.el, button = A.button;

  var status = A.mediaStatus || { configured: false };
  function checkStatus() {
    return A.api('/media/status').then(function (s) { A.mediaStatus = status = s; return s; }).catch(function () { status = { configured: false, offline: true }; return status; });
  }
  function query(path, params) {
    var q = Object.keys(params || {}).filter(function (k) { return params[k]; })
      .map(function (k) { return k + '=' + encodeURIComponent(params[k]); }).join('&');
    return A.api('/media/' + path + (q ? '?' + q : ''));
  }
  var KEY_HELP = 'Search and recommendations need your own free TMDB key. Save it as tv/tmdb.key on your PC, then deploy again.';

  /* ------------------------------------------------------------ which installed app has it */
  var SERVICES = [
    { provider: /netflix/i, app: /netflix/i },
    { provider: /amazon|prime video/i, app: /prime video|amazon/i },
    { provider: /disney/i, app: /disney/i },
    { provider: /apple tv/i, app: /apple tv/i },
    { provider: /^(hbo )?max\b|hbo/i, app: /^(hbo )?max$|hbo/i },
    { provider: /crunchyroll/i, app: /crunchyroll/i },
    { provider: /paramount/i, app: /paramount/i },
    { provider: /mubi/i, app: /mubi/i },
    { provider: /youtube/i, app: /^youtube$/i }
  ];
  function appFor(service) {
    return Object.keys(S.apps).find(function (id) { return service.app.test(S.apps[id].title || ''); });
  }
  function appsForProviders(names) {
    var out = [];
    names.forEach(function (n) {
      SERVICES.forEach(function (s) {
        if (!s.provider.test(n)) return;
        var id = appFor(s);
        if (id && out.indexOf(id) < 0) out.push(id);
      });
    });
    return out;
  }
  function serviceOfApp(id) {
    var a = S.apps[id];
    return a && SERVICES.find(function (s) { return s.app.test(a.title || ''); });
  }
  // TMDB ids of the services that have an app on this TV
  function providerIds(type, only) {
    return query('providers', { type: type }).then(function (r) {
      return (r.providers || []).filter(function (p) {
        return SERVICES.some(function (s) { return (only ? s === only : appFor(s)) && s.provider.test(p.name); });
      }).map(function (p) { return p.id; }).slice(0, 12).join(',');
    });
  }

  function meta(item, extra) {
    var parts = [item.type === 'tv' ? 'Series' : 'Movie', item.year, (item.genres || []).join(', ')];
    if (extra && extra.runtime) parts.push(Math.floor(extra.runtime / 60) + ' h ' + (extra.runtime % 60) + ' min');
    if (extra && extra.seasons) parts.push(extra.seasons + (extra.seasons === 1 ? ' season' : ' seasons'));
    if (item.rating) parts.push('★ ' + item.rating);
    return parts.filter(Boolean).join('  ·  ');
  }

  function leave(then) { A.closeLayers(); A.closeCC(); then(); }
  function openTrailer(key) {
    leave(function () {
      A.tryLaunch('youtube.leanback.v4', { contentTarget: 'https://www.youtube.com/tv?v=' + key }).then(function (ok) {
        if (!ok) A.toast('Could not open YouTube');
      });
    });
  }

  // Details block: title, facts, overview and the buttons. show(item) can be called repeatedly.
  function detailsBlock(extraButtons) {
    var box = el('div', 'details');
    var title = el('div', 'dTitle'), facts = el('div', 'dMeta'), over = el('div', 'dOver'), where = el('div', 'dWhere'), btns = el('div', 'buttons');
    [title, facts, over, where, btns].forEach(function (n) { box.appendChild(n); });
    var seq = 0, timer = 0;
    function drawButtons(watch, trailer) {
      var hadFocus = S.focus && btns.contains(S.focus), name = hadFocus ? S.focus.textContent : '';
      btns.innerHTML = '';
      watch.forEach(function (id) {
        btns.appendChild(button('btn primary', 'Open ' + S.apps[id].title, function () { leave(function () { A.launch(id); }); }));
      });
      if (trailer) btns.appendChild(button('btn', 'Trailer', function () { openTrailer(trailer); }));
      (extraButtons || []).forEach(function (b) { btns.appendChild(button('btn', b.text, b.run)); });
      if (!hadFocus) return;
      // stay on "Another pick" so pressing OK again never lands on "Open <app>" by surprise
      var same = Array.prototype.find.call(btns.children, function (b) { return b.textContent === name; });
      A.setFocus(name === 'Another pick' && same ? same : btns.firstElementChild);
    }
    function show(item, delay) {
      var mine = ++seq;
      clearTimeout(timer);
      box.item = item;
      title.textContent = item.title; facts.textContent = meta(item); over.textContent = item.overview;
      where.textContent = 'Checking where to watch…';
      drawButtons([], '');
      timer = setTimeout(function () {
        query('title', { type: item.type, id: item.id }).then(function (r) {
          if (mine !== seq) return;
          if (r.error) throw new Error(r.error);
          facts.textContent = meta(item, r);
          var names = r.providers.filter(function (n, i) { return r.providers.indexOf(n) === i; });
          where.textContent = names.length ? 'Streaming on ' + names.slice(0, 4).join(', ') + ' · JustWatch' : 'Not listed on a streaming service here';
          drawButtons(appsForProviders(names).slice(0, 2), r.trailer);
        }).catch(function () { if (mine === seq) where.textContent = 'Could not load where to watch'; });
      }, delay || 0);
    }
    return { el: box, buttons: btns, show: show };
  }
  function titleSheet(item) {
    var box = el('div', 'full sheet'), L;
    if (item.backdrop) box.style.backgroundImage = 'linear-gradient(90deg, rgba(0,0,0,.92) 30%, rgba(0,0,0,.35)), url("' + item.backdrop + '")';
    var d = detailsBlock([{ text: 'Close', run: function () { A.popLayer(L); } }]);
    box.appendChild(d.el); d.show(item);
    L = A.pushLayer({ el: box });
  }

  function card(item, run, onFocus) {
    var c = button('mcard', undefined, function () { run(item); });
    var pic = el('div', 'mpic');
    if (item.thumb || item.poster) {
      var img = el('img'); img.alt = ''; img.src = item.thumb || item.poster;
      img.decoding = 'async'; img.loading = 'lazy';
      img.onerror = function () { img.remove(); };
      pic.appendChild(img);
    }
    c.appendChild(pic);
    c.appendChild(el('div', 'mname', item.title));
    if (onFocus) c.onFocused = function () { onFocus(item); };
    return c;
  }
  function fillStrip(strip, items, run, onFocus) {
    strip.innerHTML = ''; strip.scrollLeft = 0;
    var fragment = document.createDocumentFragment();
    items.forEach(function (it) { fragment.appendChild(card(it, run, onFocus)); });
    strip.appendChild(fragment);
  }

  /* ------------------------------------------------------------ search */
  hooks.search = function () {
    A.closeCC();
    var box = el('div', 'full search'), L, text = '', timer = 0, seq = 0;
    var field = el('div', 'field'), heading = el('h3', '', 'Popular today'), strip = el('div', 'strip hscroll'), note = el('p', 'help');
    function paint() { field.textContent = text || 'Movies and series'; field.classList.toggle('empty', !text); }
    function show(mine, r) {
      if (mine !== seq || !box.isConnected) return;
      if (r.configured === false) { note.textContent = KEY_HELP; return; }
      if (r.error) { note.textContent = r.error; return; }
      var hadFocus = strip.contains(S.focus);
      fillStrip(strip, r.items, titleSheet);
      note.textContent = r.items.length ? '' : 'No results';
      if (hadFocus) A.setFocus(strip.firstElementChild || box.querySelector('.key'));
    }
    function load() {
      var mine = ++seq, q = text.trim();
      heading.textContent = q ? 'Results for “' + q + '”' : 'Popular today';
      query(q ? 'search' : 'trending', q ? { q: q } : {}).then(function (r) { show(mine, r); })
        .catch(function () { if (mine === seq) note.textContent = 'Could not reach TMDB'; });
    }
    function type(c) {
      text = A.typed(text, c, 60); paint();
      clearTimeout(timer); timer = setTimeout(load, 500);
    }
    box.appendChild(field); box.appendChild(A.keyboard(type)); box.appendChild(heading); box.appendChild(strip); box.appendChild(note);
    box.appendChild(el('p', 'attribution', 'Data: TMDB · availability: JustWatch'));
    paint();
    L = A.pushLayer({ el: box, first: '.key', onChar: type, onClose: function () { seq++; clearTimeout(timer); } });
    load();
  };

  /* ------------------------------------------------------------ content shelf (Glass theme) */
  // Pressing UP above the apps shows popular titles for the streaming app you were on.
  hooks.upFromHome = function () {
    if (S.theme !== 'glass' || !(A.mediaStatus || status).configured) return false;
    openShelf(S.lastDock);
    return true;
  };
  function openShelf(appId) {
    var service = serviceOfApp(appId), L, seq = 0;
    if (service && service.app.test('YouTube')) service = null;         // TMDB has no YouTube catalogue
    var box = el('div', 'shelf'), tabs = el('div', 'pills'), strip = el('div', 'strip hscroll'), note = el('p', 'help');
    var NAMES = [['all', 'Popular'], ['tv', 'Series'], ['movie', 'Movies']];
    function load(kind) {
      var mine = ++seq;
      Array.prototype.forEach.call(tabs.children, function (t) { t.classList.toggle('on', t.dataset.kind === kind); });
      note.textContent = 'Loading…'; strip.innerHTML = '';
      var types = kind === 'all' ? ['movie', 'tv'] : [kind];
      var request = !service && kind === 'all' ? query('trending') :
        Promise.all(types.map(function (type) {
          var ids = service ? providerIds(type, service) : Promise.resolve('');
          return ids.then(function (p) { return service && !p ? { items: [] } : query('discover', { type: type, providers: p }); });
        })).then(function (r) {
          var out = [];                                                 // interleave movies and series
          for (var i = 0; i < 20; i++) r.forEach(function (x) { if (x.items && x.items[i]) out.push(x.items[i]); });
          return { items: out, error: r[0].error };
        });
      request.then(function (r) {
        if (mine !== seq) return;
        note.textContent = r.error || (r.items.length ? '' : 'Nothing listed');
        fillStrip(strip, r.items.slice(0, 16), titleSheet);
      }).catch(function () { if (mine === seq) note.textContent = 'Could not reach TMDB'; });
    }
    box.appendChild(el('h3', '', service ? 'On ' + S.apps[appId].title : 'Trending today'));
    NAMES.forEach(function (n) {
      var b = button('pillBtn', n[1], function () { load(n[0]); });
      b.dataset.kind = n[0]; tabs.appendChild(b);
    });
    box.appendChild(tabs); box.appendChild(strip); box.appendChild(note);
    box.appendChild(el('p', 'attribution', 'Data: TMDB · availability: JustWatch'));
    L = A.pushLayer({
      el: box,
      onClose: function () { seq++; document.body.classList.remove('shelfOpen'); },
      onKey: function (dir) {
        var f = S.focus;
        if (dir === 'down' && f.classList.contains('mcard')) { A.popLayer(L); A.focusDock(); return true; }
        if (dir === 'down' && f.classList.contains('pillBtn') && !strip.firstElementChild) { A.popLayer(L); A.focusDock(); return true; }
        if (dir === 'up' && f.classList.contains('pillBtn')) { A.popLayer(L); A.setFocus(A.activeTab()); return true; }
        return false;
      }
    });
    document.body.classList.add('shelfOpen');
    load('all');
  }

  /* ------------------------------------------------------------ Cinema Mode */
  var QUESTIONS = [
    { key: 'who', q: 'Who’s watching tonight?', sub: 'With kids or family we only show kid-friendly titles',
      options: [['Just me', ''], ['Date night', ''], ['With the kids', 'kids'], ['Family', 'kids'], ['Friends', '']] },
    { key: 'type', q: 'Movie or series?', options: [['Movie', 'movie'], ['Series', 'tv']] },
    { key: 'mood', q: 'What are you in the mood for?',
      options: [['Animation', 'animation'], ['Adventure', 'adventure'], ['Laughs', 'comedy'], ['Magic', 'fantasy'], ['Surprise me', '']] },
    { key: 'era', q: 'Something new or a classic?', options: [['Something new', 'new'], ['Anytime', ''], ['A classic', 'classic']] }
  ];

  function cinemaState() { return A.load('cinema', null); }
  // the Cinema tile is no longer in the control center by default; it may come back, so it is painted only when present
  function paintCinema() { var t = document.querySelector('#cc [data-act="cinema"]'); if (t) t.classList.toggle('on', !!cinemaState()); }
  function cinemaOn() {
    if (cinemaState()) return;
    A.store('cinema', { pictureMode: S.pic.pictureMode, dnd: !!A.cfg.dnd });      // what to put back
    A.setDnd(true, true);
    A.setMode('cinema');
    paintCinema();
  }
  function cinemaOff() {
    var before = cinemaState();
    if (!before) return;
    A.store('cinema', null);
    A.setDnd(before.dnd, true);
    if (before.pictureMode && before.pictureMode !== 'cinema') A.setMode(before.pictureMode);
    paintCinema();
    A.toast('Cinema Mode off');
  }

  hooks.cinema = function () {
    if (!cinemaState()) return startCinema();
    var tile = document.querySelector('#cc [data-act="cinema"]');
    A.showMenu(tile, 'Cinema Mode is on', [
      { t: 'Pick something to watch', icon: A.UI.cinema, run: startCinema },
      { t: 'Turn Cinema Mode off', icon: A.UI.screenOff, run: cinemaOff }
    ]);
  };

  function startCinema() {
    A.closeCC(); A.closeLayers();
    var wasOn = !!cinemaState();
    var box = el('div', 'full cinemaMode'), L, timer = 0, answers = {}, step = 0, alive = true, showingResults = false;
    var banner = el('div', 'note inline');
    var ico = el('div', 'nIcon'); ico.innerHTML = A.UI.cinema;
    var txt = el('div', 'nText'); txt.appendChild(el('div', 'nTitle', 'Cinema Mode')); txt.appendChild(el('div', 'nSub', 'Dimming the lights…'));
    banner.appendChild(ico); banner.appendChild(txt); banner.appendChild(el('div', 'switch on'));
    var stage = el('div', 'stage');
    box.appendChild(banner); box.appendChild(stage);

    function end() { A.popLayer(L); cinemaOff(); }
    function setStage(nodes, focus, cls) {
      stage.className = 'stage' + (cls ? ' ' + cls : '');
      stage.innerHTML = '';
      nodes.forEach(function (n) { stage.appendChild(n); });
      A.setFocus(focus || stage.querySelector('.f'));
    }
    function buttonsRow(list) {
      var row = el('div', 'buttons center');
      list.forEach(function (b) { row.appendChild(button('btn', b[0], b[1])); });
      return row;
    }
    function ask() {
      showingResults = false; box.style.backgroundImage = '';
      var def = QUESTIONS[step];
      var dots = el('div', 'dots');
      QUESTIONS.forEach(function (x, i) { dots.appendChild(el('span', i <= step ? 'done' : '')); });
      var row = el('div', 'choices');
      def.options.forEach(function (o) {
        row.appendChild(button('choice', o[0], function () {
          answers[def.key] = o[1];
          if (++step < QUESTIONS.length) ask(); else results();
        }));
      });
      var nodes = [dots, el('h1', '', def.q)];
      if (def.sub) nodes.push(el('p', 'sub', def.sub));
      nodes.push(row);
      setStage(nodes, row.firstElementChild);
    }
    function intro() {
      banner.classList.add('gone');
      checkStatus().then(function (s) {
        if (!alive) return;
        if (s.configured) return ask();
        setStage([el('h1', '', 'Cinema Mode is on'), el('p', 'sub', 'Cinema picture mode and Do Not Disturb. ' + KEY_HELP),
          buttonsRow([['Keep it on and go home', function () { A.popLayer(L); }], ['Turn Cinema Mode off', end]])]);
      });
    }

    function results() {
      showingResults = true;
      var type = answers.type, kids = answers.who === 'kids' ? '1' : '';
      var tabs = el('div', 'pills'), strip = el('div', 'strip hscroll'), note = el('p', 'help'), current = [], at = 0, seq = 0;
      var details = detailsBlock([
        { text: 'Another pick', run: function () { if (current.length) pick((at + 1) % current.length); } }
      ]);
      function feature(item) {
        if (details.el.item === item) return;
        at = current.indexOf(item);
        box.style.backgroundImage = item.backdrop ? 'linear-gradient(90deg, rgba(0,0,0,.93) 32%, rgba(0,0,0,.25)), linear-gradient(0deg, #000 8%, transparent 55%), url("' + item.backdrop + '")' : '';
        details.show(item, 350);
      }
      function pick(i) {
        var node = strip.children[i];
        if (node) strip.scrollLeft = Math.max(0, node.offsetLeft - 30);
        feature(current[i]);
      }
      var TABS = [
        ['For you', function () { return query('discover', { type: type, mood: answers.mood, era: answers.era, kids: kids }); }],
        // with kids, "popular" must stay filtered, so it is never the unfiltered trending list
        ['Popular now', function () { return query('discover', { type: type, kids: kids }); }],
        ['On your apps', function () {
          return providerIds(type).then(function (p) {
            return p ? query('discover', { type: type, mood: answers.mood, era: answers.era, kids: kids, providers: p }) : { items: [] };
          });
        }]
      ];
      function load(i) {
        var mine = ++seq;
        Array.prototype.forEach.call(tabs.children, function (t, n) { t.classList.toggle('on', n === i); });
        note.textContent = 'Loading…'; strip.innerHTML = '';
        TABS[i][1]().then(function (r) {
          if (mine !== seq || !alive) return;
          current = r.items || [];
          note.textContent = r.error || (current.length ? '' : 'No matches. Try another tab, or Start over and choose “Surprise me”.');
          fillStrip(strip, current, function () { A.setFocus(details.buttons.firstElementChild); }, feature);
          details.el.classList.toggle('hidden', !current.length);
          if (current.length) { details.el.item = null; feature(current[0]); }
        }).catch(function () { if (mine === seq) note.textContent = 'Could not reach TMDB'; });
      }
      TABS.forEach(function (t, i) { tabs.appendChild(button('pillBtn', t[0], function () { load(i); })); });
      tabs.appendChild(button('pillBtn', 'Start over', function () { step = 0; answers = {}; ask(); }));
      details.el.classList.add('hidden');
      setStage([tabs, details.el, strip, note, el('p', 'attribution', 'Data: TMDB · availability: JustWatch')], tabs.firstElementChild, 'results');
      load(0);
    }

    L = A.pushLayer({
      el: box,
      onBack: function () {
        if (!showingResults && step > 0 && step < QUESTIONS.length) { step--; ask(); return true; }
        if (showingResults) { step = QUESTIONS.length - 1; ask(); return true; }
        if (!wasOn) cinemaOff();   // leaving before choosing anything: put the TV back
        return false;
      },
      onClose: function () { alive = false; clearTimeout(timer); }
    });
    A.refreshPicture().then(function () { if (alive) cinemaOn(); }, function () { if (alive) cinemaOn(); });
    timer = setTimeout(intro, 2200);
  }

  hooks.paintCinema = paintCinema;
  paintCinema();
})();
