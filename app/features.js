/* Aurora features: themes, greeting, notifications, control-center panels, sleep picker, profiles, recent apps, settings */
(function () {
  'use strict';
  var A = window.Aurora, S = A.S, K = A.K, hooks = A.hooks;
  var $ = function (id) { return document.getElementById(id); };

  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  }
  // a focusable button inside a pop-up screen
  function button(cls, text, run, hold) {
    var b = el('div', cls + ' f', text);
    b.run = run;
    if (hold) b.hold = hold;
    return b;
  }
  A.el = el; A.button = button;

  /* ------------------------------------------------------------ settings */
  var DEFAULTS = { theme: 'glass', intro: false, notifications: true, dnd: false, profiles: null, activeProfile: 'p1', fwSpeed: 'slow',
    profilesOff: false, pcAppearance: 'native', tvTab: 'integrated', animeTab: 'integrated',
    overallTheme: 'aurora', inputPickerTheme: 'overall', inputPickerSize: 'medium', settingsDesign: 'split', glassClear: '10', screenGlass: '30' };
  // Profiles off: no profile circle next to the clock, no profile button in the control center
  function applyProfiles() { document.body.classList.toggle('noProfiles', !!cfg.profilesOff); }
  var cfg = Object.assign({}, DEFAULTS, A.load('settings', {}));
  var dirty = {}, revision = 0, settingWrites = Promise.resolve();
  function save(change) {
    var version = ++revision;
    Object.assign(cfg, change);
    Object.keys(change).forEach(function (key) { dirty[key] = version; });
    A.store('settings', cfg);
    settingWrites = settingWrites.then(function () { return A.api('/settings', change); }).then(function () {
      Object.keys(change).forEach(function (key) { if (dirty[key] === version) delete dirty[key]; });
      return true;
    }, function () { A.needBackend(); return false; });
    return settingWrites;
  }
  A.cfg = cfg;
  // Only copy presentation and playback options into the native service.
  // Catalog storage remains authoritative for account, library and player data.
  function catalogOptions(prefs,kind) {
    var out = {};
    ['layout','episodeLayout','theme','font','bar','titles','lang','auto','nextSeason','autoplay','showLive','showAnime','showFallback','skip','api','size','player','nativeVideo'].forEach(function (k) {
      var v = prefs[k];
      if (typeof v === 'boolean' || (typeof v === 'string' && v.length < 64) || (k === 'size' && Number.isFinite(v))) out[k] = v;
    });
    const hosts=kind==='tv'?['watched.cx','www.watched.cx']:['reanime.cz','reanime.bz','reanime.wtf','reanime.to'];
    if(hosts.includes(prefs.host))out.host=prefs.host;
    return out;
  }
  function importOptions(kind, remote) {
    if (!remote || !remote.native || typeof remote.native !== 'object') return;
    var name='aurora.'+kind+'.preferences';
    var local=JSON.parse(localStorage.getItem(name)||'{}');
    const patch=catalogOptions(remote.native,kind);
    if (patch.episodeLayout) patch.pageVersion=2;
    localStorage.setItem(name,JSON.stringify(Object.assign({},local,patch)));
  }
  A.syncCatalogOptions = function(kind, prefs) {
    if (A.overlay || !A.cfgLoaded || !cfg.scarlet || cfg.scarletHome === true || !['tv','anime'].includes(kind)) return;
    var key = kind === 'tv' ? 'scarletTvPrefs' : 'scarletAnimePrefs';
    if (!prefs) {
      try { importOptions(kind,cfg[key]); prefs = JSON.parse(localStorage.getItem('aurora.' + kind + '.preferences')); } catch (_) { return; }
    }
    if (!prefs || typeof prefs !== 'object') return;
    var out = catalogOptions(prefs,kind);
    if (JSON.stringify(out) !== JSON.stringify(cfg[key])) save({[key]: out});
  };

  // A native edit is a per-title operation. Reapply it to the current local
  // list, then acknowledge its revision only after localStorage succeeds.
  let indexSeed;
  function seedSearchIndex(){
    if(indexSeed)return;
    indexSeed=Promise.resolve().then(async function(){
      const titles=JSON.parse(localStorage.getItem('aurora.tv.titles')||'[]');
      if(!Array.isArray(titles))return;
      for(let i=Math.max(0,titles.length-1400);i<titles.length;i+=100){
        await A.api('/catalog-index/tv',titles.slice(i,i+100),5000);
      }
    }).catch(()=>{indexSeed=null});
  }
  const libraryWrites={tv:Promise.resolve(),anime:Promise.resolve()},listRevisions={};
  A.syncList=function(kind,changed){
    // While Scarlet is Home the library is Scarlet's own; Aurora keeps the one in this page.
    if (A.overlay || !cfg.scarlet || cfg.scarletHome === true || !['tv','anime'].includes(kind)) return Promise.resolve();
    return libraryWrites[kind]=libraryWrites[kind].then(async function(){
      const path='/catalog-list/'+kind,name='aurora.'+kind+'.saved',field=kind==='tv'?'key':'anime_id';
      const remote=await A.api(path+"?changes=1",undefined,2500);
      if(!changed&&remote.ready&&remote.shelvesReady&&!remote.edits?.length&&remote.revision===listRevisions[kind])return;
      if(!Array.isArray(remote.edits))return;
      const historyKey='aurora.'+kind+'.recent';
      let recent=JSON.parse(localStorage.getItem(historyKey)||'[]');
      const releases=JSON.parse(localStorage.getItem('aurora.'+kind+'.newTitles')||'[]');
      if(!Array.isArray(recent)||!Array.isArray(releases))return;
      let titles=JSON.parse(localStorage.getItem(name)||'[]');
      if(!Array.isArray(titles))return;
      const marks={},touched=new Set();
      for(const field of ['ratings','watchedTitles']){
        const entries=JSON.parse(localStorage.getItem('aurora.'+kind+'.'+field)||'{}');
        if(!entries||typeof entries!=='object'||Array.isArray(entries))return;
        marks[field]=entries;
      }
      for(const op of remote.edits){
        if(op.mark){
          const {field,id,value}=op.mark;
          if(!Object.prototype.hasOwnProperty.call(marks,field))return;
          if(op.mark.before!==undefined && ![op.mark.before,...(op.mark.applied||[])].includes(marks[field][id]||0))continue;
          if(value)marks[field][id]=value;else delete marks[field][id];
          touched.add(field);
          continue;
        }
        if(op.progress){
          const old=recent.find(x=>x?.[field]===op.id);
          if([op.previous,...(op.applied||[])].some(prev=>['season','n','time'].every(k=>old?.[k]===prev[k]))){
            recent=[{...old,...op.progress,hideContinue:false},...recent.filter(x=>x?.[field]!==op.id)].slice(0,36);
          }
          continue;
        }
        if(op.removeRecent){
          recent=recent.filter(x=>x?.[field]!==op.id||x.n!==op.n||x.season!==op.season||x.time!==op.time);
          continue;
        }
        titles=titles.filter(x=>x?.[field]!==op.id);
        if(op.add)titles.unshift(op.item);
      }
      for(const field of touched)localStorage.setItem("aurora."+kind+"."+field,JSON.stringify(marks[field]));
      if(remote.edits.some(op=>op.removeRecent||op.progress))localStorage.setItem(historyKey,JSON.stringify(recent));
      if(remote.edits.some(op=>!op.removeRecent&&!op.mark&&!op.progress))localStorage.setItem(name,JSON.stringify(titles));
      const compact=x=>({[field]:x[field],title:x.title,cover:x.cover,cover_image:x.cover_image,banner_image:x.banner_image,banner:x.banner,format:x.format,season:x.season,season_year:x.season_year,anime:x.anime,average_score:x.average_score});
      const items=titles.map(compact);
      const progress=recent.slice(0,36).map(x=>({...compact(x),n:x.n,season:x.season,time:x.time,durationSec:x.durationSec,hideContinue:x.hideContinue}));
      const committed=await A.api(path+"?changes=1",{revision:remote.revision,items,...marks,recent:progress,releases:releases.slice(0,80).map(x=>({...compact(x),episode:x.episode}))},2500);
      listRevisions[kind]=committed.revision;
    }).catch(function(){delete listRevisions[kind]; /* Retry unacknowledged edits on next entry. */ });
  };
  A.prepareCatalog=async function(kind){
    if(A.overlay)return;
    if(!A.cfgLoaded)await reloadSettings();
    if(!cfg.scarlet||cfg.scarletHome===true)return;
    await Promise.all([A.syncList(kind),settingWrites.then(()=>A.api('/settings',undefined,2500)).then(function(remote){
      const key=kind==='tv'?'scarletTvPrefs':'scarletAnimePrefs';
      if(remote[key]?.native){importOptions(kind,remote[key]);cfg[key]=remote[key];A.syncCatalogOptions(kind)}
    }).catch(function(){})]);
  };
  /* ------------------------------------------------------------ themes */
  var THEMES = { classic: 'Classic', glass: 'Glass' };
  // Liquid Glass tint (themes.css body[data-glass-tint]).
  var GLASS_TINTS = { none: 'None', classic: 'Classic', blue: 'Blue', purple: 'Purple', pink: 'Pink', red: 'Red', orange: 'Orange', gold: 'Gold',
    green: 'Green', teal: 'Teal' };
  var TINT_STRENGTHS = { light: 'Light', medium: 'Medium', strong: 'Strong' };
  // Glass transparency (2.6.5): how much of the glass surfaces' tint is taken away (themes.css --glass-keep).
  var GLASS_CLEAR = { '0': 'Off', '10': '10%', '30': '30%', '50': '50%', '100': '100%' };
  // Screen glass (2.6.5): Quick Settings and the input picker over other apps and HDMI show a blurred picture of the screen
  // behind them; the value is how much of it shows through (30 % is the picker's look before 2.6.5). themes.css.
  var SCREEN_GLASS = { '0': 'Off', '10': '10%', '30': '30%', '50': '50%', '100': '100%' };
  function applyTint() {
    document.body.dataset.glassTint = GLASS_TINTS[cfg.glassTint] ? cfg.glassTint : 'none';
    document.body.dataset.glassStrength = TINT_STRENGTHS[cfg.glassTintStrength] ? cfg.glassTintStrength : 'medium';
    document.body.classList.toggle('tinted', !['none', 'classic'].includes(document.body.dataset.glassTint) && overallBase() !== 'midnight');
    document.body.dataset.hdmiStyle = cfg.hdmiStyle === 'glass' ? 'glass' : 'dark';
    document.documentElement.dataset.glassClear = GLASS_CLEAR[cfg.glassClear] ? cfg.glassClear : '10';
    document.documentElement.dataset.screenGlass = SCREEN_GLASS[cfg.screenGlass] ? cfg.screenGlass : '30';
    if (cfg.screenGlass === '0' && A.discardScreenGlass) A.discardScreenGlass();
    if (A.placeGlass) A.placeGlass();
  }
  function overallBase() {
    var base = cfg.overallTheme === 'mylook' ? cfg.mylookBase : cfg.overallTheme;
    return base === 'glass' || base === 'midnight' ? base : 'aurora';
  }
  function applyTheme(name, initial) {
    if (!THEMES[name]) name = 'classic';
    var overall = overallBase();
    var oldOverall = document.body.dataset.overallTheme;
    document.body.dataset.overallTheme = overall;
    if (oldOverall !== overall) {
      A.invalidateDrawer();
      if (A.changeGlassBase) A.changeGlassBase(overall, oldOverall);
    }
    applyTint();
    if (overall === 'glass') name = 'glass';
    var changed = S.theme !== name;
    if (changed) A.invalidateDrawer();
    S.theme = name;
    document.body.dataset.theme = name;
    $('timePill').classList.toggle('f', name === 'glass');     // Classic has its own control-center button
    if (!changed || A.overlay || initial) return;
    S.dockOffset = 0;
    if (!S.cc && !A.topLayer()) A.showView(S.view);
    // tile sizes differ between themes: reposition after layout
    requestAnimationFrame(function () { A.scrollDock(); A.placeGlass(); });
  }
  function setTheme(name) { applyTheme(name); save({ theme: name }); rememberInProfile(); }

  /* ------------------------------------------------------------ profiles */
  var COLORS = ['#4a7dff', '#ff8a3d', '#ff7aa8', '#2bb7a3', '#8d6bff', '#f2b632'];
  var FACES = ['', '🦊', '🐱', '🐼', '🦄', '🐻', '🐯', '🐶', '🐸'];     // '' = first letter of the name
  function profiles() {
    var p = cfg.profiles;
    // A damaged cache must not stop either window before it can fetch the saved profiles.
    if (p && Array.isArray(p.list)) {
      var valid = p.list.filter(function (x) { return x && typeof x.id === 'string' && typeof x.name === 'string'; });
      if (valid.length) return valid.length === p.list.length ? p : Object.assign({}, p, { list: valid });
    }
    return { list: [{ id: 'p1', name: 'Me', color: COLORS[0], face: '' }] };
  }
  function activeProfile() {
    var list = profiles().list;
    return list.find(function (x) { return x.id === cfg.activeProfile; }) || list[0];
  }
  function saveProfiles(p, active) {
    save(active ? { profiles: p, activeProfile: active } : { profiles: p });
    paintAvatars();
  }
  function paintAvatar(node, p) {
    node.style.background = p.color;
    node.textContent = p.face || (p.name || '?').charAt(0).toUpperCase();
  }
  function paintAvatars() {
    var p = activeProfile();
    paintAvatar($('ccAvatar'), p);
    if (!A.overlay) paintAvatar($('pillAvatar'), p);
  }
  // keep the active profile's dock and theme up to date
  function rememberInProfile() {
    var p = profiles(), a = activeProfile();
    p.list.forEach(function (x) {
      if (x.id !== a.id) return;
      if (!A.overlay) x.dock = S.dock.slice();
      x.theme = cfg.theme;
    });
    saveProfiles(p);
  }
  function switchProfile(id) {
    rememberInProfile();
    var p = profiles(), next = p.list.find(function (x) { return x.id === id; });
    if (!next) return;
    saveProfiles(p, id);
    if (Array.isArray(next.dock)) {
      S.dock = next.dock.filter(function (a) { return S.apps[a]; });
      S.lastDock = ''; A.saveDock(); A.renderDock();
    }
    cfg.theme = next.theme || cfg.theme;
    save({ theme: cfg.theme });
    applyTheme(cfg.theme);
    A.toast('Profile: ' + next.name);
  }

  function profilePanel(editor, person) {
    var box = el('div', 'panel');
    var L, openEditor;
    function draw() {
      box.innerHTML = '';
      box.appendChild(el('h3', '', 'Switch profile'));
      var grid = el('div', 'avatars');
      profiles().list.forEach(function (p) {
        var item = button('person', undefined, function () { A.popLayer(L); switchProfile(p.id); }, function (node) { personMenu(node, p, draw); });
        if (editor === 'edit' && p.id === person) openEditor = function () { A.setFocus(item); personMenu(item, p, draw); };
        var face = el('div', 'face'); paintAvatar(face, p);
        item.appendChild(face);
        item.appendChild(el('div', 'label', p.name + (p.id === activeProfile().id ? ' ✓' : '')));
        grid.appendChild(item);
      });
      if (profiles().list.length < 6) {
        var add = button('person', undefined, function () {
          askText('New profile name', '', function (name) {
            var all = profiles(), id = 'p' + Date.now();
            all.list.push({ id: id, name: name, color: COLORS[all.list.length % COLORS.length], face: '', dock: S.dock.slice(), theme: S.theme });
            saveProfiles(all); draw(); A.setFocus(box.querySelector('.f'));
          });
        });
        if (editor === 'add') openEditor = add.run;
        add.appendChild(el('div', 'face plus', '+'));
        add.appendChild(el('div', 'label', 'Add profile'));
        grid.appendChild(add);
      }
      box.appendChild(grid);
      box.appendChild(el('p', 'help', 'OK switches · hold OK to rename, change the picture or delete'));
    }
    draw();
    L = A.pushLayer({ el: box });
    if (openEditor) openEditor();
  }
  function personMenu(node, p, redraw) {
    function change(fn) {
      var all = profiles(); fn(all); saveProfiles(all); redraw();
      var L = A.topLayer(); if (L) A.setFocus(L.el.querySelector('.f'));
    }
    function edit(prop, value) { change(function (all) { all.list.forEach(function (x) { if (x.id === p.id) x[prop] = value; }); }); }
    var items = [
      { t: 'Change name', icon: A.UI.user, run: function () { askText('Profile name', p.name, function (n) { edit('name', n); }); } },
      { t: 'Change picture', icon: A.UI.image, run: function () { avatarPicker(p, edit); } }
    ];
    if (profiles().list.length > 1 && p.id !== activeProfile().id) items.push({
      t: 'Delete profile', icon: A.UI.screenOff,
      run: function () {
        confirmBox('Delete the profile “' + p.name + '”?', 'Delete', function () {
          change(function (all) { all.list = all.list.filter(function (x) { return x.id !== p.id; }); });
        });
      }
    });
    A.showMenu(node, p.name, items);
  }
  function avatarPicker(p, edit) {
    var box = el('div', 'dialog'), L;
    box.appendChild(el('h3', '', 'Picture for ' + p.name));
    function row(values, prop) {
      var r = el('div', 'swatches');
      values.forEach(function (v) {
        var s = button('swatch', undefined, function () { A.popLayer(L); edit(prop, v); });
        paintAvatar(s, { name: p.name, color: prop === 'color' ? v : p.color, face: prop === 'face' ? v : p.face });
        r.appendChild(s);
      });
      box.appendChild(r);
    }
    row(FACES, 'face'); row(COLORS, 'color');
    L = A.pushLayer({ el: wrapDialog(box) });
  }
  function wrapDialog(box) { var w = el('div', 'backdrop'); w.appendChild(box); return w; }
  function confirmBox(question, yes, run, detail) {
    var box = el('div', 'dialog small'), L;
    box.appendChild(el('h3', '', question));
    if (detail) box.appendChild(el('p', 'help', detail));
    var row = el('div', 'buttons');
    row.appendChild(button('btn', 'Cancel', function () { A.popLayer(L); }));
    row.appendChild(button('btn', yes, function () { A.popLayer(L); run(); }));
    box.appendChild(row);
    L = A.pushLayer({ el: wrapDialog(box) });
  }

  /* ------------------------------------------------------------ on-screen keyboard (English) */
  // Caps (2.5.3): a toggle for capital letters (picture preset names, search); the letter keys show the case they type.
  function keyboard(onKey) {
    var kb = el('div', 'keyboard'), caps = false, letters = [];
    ['abcdefghijklm', 'nopqrstuvwxyz', '1234567890'].forEach(function (chars, r) {
      var row = el('div', 'kbRow');
      chars.split('').forEach(function (c) {
        var key = button('key', c, function () { onKey(caps && /[a-z]/.test(c) ? c.toUpperCase() : c); });
        if (/[a-z]/.test(c)) letters.push([key, c]);
        row.appendChild(key);
      });
      if (r === 1) {
        var capsKey = button('key wide capsKey', 'Caps', function () {
          caps = !caps;
          capsKey.classList.toggle('on', caps);
          capsKey.setAttribute('aria-pressed', caps ? 'true' : 'false');
          letters.forEach(function (item) { item[0].textContent = caps ? item[1].toUpperCase() : item[1]; });
        });
        capsKey.setAttribute('aria-pressed', 'false');
        row.appendChild(capsKey);
      }
      if (r === 2) {
        row.appendChild(button('key wide', 'space', function () { onKey(' '); }));
        row.appendChild(button('key', '⌫', function () { onKey('\b'); }));
        row.appendChild(button('key wide', 'clear', function () { onKey(null); }));
      }
      kb.appendChild(row);
    });
    return kb;
  }
  A.keyboard = keyboard;
  function typed(value, c, max) {
    if (c === null) return '';
    if (c === '\b') return value.slice(0, -1);
    return (value + c).slice(0, max);
  }
  A.typed = typed;
  function askText(title, value, done, max) {
    var box = el('div', 'dialog'), L, text = value;
    box.appendChild(el('h3', '', title));
    var field = el('div', 'field');
    function paint() { field.textContent = text || ' '; }
    function type(c) {
      text = typed(text, c, max || 16);
      if (text.length === 1) text = text.toUpperCase();
      paint();
    }
    box.appendChild(field); box.appendChild(keyboard(type));
    var row = el('div', 'buttons');
    row.appendChild(button('btn', 'Cancel', function () { A.popLayer(L); }));
    row.appendChild(button('btn', 'Done', function () {
      if (!text.trim()) return A.toast('Type a name first');
      A.popLayer(L); done(text.trim());
    }));
    box.appendChild(row); paint();
    L = A.pushLayer({ el: wrapDialog(box), onChar: type });
  }

  A.askText = askText;

  /* ------------------------------------------------------------ list panels over the control center */
  function listPanel(title, className) {
    var box = el('div', 'panel ' + (className || ''));
    box.appendChild(el('h3', '', title));
    var list = el('div', 'rows'); box.appendChild(list);
    return { box: box, list: list };
  }
  function row(label, value, run, hold) {
    var r = button('row', undefined, run, hold);
    r.appendChild(el('span', 'rLabel', label));
    r.appendChild(el('span', 'rValue', value || ''));
    return r;
  }

  /* Bluetooth: the TV's devices and those nearby; choosing one connects or disconnects it (tv/bluetooth.js). */
  hooks.bluetooth = function () {
    var p = listPanel('Bluetooth'), L, timer = 0, drawn = false, asking = false, next = null;
    var note = el('p', 'help', 'Reading the devices…'); p.box.appendChild(note);
    var search = row('Search for devices', '', function () { ask({ search: !search.searching }); });
    p.list.appendChild(search);
    function state(d) {
      return d.busy === 'connecting' ? 'Connecting…' : d.busy ? 'Disconnecting…' : d.connected ? 'Connected ✓' : d.failed ? 'Did not connect' : d.known ? 'Not connected' : 'Nearby';
    }
    function draw(r) {
      var at = S.focus && p.list.contains(S.focus) ? S.focus.dataset.device : '';
      while (p.list.firstElementChild !== search) p.list.removeChild(p.list.firstElementChild);
      (r.devices || []).forEach(function (d) {
        var x = row(d.name, state(d), function () { ask({ address: d.address }); });
        x.dataset.device = d.address;
        p.list.insertBefore(x, search);
        if (d.address === at) A.setFocus(x);
      });
      search.dataset.device = 'search'; search.searching = r.searching;
      search.querySelector('.rValue').textContent = r.searching ? 'Searching…' : '›';
      note.textContent = r.on === false ? 'Bluetooth is off on this TV' : (r.devices || []).length ? 'OK connects or disconnects a device. New ones must be in pairing mode.' : 'No devices yet. Put one in pairing mode and search.';
      if (!drawn || !S.focus || !S.focus.isConnected) A.setFocus(p.list.querySelector('.f'));
      drawn = true;
    }
    function ask(body) {
      clearTimeout(timer);
      if (asking) { if (body) next = body; return; }      // pressed while the list was being read
      asking = true;
      A.api('/bluetooth', body, 12000).then(function (r) { if (r.error) throw new Error(r.error); draw(r); }).catch(function (err) {
        if (p.box.isConnected) note.textContent = err.message || 'Bluetooth did not answer';
      }).then(function () {
        asking = false;
        if (!p.box.isConnected) return;
        var body = next; next = null;
        if (body) ask(body); else timer = setTimeout(ask, 1500);
      });
    }
    L = A.pushLayer({ el: p.box, onClose: function () { clearTimeout(timer); A.api('/bluetooth', { search: false }, 3000).catch(function () {}); } });
    A.setFocus(search);
    ask();
  };
  /* Wi-Fi (2.6.4: a switch across from the title turns Wi-Fi on and off; once on, the TV joins its saved network). */
  hooks.wifi = function () {
    var p = listPanel('Wi-Fi', 'wifiPanel'), L, enabled = null, busy = false, scanId = 0, poll = 0;
    var head = el('div', 'panelHead');
    p.box.insertBefore(head, p.box.firstChild);
    head.appendChild(p.box.querySelector('h3'));
    var sw = button('wifiSwitch', undefined, function () { toggle(); });
    sw.setAttribute('role', 'switch');
    sw.setAttribute('aria-label', 'Wi-Fi');
    sw.appendChild(el('span', 'knob'));
    head.appendChild(sw);
    var openSettings = row('Wi-Fi settings', '›', function () { A.closeCC(); A.closeLayers(); A.launchFirst(['com.palm.app.settings'], 'Settings'); });
    p.list.appendChild(openSettings);
    var note = el('p', 'help', ''); p.box.appendChild(note);
    function paint() {
      sw.classList.toggle('on', enabled === true);
      sw.classList.toggle('busy', busy || enabled === null);   // until the state is known, or while it switches
      sw.setAttribute('aria-checked', enabled ? 'true' : 'false');
    }
    function clearNetworks() { while (p.list.firstElementChild !== openSettings) p.list.removeChild(p.list.firstElementChild); }
    function scan() {
      var id = ++scanId;
      clearNetworks();
      note.textContent = 'Looking for networks…';
      Promise.all([A.api('/wifi'), A.api('/status')]).then(function (r) {
        if (id !== scanId || !enabled || !L.el.isConnected) return;
        var current = (r[1].wifi || {}).ssid;
        (r[0].networks || []).forEach(function (n) {
          p.list.insertBefore(row(n.ssid, n.ssid === current ? 'Connected ✓' : n.secure ? 'Secured' : 'Open',
            function () { openSettings.run(); }), openSettings);
        });
        note.textContent = r[0].networks && r[0].networks.length ? 'To connect, open Wi-Fi settings' : 'No network list from the TV';
        if (S.focus === openSettings) A.setFocus(p.list.firstElementChild);
      }).catch(function () { if (id === scanId) note.textContent = 'The network list needs the Aurora backend'; });
    }
    // s: the TV's Wi-Fi as aurorad reads it. switching: a switch started earlier (this panel was closed) is still running.
    function show(s) {
      clearTimeout(poll);
      enabled = !!s.enabled; busy = !!s.switching; paint();
      if (!L.el.isConnected) return;
      if (busy) {
        scanId++; clearNetworks(); note.textContent = 'Switching Wi-Fi…';
        poll = setTimeout(function () { if (L.el.isConnected) A.api('/wifi/state').then(show, failed); }, 1500);
      } else if (enabled) scan();
      else { scanId++; clearNetworks(); note.textContent = 'Wi-Fi is off'; }
    }
    function failed() { busy = false; paint(); if (L.el.isConnected) note.textContent = 'Wi-Fi needs the Aurora backend'; }
    function toggle() {
      if (busy || enabled === null) return;
      var want = !enabled;
      busy = true; enabled = want; scanId++; clearNetworks(); paint();
      note.textContent = want ? 'Turning Wi-Fi on…' : 'Turning Wi-Fi off…';
      // Turning on can take half a minute (the radio, then joining the saved network).
      A.api('/wifi/power', { on: want, localKey: window.auroraLocalKey }, 100000).then(function (s) {
        show(s);
        if (!!s.enabled !== want) A.toast(want ? 'Wi-Fi did not turn on' : 'Wi-Fi did not turn off');
        else if (want) A.toast(s.connected ? 'Wi-Fi on · connected to ' + s.ssid : 'Wi-Fi on · not connected yet');
        A.refreshStatus();
      }).catch(function () {
        A.toast('Wi-Fi could not be switched');
        A.api('/wifi/state').then(show, failed);     // busy stays until the TV's real state is known
      });
    }
    paint();
    // Focus starts on the list (Up reaches the switch): one stray OK must not cut the TV's only connection.
    L = A.pushLayer({ el: p.box, first: '.row' });
    A.api('/wifi/state').then(show).catch(failed);
  };

  /* Picture mode (2.5.4): your presets for the picture on screen; "Show all presets" lists every preset, also those for
     another kind of picture (in SDR the Dolby Vision and HDR ones; marked, chosen once such a picture is on screen) and
     the hidden ones. Hold OK on a preset to rename, hide or remove it. */
  var picturePanel = function (editor, presetId) {
    var p = scrollPanel('Picture mode'), L, last = '';
    // the presets to keep (your own list, or LG's modes of every kind of picture), without the launcher's notes
    function allPresets() {
      return (Array.isArray(cfg.picturePresets) ? cfg.picturePresets : A.allPicturePresets()).map(function (preset) {
        var plain = { id: preset.id, name: preset.name, mode: preset.mode };
        if (typeof preset.backlight === 'number') plain.backlight = preset.backlight;
        return plain;
      });
    }
    function changePresets(presets) {
      save({ picturePresets: presets }).then(function () { last = ''; draw(); A.paintPicture(); });
    }
    function hiddenIds() { return Array.isArray(cfg.pictureHidden) ? cfg.pictureHidden : []; }
    function setHidden(preset, hide) {
      var ids = hiddenIds().filter(function (id) { return id !== preset.id; });
      save({ pictureHidden: hide ? ids.concat(preset.id) : ids }).then(function () { last = ''; draw(); A.paintPicture(); });
    }
    function rangesText(preset) {
      return preset.ranges && preset.ranges.length ? preset.ranges.map(function (r) { return A.RANGE_NAMES[r]; }).join(' · ') : 'Not on this TV';
    }
    function edit(preset) {
      var panel = listPanel(preset.name), layer;
      var rename = row('Rename', '›', function () {
        askText('Preset name', preset.name, function (name) {
          A.popLayer(layer);
          changePresets(allPresets().map(function (p) { return p.id === preset.id ? Object.assign({}, p, { name: name }) : p; }));
        }, 48);
      });
      panel.list.appendChild(rename);
      panel.list.appendChild(row(preset.hidden ? 'Show in the list' : 'Hide from the list', '›', function () {
        A.popLayer(layer); setHidden(preset, !preset.hidden);
      }));
      panel.list.appendChild(row('Remove preset', '›', function () {
        A.popLayer(layer); changePresets(allPresets().filter(function (p) { return p.id !== preset.id; }));
      }));
      panel.box.appendChild(el('p', 'help', 'For ' + rangesText(preset) + ' pictures. A hidden preset stays out of the list and of ◀ ▶ on the Picture mode tile.'));
      layer = A.pushLayer({ el: panel.box });
      if (editor === 'rename') { editor = null; rename.run(); }
    }
    var add = row('Add current picture as preset', '+', function () {
      if (allPresets().length >= 40) return A.toast('Remove a preset before adding another.');
      A.refreshPicture().then(function () {
        if (!S.pic.pictureMode || !isFinite(S.pic.backlight)) return A.needBackend();
        askText('Preset name', A.MODE_NAMES[S.pic.pictureMode] || S.pic.pictureMode, function (name) {
          changePresets(allPresets().concat([{ id: 'p' + Date.now(), name: name,
            mode: S.pic.pictureMode, backlight: S.pic.backlight }]));
        }, 48);
      });
    });
    add.dataset.mode = 'add';
    var showAll = row('Show all presets', cfg.pictureShowAll ? 'On' : 'Off', function () {
      save({ pictureShowAll: !cfg.pictureShowAll }).then(function () { last = ''; draw(); });
    });
    showAll.dataset.mode = 'showAll';
    var advanced = row('Advanced picture settings', '›', function () {
      A.closeLayers();
      A.tryLaunch('com.palm.app.settings', { target: 'AddOptions' })
        .then(function (ok) { if (!ok) A.toast('Could not open picture settings'); });
    });
    advanced.dataset.mode = 'advanced';
    function draw() {
      var all = A.allPicturePresets(), presets = cfg.pictureShowAll ? all : all.filter(function (preset) { return preset.available && !preset.hidden; });
      var signature = JSON.stringify(presets) + ':' + S.pic.pictureMode + ':' + S.pic.backlight + ':' + S.pic.presetId + ':' + !!cfg.pictureShowAll;
      if (signature === last) return;
      last = signature;
      var focus = S.focus && S.focus.dataset.mode;
      p.list.textContent = '';
      var selected = A.currentPicturePreset();
      presets.forEach(function (preset) {
        var current = selected && preset.id === selected.id;
        var value = current ? '✓' : !preset.available ? rangesText(preset) : preset.hidden ? 'Hidden' : '';
        var r = row(preset.name, value, function () {
          if (!preset.available) return A.toast(preset.name + ': only for ' + rangesText(preset) + ' pictures');
          A.popLayer(L); A.selectPicturePreset(preset);
        }, function () { edit(preset); });
        r.dataset.mode = preset.id;
        if (current) r.classList.add('current');
        if (!preset.available) r.classList.add('presetUnavailable');
        if (preset.hidden) r.classList.add('presetHidden');
        p.list.appendChild(r);
      });
      showAll.querySelector('.rValue').textContent = cfg.pictureShowAll ? 'On' : 'Off';
      p.list.appendChild(add);
      p.list.appendChild(showAll);
      p.list.appendChild(advanced);
      if (L && A.topLayer() === L) A.setFocus(Array.prototype.find.call(p.list.children, function (node) {
        return focus && node.dataset.mode === focus;
      }) || p.list.querySelector('.current, .row'));
    }
    draw();
    p.box.appendChild(el('p', 'help', 'Hold OK on a preset to rename, hide or remove it.'));
    hooks.pictureUpdated = draw;
    L = A.pushLayer({ el: p.box, first: '.current', onClose: function () { hooks.pictureUpdated = null; } });
    if (editor === 'add') add.run();
    if (editor === 'rename') {
      var preset = A.allPicturePresets().find(function (v) { return v.id === presetId; });
      if (preset) edit(preset); else editor = null;
    }
    A.refreshPicture();
  };

  /* ------------------------------------------------------------ screensaver: how fast the fireworks go */
  var screensaverPanel = function () {
    var p = listPanel('Screensaver'), L;
    var speeds = window.Fireworks.SPEEDS, cur = cfg.fwSpeed || 'slow';
    Object.keys(speeds).forEach(function (name) {
      var r = row(speeds[name].label, name === cur ? '✓' : '', function () {
        save({ fwSpeed: name }).then(function (ok) {
          if (!ok || A.topLayer() !== L) return;
          A.popLayer(L); A.startFireworks();
        });
      });
      if (name === cur) r.classList.add('current');
      p.list.appendChild(r);
    });
    var when = row('Starts after', ssLabel(ssSeconds()), function () {
      ssTimePanel(function () { when.querySelector('.rValue').textContent = ssLabel(ssSeconds()); help.textContent = ssHelp(); });
    });
    p.list.appendChild(when);
    var whenPaused = row('After a title is paused', pausedLabel(pausedSeconds()), function () {
      pausedTimePanel(function () { whenPaused.querySelector('.rValue').textContent = pausedLabel(pausedSeconds()); help.textContent = ssHelp(); });
    });
    p.list.appendChild(whenPaused);
    p.list.appendChild(row('Start now', '›', function () { A.popLayer(L); A.startFireworks(); }));
    var help = el('p', 'help', ssHelp());
    p.box.appendChild(help);
    L = A.pushLayer({ el: p.box, first: '.current' });
  };
  hooks.screensaverPanel = screensaverPanel;

  /* ------------------------------------------------------------ when the screensaver starts (seconds; 0 = never) */
  var SS_TIMES = [[15, '15 seconds'], [30, '30 seconds'], [60, '1 minute'], [120, '2 minutes'], [300, '5 minutes'],
    [600, '10 minutes'], [1800, '30 minutes'], [0, 'Never']];
  function ssSeconds() { return typeof cfg.idleSeconds === 'number' ? cfg.idleSeconds : 15; }
  function ssLabel(s) { var t = SS_TIMES.filter(function (x) { return x[0] === s; })[0]; return t ? t[1] : s + ' s'; }
  /* After a pause (2.5.4): the screensaver this long after a title is paused (aurorad pausedIdleSeconds, 15 s unless
     chosen); "Same as above" waits the general time. Only a button press restarts this wait, not the pointer. */
  var PAUSE_TIMES = [[15, '15 seconds'], [30, '30 seconds'], [60, '1 minute'], [120, '2 minutes'], [300, '5 minutes'],
    [600, '10 minutes'], [0, 'Same as “starts after”']];
  function pausedSeconds() { return typeof cfg.pausedIdleSeconds === 'number' ? cfg.pausedIdleSeconds : 15; }
  function pausedLabel(s) { var t = PAUSE_TIMES.filter(function (x) { return x[0] === s; })[0]; return t ? t[1] : s + ' s'; }
  function pausedText(s) { return s ? pausedLabel(s) : ssLabel(ssSeconds()); }
  function ssHelp() {
    var s = ssSeconds(), paused = pausedSeconds();
    return (s ? 'Starts after ' + ssLabel(s) + ' with no media playing, and ' + pausedText(paused) +
      ' after a title is paused (in any app and the PC player; moving the pointer does not restart it)' +
      '. HDMI is excluded. ' : 'Never starts by itself. ') + 'The Movies button starts and stops it.';
  }
  function timePanel(title, times, cur, change, after) {
    var p = listPanel(title), L;
    times.forEach(function (t) {
      var r = row(t[1], t[0] === cur ? '✓' : '', function () {
        change(t[0]);
        A.popLayer(L);
        if (after) after();
      });
      if (t[0] === cur) r.classList.add('current');
      p.list.appendChild(r);
    });
    L = A.pushLayer({ el: p.box, first: '.current' });
  }
  function ssTimePanel(after) {
    timePanel('Screensaver starts after', SS_TIMES, ssSeconds(), function (v) { save({ idleSeconds: v }); }, after);
  }
  function pausedTimePanel(after) {
    timePanel('After a title is paused', PAUSE_TIMES, pausedSeconds(), function (v) { save({ pausedIdleSeconds: v }); }, after);
  }

  /* ------------------------------------------------------------ a tall panel whose list scrolls (long lists) */
  function scrollPanel(title) {
    var box = el('div', 'panel tall'), wrap = el('div', 'gridWrap panelWrap'), list = el('div', 'rows');
    box.appendChild(el('h3', '', title)); wrap.appendChild(list); box.appendChild(wrap);
    return { box: box, list: list };
  }

  /* ------------------------------------------------------------ which buttons the quick settings show */
  // Built-in buttons on / off, and app shortcuts (a button that opens the app). Saved as ccShown and ccApps.
  function addPixelShortcut(shown, id) {
    return !cfg.ccPixelButtonsManaged && shown.indexOf(id) < 0 ? shown.concat(id) : shown;
  }
  function visibleCcButtons() {
    if (!Array.isArray(cfg.ccShown)) return A.CC_DEFAULT;
    var shown = cfg.ccFeatureButtonsManaged ? cfg.ccShown : cfg.ccShown.concat(A.CC_FEATURE_IDS.filter(function (id) {
      return cfg.ccShown.indexOf(id) < 0;
    }));
    shown = addPixelShortcut(shown, 'pixelCleaning');
    return !cfg.ccDimButtonManaged && shown.indexOf('uiDim') < 0 ? shown.concat('uiDim') : shown;
  }
  function visibleCcGrid() {
    return Array.isArray(cfg.ccGridShown) ? addPixelShortcut(cfg.ccGridShown, 'pixelCleaningBig') : A.CC_GRID_DEFAULT;
  }
  function saveCcVisibility(change) {
    save(Object.assign({ ccShown: visibleCcButtons(), ccGridShown: visibleCcGrid(),
      ccFeatureButtonsManaged: true, ccPixelButtonsManaged: true, ccDimButtonManaged: true }, change));
  }
  var drawerReady = false;
  hooks.prepareCC = function () {
    if (drawerReady) return;
    drawerReady = true;
    document.querySelectorAll('#cc [data-icon]').forEach(function (node) { node.innerHTML = A.UI[node.dataset.icon] || ''; });
    applyCc();
    $('cc').classList.add('prepared');
  };
  function applyCc() {
    if (!drawerReady) return;
    A.renderCcRound(visibleCcButtons(), cfg.ccApps);
    A.renderCcGrid(visibleCcGrid(), cfg.ccGridWidths);
    A.applyCcOrder(cfg.ccOrder);
    paintDnd();
    if (hooks.paintCinema) hooks.paintCinema();
  }
  function hideApp(id) {
    var ids = cfg.hiddenLauncherApps || [];
    if (ids.indexOf(id) < 0) save({ hiddenLauncherApps: ids.concat(id) });
    A.renderAppGrid();
  }
  function hiddenAppsPanel() {
    var p = scrollPanel('Hidden apps'), L;
    function draw(focus) {
      p.list.textContent = '';
      (cfg.hiddenLauncherApps || []).forEach(function (id, index) {
        var item = row(A.titleOf(id), 'Show', function () {
          save({ hiddenLauncherApps: cfg.hiddenLauncherApps.filter(function (hidden) { return hidden !== id; }) });
          draw(Math.min(index, cfg.hiddenLauncherApps.length - 1));
        });
        p.list.appendChild(item);
      });
      if (!p.list.firstChild) {
        p.list.appendChild(el('p', 'help', 'Hold OK on an app in Apps to hide it here.'));
        p.list.appendChild(button('btn', 'Back', function () { A.popLayer(L); }));
      }
      if (A.topLayer() === L && L) A.setFocus(p.list.children[focus] || p.list.querySelector('.f'));
    }
    draw(0);
    L = A.pushLayer({ el: p.box, onClose: function () { if (S.view === 'apps') A.renderAppGrid(); } });
  }
  hooks.ccWidth = function (act, width) {
    save({ ccGridWidths: Object.assign({}, cfg.ccGridWidths, { [act]: width }) });
    A.renderCcGrid(visibleCcGrid(), cfg.ccGridWidths);
  };
  hooks.ccRemove = function (act) {
    if (/^app:/.test(act)) save({ ccApps: (cfg.ccApps || []).filter(function (x) { return x !== act.slice(4); }) });
    else if (A.CC_GRID_DEFAULT.indexOf(act) >= 0)
      saveCcVisibility({ ccGridShown: visibleCcGrid().filter(function (x) { return x !== act; }) });
    else saveCcVisibility({ ccShown: visibleCcButtons().filter(function (x) { return x !== act; }) });
    applyCc();
    A.setFocus(document.querySelector('#cc .ccRound .f') || document.querySelector('#cc .f'));
  };

  function inputMenu(manage, after) {
    var p = scrollPanel(manage ? 'Manage inputs' : 'Inputs'), L, loading = !S.inputs.length, refreshTimer, drawnInputs;
    if (!manage) {
      p.box.classList.add('inputPicker', 'liquidMaterial');
      p.box.dataset.pickerTheme = cfg.inputPickerTheme !== 'overall' ? cfg.inputPickerTheme : overallBase();
      p.box.dataset.pickerSize = cfg.inputPickerSize;
    }
    function draw(focus) {
      drawnInputs = S.inputs;
      p.list.textContent = '';
      function add(key, label, value, run) {
        var item = row(label, value, run); item.dataset.inputChoice = key;
        p.list.appendChild(item);
        if (key === focus) A.setFocus(item);
      }
      var inputs = S.inputs.filter(function (input) {
        return /^com\.webos\.app\.hdmi[1-4]$/.test(input.id) &&
          (manage || (!input.hidden && ['unplugged', 'off', 'no-signal'].indexOf(A.inputState(input)) < 0));
      });
      inputs.forEach(function (input) {
        var port = 'HDMI ' + input.port;
        var name = A.inputName(input), label = name === port ? name : port + ' · ' + name;
        var visible = !input.hidden;
        var status = A.INPUT_STATES[A.inputState(input)];
        var value = manage ? (visible ? 'Show when available' : 'Hidden in picker') : status;
        add(input.id, label, value, function () {
          if (manage) {
            A.changeInput({ id: input.id, hidden: visible }).then(function () {
              if (A.topLayer() === L) draw(input.id);
            }).catch(A.needBackend);
            return;
          }
          A.tryLaunch(input.id).then(function (ok) {
            if (ok && !A.overlay) { A.popLayer(L); A.closeCC(); }
            if (!ok) A.toast('Could not open ' + name);
          });
        });
      });
      if (!manage) {
        if (!inputs.length) p.list.appendChild(el('p', 'help', loading ? 'Looking for HDMI inputs…' : 'No HDMI inputs are visible.'));
        add('manage', 'Manage inputs', '›', function () {
          inputMenu(true, function () { if (A.topLayer() === L) draw('manage'); });
        });
      }
    }
    draw();
    L = A.pushLayer({
      // Over HDMI the picker is on the first frame the window shows (2.6.5), as Quick Settings is; in Aurora it slides.
      el: p.box, inputPicker: !manage, instant: !!A.overlay, onClose: function () {
        clearTimeout(refreshTimer); if (after) after();
      },
      onBack: !manage && A.overlay && !S.cc && !A.topLayer() ? function () {
        A.popLayer(L); A.dismissPicker(); return true;
      } : undefined
    });
    function refresh(first) {
      if (!p.box.isConnected) return;
      // The first read starts at once, also while webOS is still bringing the overlay window up (the page is hidden
      // then). Waiting for the next poll made the Input button take about 1.5 s to list the inputs.
      if (!first && (document.hidden || A.topLayer() !== L)) { refreshTimer = setTimeout(refresh, 1500); return; }
      var wasLoading = loading;
      A.loadInputs().then(function () {
        loading = false;
        if (!p.box.isConnected) return;
        if (A.topLayer() === L && (drawnInputs !== S.inputs || wasLoading)) {
          draw(S.focus && S.focus.dataset.inputChoice);
          if (!S.focus || !S.focus.isConnected) A.setFocus(p.list.querySelector('.f'));
        }
        refreshTimer = setTimeout(refresh, 1500);
      });
    }
    refresh(true);
  }

  var volumePanel = function () {
    A.api('/volume').then(function (r) {
      if (typeof r.volume !== 'number') return A.toast('The TV did not report the volume');
      var p = listPanel('Volume'), v = r.volume, timer = 0;
      var s = button('slider', undefined, function () {});
      var track = el('div', 'track'), fill = el('div', 'fill'), val = el('div', 'val');
      track.appendChild(fill); s.appendChild(track); s.appendChild(val);
      function paint() { fill.style.transform = 'scaleX(' + v / 100 + ')'; val.textContent = v; }
      paint(); p.list.appendChild(s);
      p.box.appendChild(el('p', 'help', '◀ ▶ changes the volume'));
      A.pushLayer({ el: p.box, onKey: function (dir) {
        if (dir !== 'left' && dir !== 'right') return false;
        v = Math.max(0, Math.min(100, v + (dir === 'left' ? -2 : 2))); paint();
        clearTimeout(timer); timer = setTimeout(function () { A.api('/volume', { volume: v }).catch(A.needBackend); }, 150);
        return true;
      } });
    }).catch(A.needBackend);
  };

  /* ------------------------------------------------------------ sleep: pick the time the TV turns off */
  function two(n) { return (n < 10 ? '0' : '') + n; }
  function minutesUntil(h, m, now) {
    var d = new Date(now); d.setHours(h, m, 0, 0);
    if (d <= now) d.setDate(d.getDate() + 1);
    return Math.ceil((d - now) / 60000);
  }
  function spanText(min) { return min < 60 ? min + ' min' : Math.floor(min / 60) + ' h ' + (min % 60) + ' min'; }
  var sleepPicker = function () {
    A.api('/sleep').then(function (cur) {
      var start = new Date(Date.now() + (cur.minutesLeft || 30) * 60000);
      var h = start.getHours(), m = Math.ceil(start.getMinutes() / 5) * 5;
      if (m === 60) { m = 0; h = (h + 1) % 24; }
      var col = 0, L;
      var p = listPanel('Turn off at', 'sleepPanel');
      var wheel = button('wheel', undefined, function () { apply(minutesUntil(h, m, new Date())); });
      var hours = el('div', 'wcol'), mins = el('div', 'wcol');
      var times = el('div', 'wtimes');
      times.appendChild(hours); times.appendChild(el('div', 'colon', ':')); times.appendChild(mins);
      var left = el('div', 'wleft');
      wheel.appendChild(times); wheel.appendChild(left);
      p.list.appendChild(wheel);
      var cancel = row('Cancel sleep timer', cur.minutesLeft ? spanText(cur.minutesLeft) + ' left' : 'Off', function () { apply(0); });
      p.list.appendChild(cancel);
      var power = row('Turn TV off now', '›', function () {
        confirmBox('Turn off the TV now?', 'Turn off', function () {
          A.api('/sleep', { powerOff: true }, 22000).then(function (reply) {
            if (reply.ok) A.popLayer(L);
          }).catch(function () { A.toast('The TV did not confirm power-off'); });
        });
      });
      p.list.appendChild(power);
      p.box.appendChild(el('p', 'help', '▲ ▼ change the time · ▶ after minutes reaches actions · OK starts the timer'));
      function column(node, value, step, mod, active) {
        node.innerHTML = '';
        [-2, -1, 0, 1, 2].forEach(function (i) {
          node.appendChild(el('div', 'n' + (i === 0 ? ' now' : '') + (Math.abs(i) === 2 ? ' far' : ''), two(((value + i * step) % mod + mod) % mod)));
        });
        node.classList.toggle('active', active);
      }
      function paint() {
        column(hours, h, 1, 24, col === 0); column(mins, m, 5, 60, col === 1);
        left.textContent = 'Turns off in ' + spanText(minutesUntil(h, m, new Date()));
      }
      function apply(minutes) {
        A.setSleep(minutes).then(function () {
          A.popLayer(L);
          A.toast(minutes ? 'The TV turns off in ' + spanText(minutes) : 'Sleep timer off');
        }).catch(A.needBackend);
      }
      paint();
      L = A.pushLayer({ el: p.box, onKey: function (dir) {
        if (S.focus !== wheel) {
          if (dir !== 'left') return false;
          A.setFocus(wheel); return true;
        }
        if (dir === 'left') col = Math.max(0, col - 1);
        else if (dir === 'right') {
          if (col === 1) { A.setFocus(cancel); return true; }
          col = 1;
        }
        else {
          var d = dir === 'up' ? -1 : 1;
          if (col === 0) h = (h + d + 24) % 24;
          else if (col === 1) m = (m + d * 5 + 60) % 60;
        }
        paint(); return true;
      } });
    }).catch(A.needBackend);
  };

  /* ------------------------------------------------------------ notifications (glass banners from the left) */
  var queue = [], showing = null, noteTimer = 0;
  function allowed() { return cfg.notifications && !cfg.dnd; }
  function notify(n) {
    if (!allowed() && !n.force) return;
    queue.push(n); nextNote();
  }
  function nextNote() {
    if (showing || !queue.length || document.hidden) return;
    clearTimeout(noteTimer);
    if (S.mode === 'fireworks' || S.cc || A.topLayer()) {
      noteTimer = setTimeout(nextNote, 4000);
      return;
    }
    var n = queue.shift();
    var node = el('div', 'note' + (n.rain ? ' rain' : ''));
    var ico = el('div', 'nIcon'); if (n.icon) ico.innerHTML = n.icon; if (n.big) ico.textContent = n.big;
    var txt = el('div', 'nText');
    txt.appendChild(el('div', 'nTitle', n.title));
    if (n.sub) txt.appendChild(el('div', 'nSub', n.sub));
    node.appendChild(ico); node.appendChild(txt);
    if (n.toggle !== undefined) node.appendChild(el('div', 'switch' + (n.toggle ? ' on' : '')));
    $('notes').appendChild(node);
    showing = node;
    requestAnimationFrame(function () { requestAnimationFrame(function () { node.classList.add('show'); }); });
    setTimeout(function () {
      node.classList.remove('show');
      setTimeout(function () { node.remove(); showing = null; nextNote(); }, 500);
    }, n.ms || 6000);
  }
  A.notify = notify;
  if (!A.overlay) document.addEventListener('visibilitychange', nextNote);

  var lastWeather = A.overlay ? {} : A.load('lastWeatherNote', {}), weatherShown = false;
  hooks.weather = function (w) {
    var today = new Date().toDateString();
    if (!weatherShown || lastWeather.text !== w.text) {
      if (!allowed()) return;
      weatherShown = true;
      notify({ big: w.temp + '°', title: w.text, sub: w.city + ' · max ' + w.max + '° min ' + w.min + '°', rain: /rain|drizzle|shower|thunder/i.test(w.text) });
      lastWeather.text = w.text;
    }
    // from the forecast only: this is not an official weather warning
    if (w.gusts >= 60 && lastWeather.windDay !== today && allowed()) {
      lastWeather.windDay = today;
      notify({ icon: A.ICONS.storm, title: 'Strong wind in today’s forecast', sub: 'Gusts up to ' + w.gusts + ' km/h (forecast, not an official warning)' });
    }
    A.store('lastWeatherNote', lastWeather);
  };
  hooks.apps = function (list) {
    if ((cfg.ccApps || []).length && S.mode !== 'ccmove') A.afterDrawer(applyCc);     // app shortcuts get their real icons

    var cached = A.load('knownApps', []);
    var known = new Set(Array.isArray(cached) ? cached : []);
    var ids = list.map(function (a) { return a.id; });
    if (known.size) {
      var added = list.filter(function (a) { return !known.has(a.id); });
      added.slice(0, 3).forEach(function (a) { notify({ icon: A.UI.apps, title: a.title + ' was installed', sub: 'Find it in Apps' }); });
    }
    if (ids.length && (known.size !== ids.length || (added && added.length))) A.store('knownApps', ids);
  };

  function setDnd(on, quiet) {
    save({ dnd: !!on }); paintDnd();
    if (on) queue.length = 0;
    if (!quiet) A.toast('Do Not Disturb ' + (on ? 'on' : 'off'));
  }
  function paintDnd() {
    var button = document.querySelector('#cc [data-act="dnd"]');
    if (button) button.classList.toggle('on', !!cfg.dnd);
    var dim = document.querySelector('#cc [data-act="uiDim"]');
    if (dim) dim.classList.toggle('on', uiLight() < 100);
  }
  function uiLight() { return cfg.uiLight < 100 ? 30 : 100; }
  // Quick Settings > Dim menus: everything drawn as a menu at 30 % brightness (also the remote's Guide button), here, in Scarlet and in YouTube. What the
  // brightness bar dims (inputs, films) stays as it is.
  function applyDim() {
    document.documentElement.classList.toggle('uiDim', uiLight() < 100);
    document.documentElement.style.setProperty('--ui-light', String(uiLight() / 100));
    paintDnd();
  }
  hooks.uiDim = function () { save({ uiLight: uiLight() < 100 ? 100 : 30 }); applyDim(); };
  hooks.uiLight = hooks.uiDim;
  A.uiLight = uiLight; A.applyDim = applyDim;
  A.setDnd = setDnd;

  /* ------------------------------------------------------------ recently opened apps */
  // Opened by holding BACK in any app (the backend sees the long press) or from the control center.
  // Classic: a dark full screen. Glass: a frosted card floating over the wallpaper, like the control center.
  // The list comes with the launch from the backend (hold BACK) or from the copy kept here, so the screen opens at once
  // instead of after a round trip; the copy is refreshed whenever Aurora comes back to the front.
  var recentIds = A.load('recent', []);
  if (!Array.isArray(recentIds)) recentIds = [];
  var recentRead;
  function rememberRecent(ids) {
    if (!Array.isArray(ids) || JSON.stringify(ids) === JSON.stringify(recentIds)) return;
    recentIds = ids; A.store('recent', ids);
  }
  function fetchRecent() {
    if (!recentRead) recentRead = A.api('/recent').then(function (r) {
      rememberRecent(r.recent); return recentIds;
    }).finally(function () { recentRead = null; });
    return recentRead;
  }
  var recents = function (list, opts) {
    if (A.topLayer() || S.mode !== 'nav') return;
    A.closeCC(true);
    rememberRecent(list);
    var ready = Array.isArray(list) || recentIds.length ? Promise.resolve(recentIds) : fetchRecent();
    ready.then(function (got) {
      if (A.topLayer()) return;
      var ids = (got || []).filter(function (id) { return typeof id === 'string' && id; }).slice(0, 7);
      var glass = A.overlay || S.theme === 'glass';
      var box = el('div', 'full recents ' + (glass ? 'recentsGlass' : 'recentsClassic')), L;
      var card = glass ? el('div', 'recentsCard glass glassbg') : box;
      if (glass) box.appendChild(card);
      var heading = el('div', 'recentsHeading'), closing = false;
      heading.appendChild(el('h2', '', 'Recently opened')); card.appendChild(heading);
      var strip = el('div', 'strip hscroll'), help = el('p', 'help', '');
      var closeAll = button('btn recentsCloseAll', 'Close all', function () {
        if (closing) return;
        closing = true;
        closeAll.textContent = 'Closing…';
        A.api('/recent/close-all', {}, 16000).then(function (result) {
          recentIds = result.recent || []; A.store('recent', recentIds);
          if (A.topLayer() !== L) return;
          if (A.overlay && !result.failed) return dismiss();
          Array.prototype.slice.call(strip.children).forEach(function (col) {
            if (recentIds.indexOf(col.dataset.recentApp) < 0) col.remove();
          });
          if (!strip.children.length) empty();
          if (result.failed) A.toast(result.failed === 1 ? 'One app could not close' : result.failed + ' apps could not close');
        }).catch(A.needBackend).then(function () {
          closing = false; closeAll.textContent = 'Close all';
        });
      });
      if (ids.length) heading.appendChild(closeAll);
      function empty() {
        closeAll.remove();
        help.textContent = 'Nothing open. Apps you open appear here.';
        strip.appendChild(button('btn', 'Back', dismiss));
        if (A.topLayer() === L) A.setFocus(strip.querySelector('.f'));
      }
      // Each app: a close button (×) above it, then the app. Closing stops the app on the TV (an HDMI input is only taken
      // off the list) and the row closes up.
      function closeApp(id, col) {
        var cols = Array.prototype.slice.call(strip.children), i = cols.indexOf(col);
        var next = cols[i + 1] || cols[i - 1];
        A.api('/recent/close', { id: id }).catch(function () {});
        recentIds = recentIds.filter(function (x) { return x !== id; }); A.store('recent', recentIds);
        if (next) A.setFocus(next.querySelector('.rclose'));
        col.classList.add('gone');
        setTimeout(function () { col.remove(); if (!strip.children.length && A.topLayer() === L) empty(); }, 230);
      }
      function dismiss() {
        A.popLayer(L);
        if (A.overlay) A.endOverlay();
      }
      var tiles = {};
      function recentTile(id) {
        var input = A.inputById(id), tile;
        if (input) {
          tile = el('div', 'tile f'); var face = el('div', 'face'), ico = el('div', 'inputFace');
          A.inputIcon(input, ico); face.appendChild(ico); tile.appendChild(face);
          tile.appendChild(el('div', 'label', A.inputName(input)));
        } else {
          tile = A.makeTile(id);
        }
        delete tile.dataset.app;
        tile.run = function () {
          if (A.overlay) {
            if (opts && opts.returnTo === id) return dismiss();
            return A.tryLaunch(id).then(function (ok) { if (!ok) A.toast('Could not open ' + A.titleOf(id)); });
          }
          A.blackout(function () { A.popLayer(L); A.launch(id); });
        };
        return tile;
      }
      ids.forEach(function (id) {
        var tile = tiles[id] = recentTile(id);
        var col = el('div', 'rcol');
        col.dataset.recentApp = id;
        var x = button('rclose', undefined, function () { closeApp(id, col); });
        x.innerHTML = A.SVG('<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>');
        col.appendChild(x); col.appendChild(tile);
        strip.appendChild(col);
      });
      card.appendChild(strip);
      help.textContent = 'OK opens · ▲ to the × closes an app · BACK goes back · hold BACK in any app to come here';
      card.appendChild(help);
      L = A.pushLayer({ el: box, first: '.tile', instant: !!(opts && opts.instant),
        onKey: function (direction) {
          if (direction === 'up' && S.focus && S.focus.classList.contains('rclose') && closeAll.isConnected) {
            A.setFocus(closeAll); return true;
          }
          if (direction === 'down' && S.focus === closeAll) {
            A.setFocus(strip.querySelector('.rclose')); return true;
          }
          return false;
        },
        onBack: function () { dismiss(); return true; } });
      if (A.overlay && ids.length) {
        var refreshApps = A.api('/apps').then(function (r) {
          (r.apps || []).forEach(function (app) { S.apps[app.id] = app; });
          A.store('apps', r.apps || []);
        }).catch(function () {});
        var refreshInputs = ids.some(function (id) { return /^com\.webos\.app\.hdmi[1-4]$/.test(id); })
          ? A.api('/inputs').then(function (r) { S.inputs = r.inputs || []; S.logos = r.logos || {}; }).catch(function () {})
          : Promise.resolve();
        Promise.all([refreshApps, refreshInputs]).then(function () {
          if (A.topLayer() !== L) return;
          ids.forEach(function (id) {
            var old = tiles[id];
            if (!old.isConnected || old.parentNode.classList.contains('gone')) return;
            var next = recentTile(id);
            old.replaceWith(next);
            if (S.focus === old) A.setFocus(next);
          });
        });
      }
      if (!ids.length) empty();
      A.placeGlass();
    }).catch(A.needBackend);
  };

  /* ------------------------------------------------------------ Aurora settings */
  function restartTv() {
    confirmBox('Restart the TV now?', 'Restart', function () {
      A.api('/reboot', {}).then(function () { A.toast('Restarting the TV…'); }).catch(A.needBackend);
    });
  }
  function chooseMyLook(done, source) {
    ++revision;
    var body = source ? { mylookSource: source } : { overallTheme: 'mylook' };
    settingWrites = settingWrites.then(function () { return A.api('/settings', body, 15000); }).then(function (remote) {
      applyRemoteSettings(remote);
      done();
    }).catch(function () { A.toast('Could not restore Default'); });
  }
  A.settingsTools = { DEFAULTS, THEMES, GLASS_TINTS, TINT_STRENGTHS, GLASS_CLEAR, SCREEN_GLASS, save, applyTheme, applyTint, setTheme, overallBase,
    chooseMyLook, rememberInProfile, setDnd, applyProfiles, activeProfile, profilePanel,
    visibleCcGrid, visibleCcButtons, saveCcVisibility, applyCc, inputMenu, hiddenAppsPanel, restartTv,
    ssLabel, ssSeconds, ssTimePanel, pausedLabel, pausedSeconds, pausedTimePanel,
    row, listPanel, scrollPanel, confirmBox, askText };
  A.lazyHook('tvSettings', 'settings-ui.js', 'settings-ui.css');
  A.lazyHook('aurora', 'settings-ui.js', 'settings-ui.css');
  A.lazyHook('wallRotation', 'settings-ui.js', 'settings-ui.css');
  A.lazyHook('privacy', 'privacy-ui.js');
  Object.assign(hooks, {
    hideApp: hideApp,
    hiddenApps: hiddenAppsPanel,
    confirmUninstall: function (title, run) { confirmBox('Uninstall “' + title + '” from this TV?', 'Uninstall', run); },
    appUninstalled: function (id) {
      if ((cfg.hiddenLauncherApps || []).indexOf(id) >= 0)
        save({ hiddenLauncherApps: cfg.hiddenLauncherApps.filter(function (app) { return app !== id; }) });
      if (Array.isArray(cfg.ccApps)) cfg.ccApps = cfg.ccApps.filter(function (app) { return app !== id; });
      A.store('settings', cfg); applyCc();
    },
    profile: profilePanel,
    sleep: sleepPicker,
    pixelCleaning: function (fromScarlet) {
      function returnToDrawer() {
        if (fromScarlet === true && !document.hidden && !A.topLayer()) A.tryLaunch('com.aurora.scarlet').catch(function () {});
      }
      var box = el('div', 'dialog small'), buttons = el('div', 'buttons'), L;
      box.appendChild(el('h3', '', 'Pixel Cleaning'));
      box.appendChild(el('p', 'help', 'Now turns the picture off. Later runs once when you turn the TV off.'));
      var sending = false;
      function choose(when) {
        if (sending || A.topLayer() !== L) return;
        var pending = fromScarlet === true && when === 'later';
        if (pending) sending = true;
        else A.popLayer(L);
        if (!when) return returnToDrawer();
        var body = when === 'later' ? { schedule: true } : { start: true };
        body.localKey = window.auroraLocalKey;
        A.api('/pixel-cleaning', body, 10000).then(function (result) {
          A.paintPixelCleaning(result);
          if (when === 'later') {
            A.toast('Pixel Cleaning scheduled for the next power-off');
            if (pending && A.topLayer() === L) { A.popLayer(L); returnToDrawer(); }
          }
          else A.closeCC();
        }).catch(function () {
          sending = false;
          A.toast('The TV did not confirm Pixel Cleaning');
        });
      }
      buttons.appendChild(button('btn', 'Now', function () { choose('now'); }));
      buttons.appendChild(button('btn', 'Later', function () { choose('later'); }));
      buttons.appendChild(button('btn cancel', 'Cancel', function () { choose(); }));
      box.appendChild(buttons);
      L = A.pushLayer({ el: wrapDialog(box), first: '.cancel', onBack: function () { if (sending) return false; choose(); return true; } });
    },
    volume: volumePanel,
    recent: recents,
    openRecents: recents,
    inputMenu: inputMenu,
    restartTv: restartTv,
    dnd: function () { setDnd(!cfg.dnd); },
    visible: reloadSettings,
    // your order for the control center (main.js: hold OK > Move)
    ccOrder: function (order) { save({ ccOrder: order }); }
  });
  hooks.picturePanel = picturePanel;

  /* ------------------------------------------------------------ "hello" greeting */
  var intro = null;
  function endIntro() {
    if (!intro) return false;
    var node = intro; intro = null;
    node.classList.add('done');
    setTimeout(function () { node.remove(); }, 900);
    return true;
  }
  hooks.introKey = endIntro;
  document.addEventListener('mousedown', endIntro);
  function startIntro() {
    var p = A.launchParams();
    if (!cfg.intro || p.fireworks || p.controlCenter) return;
    intro = el('div'); intro.id = 'intro';
    intro.appendChild(el('span', '', 'hello'));
    document.body.appendChild(intro);
    setTimeout(endIntro, 2600);
  }

  /* ------------------------------------------------------------ boot */
  $('timePill').run = function () { A.openCC(); };
  applyTheme(cfg.theme, true); applyDim();
  applyProfiles(); paintAvatars();
  if (!A.overlay) A.renderTabs(cfg.headerHidden);
  A.startHome();
  if (!A.overlay) startIntro();
  function applyRemoteSettings(remote) {
    var changed = Object.create(null);
    Object.keys(remote || {}).forEach(function (k) {
      if (k in dirty || cfg[k] === remote[k] || JSON.stringify(cfg[k]) === JSON.stringify(remote[k])) return;
      cfg[k] = remote[k]; changed[k] = true;
    });
    var keys = Object.keys(changed);
    if (!keys.length) return;
    A.store('settings', cfg);
    A.applyDrawerSettings(function () {
      if (changed.theme || changed.overallTheme || changed.mylookBase ||
          changed.hdmiStyle || changed.glassTint || changed.glassTintStrength || changed.glassClear || changed.screenGlass) applyTheme(cfg.theme);
      if (changed.profiles || changed.activeProfile) paintAvatars();
      if (changed.profilesOff) { applyProfiles(); A.invalidateDrawer(); }
      if (changed.dnd) paintDnd();
      if (changed.uiLight) applyDim();
      if (changed.clockZone || changed.ccClockZone || changed.clockTemp || changed.ccTemp) { A.paintClock(); A.invalidateDrawer(); }
      if (changed.picturePresets || changed.pictureHidden) A.paintPicture();
      if (S.mode !== 'ccmove' && keys.some(function (k) { return /^cc/.test(k); })) applyCc();
      if (changed.headerHidden && !A.overlay) A.renderTabs(cfg.headerHidden);
      if (changed.hiddenLauncherApps && S.view === 'apps') A.renderAppGrid();
      if (changed.intro && !cfg.intro) endIntro();
    });
  }
  var settingsRead = null, settingsRetry = 0;
  function reloadSettings(opening) {
    if (settingsRead) return settingsRead;
    clearTimeout(settingsRetry);
    var startedAt = revision, wall = A.wallpaperRevision(), recent = recentIds;
    var useOpening = A.overlay && opening && !Object.keys(dirty).length;
    settingsRead = settingWrites.then(function () {
      if (useOpening) return opening.then(function (data) { return data.settings || A.api('/settings', undefined, 2500); });
      return A.api(A.overlay ? '/settings' : '/settings?home=1', undefined, 2500);
    }).then(function (data) {
      if (startedAt === revision) applyRemoteSettings(data.settings || data);
      A.cfgLoaded = true;
      if (A.overlay) return;
      if (data.settings && data.settings.scarlet) {
        A.syncCatalogOptions('tv');
        A.syncCatalogOptions('anime');
        A.syncList('tv'); A.syncList('anime');
        seedSearchIndex();
      }
      if (data.settings) {
        if (recentIds === recent) rememberRecent(data.recent);
        A.homeInfo(data, wall);
      } else {
        // Compatibility with the 2.5.5 backend while an installation is being updated.
        fetchRecent().catch(function () {});
        Promise.all([A.api('/config'), A.api('/media/status').catch(function () {})]).then(function (r) {
          A.homeInfo({ weather: r[0].weather, mediaStatus: r[1] }, wall);
        }).catch(function () {});
      }
    }).catch(function () {
      if (!A.cfgLoaded && !document.hidden && performance.now() < 90000) settingsRetry = setTimeout(reloadSettings, 2000);
    }).finally(function () { settingsRead = null; });
    return settingsRead;
  }
  A.readSettings = reloadSettings;
  reloadSettings();
})();
