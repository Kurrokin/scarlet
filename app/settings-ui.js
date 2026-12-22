/* Launcher settings and wallpaper rotation. These screens load only on first use. */
(function (A) {
  'use strict';
  var S = A.S, cfg = A.cfg, hooks = A.hooks, el = A.el, button = A.button;
  // Scarlet is here as a kit, as an installed app or as Home; without it its own settings are hidden.
  function hasScarlet() { return cfg.scarletKit !== false || cfg.scarletHome === true || !!(A.S.apps && A.S.apps['com.aurora.scarlet']); }
  var swapping = false;   // one Home launcher switch at a time
  var { DEFAULTS, THEMES, GLASS_TINTS, TINT_STRENGTHS, GLASS_CLEAR, SCREEN_GLASS, save, applyTheme, applyTint, setTheme, overallBase,
    chooseMyLook, rememberInProfile, setDnd, applyProfiles, activeProfile, profilePanel,
    visibleCcGrid, visibleCcButtons, saveCcVisibility, applyCc, inputMenu, hiddenAppsPanel, restartTv,
    ssLabel, ssSeconds, ssTimePanel, pausedLabel, pausedSeconds, pausedTimePanel,
    row, listPanel, scrollPanel, confirmBox, askText } = A.settingsTools;

  var OVERALL_THEMES = { aurora: 'Aurora', glass: 'Liquid Glass', midnight: 'Midnight' };
  var PICKER_THEMES = { overall: 'Match overall theme', regular: 'Regular', aurora: 'Aurora', glass: 'Liquid Glass' };
  var PICKER_SIZES = { small: 'Small', medium: 'Medium', large: 'Large' };
  function catalogChoice(draw, key, label, name) {
    var choices = { integrated: 'Integrated · ' + name, app: name + ' app' };
    if (key === 'tvTab') {
      choices.browser = 'Browser';
      choices.livetv = 'Live TV' + (cfg.blockLiveTv !== false ? ' · blocked on this TV' : '');
    }
    var value = Object.prototype.hasOwnProperty.call(choices, cfg[key]) ? cfg[key] : DEFAULTS[key];
    function select(id) { save({ [key]: id }); draw(label); }
    return [label, choices[value], function () {
      settingChoices(label, choices, value, select, null,
        'Integrated opens inside Aurora. Choose the app to use its own library and preferences. The app must be installed.');
    }, function () { resetOption(label, function () { select(DEFAULTS[key]); }); }];
  }

  function visibilityPanel(title, choices, key, defaults, invert, apply) {
    var p = scrollPanel(title), L;
    function draw(focus) {
      p.list.textContent = '';
      var selected = key === 'ccGridShown' ? visibleCcGrid() : Array.isArray(cfg[key]) ? cfg[key] : defaults;
      choices.forEach(function (choice) {
        var has = selected.indexOf(choice[0]) >= 0;
        var item = row(choice[1], has !== invert ? 'Shown' : 'Hidden', function () {
          var change = {};
          change[key] = has ? selected.filter(function (id) { return id !== choice[0]; }) : selected.concat([choice[0]]);
          if (key === 'ccGridShown') saveCcVisibility(change); else save(change);
          apply(); draw(choice[0]);
        });
        p.list.appendChild(item);
        if (choice[0] === focus) A.setFocus(item);
      });
    }
    draw();
    L = A.pushLayer({ el: p.box });
    return L;
  }
  function headerPanel() {
    visibilityPanel('Header tabs', A.OPTIONAL_TABS, 'headerHidden', [], true, function () { A.renderTabs(cfg.headerHidden); });
  }
  // Blue Crimson is drawn by Scarlet: its Home and pages, and the fast panels over HDMI and apps.
  var CRIMSON_PARTS = [['theme', 'Colours and background'], ['home', 'Home'], ['quick', 'Quick Settings'], ['picker', 'Input picker'],
    ['recents', 'Recently opened'], ['tv', 'TV'], ['anime', 'Anime'], ['pc', 'PC'], ['settings', 'Settings pages']];
  function crimsonPanel() {
    var p = scrollPanel('Blue Crimson');
    function draw(focusKey) {
      var on = cfg.crimson || {}, all = CRIMSON_PARTS.every(function (x) { return on[x[0]]; });
      p.list.innerHTML = '';
      [['all', 'Everywhere']].concat(CRIMSON_PARTS).forEach(function (x) {
        var r = row(x[1], onOff(x[0] === 'all' ? all : on[x[0]]), function () {
          var next = {};
          CRIMSON_PARTS.forEach(function (y) { if (x[0] === 'all' ? !all : y[0] === x[0] ? !on[y[0]] : on[y[0]]) next[y[0]] = true; });
          save({ crimson: next }); draw(x[0]);
        });
        p.list.appendChild(r);
        if (x[0] === focusKey) A.setFocus(r);
      });
      if (!focusKey) A.setFocus(p.list.querySelector('.f'));
    }
    p.box.appendChild(el('p', 'help', 'A theme and a layout for each screen, in Scarlet and in the fast panels over HDMI. The layouts work with every theme.'));
    A.pushLayer({ el: p.box });
    draw();
  }
  function largeShortcutsPanel() {
    visibilityPanel('Large quick settings shortcuts', A.CC_GRID_DEFAULT.map(function (id) { return [id, A.ccName(id)]; }),
      'ccGridShown', A.CC_GRID_DEFAULT, false, applyCc);
  }
  function ccButtonsPanel() {
    var p = scrollPanel('Quick settings buttons'), L;
    function draw(focusKey) {
      p.list.innerHTML = '';
      var shown = visibleCcButtons(), apps = cfg.ccApps || [];
      var put = function (key, r) { r.dataset.k = key; p.list.appendChild(r); if (key === focusKey) A.setFocus(r); };
      A.CC_BUTTONS.forEach(function (b) {
        put(b[0], row(A.ccName(b[0]), shown.indexOf(b[0]) >= 0 ? 'On' : 'Off', function () {
          var s = shown.slice(), i = s.indexOf(b[0]);
          if (i >= 0) s.splice(i, 1); else s.push(b[0]);
          saveCcVisibility({ ccShown: s }); applyCc(); draw(b[0]);
        }));
      });
      apps.forEach(function (id) {
        put('app:' + id, row(A.titleOf(id) + ' (app)', 'Remove', function () {
          save({ ccApps: apps.filter(function (x) { return x !== id; }) }); applyCc(); draw('add');
        }));
      });
      put('add', row('+ Add an app shortcut', '›', function () { appPicker(function () { draw('add'); }); }));
      if (!focusKey) A.setFocus(p.list.querySelector('.f'));
    }
    L = A.pushLayer({ el: p.box });
    draw();
  }
  function appPicker(after) {
    var p = scrollPanel('Add an app to quick settings'), L, apps = cfg.ccApps || [];
    S.all.forEach(function (a) {
      var has = apps.indexOf(a.id) >= 0;
      p.list.appendChild(row(a.title, has ? 'Added ✓' : '', function () {
        if (!has) { save({ ccApps: apps.concat([a.id]) }); applyCc(); A.toast(a.title + ' added to quick settings'); }
        A.popLayer(L); if (after) after();
      }));
    });
    L = A.pushLayer({ el: p.box });
  }

  function launcherUpdate() {
    var p = listPanel('Update Aurora'), L, timer;
    var state = el('p', 'help', 'Checking update access…'); p.box.appendChild(state);
    function request(action) {
      state.textContent = action === 'check' ? 'Checking GitHub…' : 'Downloading update…';
      return A.api('/update', { action: action, localKey: window.auroraLocalKey }, 30000).then(draw,
        function () { state.textContent = 'Update failed. Check GitHub access and try again.'; });
    }
    function draw(result) {
      if (!p.box.isConnected) return;
      p.list.textContent = '';
      if (!result.configured) {
        state.textContent = 'GitHub update access needs to be connected for this TV.';
      } else if (result.phase === 'downloading' || result.phase === 'installing') {
        state.textContent = result.phase === 'installing' ? 'Installing Aurora. The launcher will restart.' : 'Downloading and verifying the update…';
        timer = setTimeout(read, 1500);
      } else {
        state.textContent = result.phase === 'error' ? result.error :
          result.available ? 'Aurora ' + result.latest + ' is available.' :
          result.latest ? 'Aurora is up to date.' : 'Installed version ' + result.current;
        p.list.appendChild(row('Check for updates', '›', function () { request('check'); }));
        if (result.available) p.list.appendChild(row('Install and restart Aurora', result.latest, function () { request('install'); }));
      }
      if (A.topLayer() === L && (!S.focus || !S.focus.isConnected)) A.setFocus(p.list.querySelector('.f'));
    }
    function read() { A.api('/update').then(draw, function () {
      if (p.box.isConnected) { state.textContent = 'Waiting for the updated launcher…'; timer = setTimeout(read, 1500); }
    }); }
    L = A.pushLayer({ el: p.box, onClose: function () { clearTimeout(timer); } });
    read();
  }


  /* ------------------------------------------------------------ weather location */
  // Type a city; Open-Meteo's place search (the same free service the weather comes from) gives its position. Kept in the
  // backend's settings.json, so a deploy does not put the old place back.
  function askWeatherPlace(after) {
    askText('Weather location: city', '', function (name) {
      A.toast('Looking for ' + name + '…');
      fetch('https://geocoding-api.open-meteo.com/v1/search?count=1&language=en&format=json&name=' + encodeURIComponent(name))
        .then(function (r) { return r.json(); })
        .then(function (j) {
          var p = j && j.results && j.results[0];
          if (!p) return A.toast('No place called ' + name);
          var w = { city: p.name, lat: Math.round(p.latitude * 10000) / 10000, lon: Math.round(p.longitude * 10000) / 10000 };
          A.setWeatherPlace(w); save({ weather: w });
          A.toast('Weather: ' + p.name + (p.country ? ', ' + p.country : ''));
          if (after) after();
        }).catch(function () { A.toast('Could not look up the place (no internet?)'); });
    }, 28);
  }


  /* 2.5.3: a report for fixing bugs (aurorad /report, tv/report.js). The repository is public, so the report is cleaned on the
     TV before it leaves. Without a GitHub token on the TV it is kept there and filed from the PC (deploy.ps1). */
  function sendReport() {
    confirmBox('Send a report to GitHub?', 'Send', function () {
      A.toast('Preparing the report…');
      A.api('/report', { kind: 'report' }, 40000).then(function (r) {
        A.toast(r.sent ? 'Report sent to GitHub' + (r.number ? ' (issue #' + r.number + ')' : '') :
          'Report kept on the TV; it goes to GitHub with the next deploy from the PC');
      }).catch(function () { A.toast('Could not make the report'); });
    }, 'The repository is public. The report holds Aurora\'s version, the TV\'s memory, the app in front and the recent ' +
      'log, with addresses, titles and keys removed. A restart after a kernel fault sends one by itself.');
  }
  // 2.5.3: every open app is closed first (nothing is left running in standby), then the TV turns off (aurorad /power-off).
  function turnOffTv() {
    confirmBox('Turn the TV off now?', 'Turn off', function () {
      A.api('/power-off', {}).then(function () { A.toast('Closing the apps and turning the TV off…'); }).catch(A.needBackend);
    }, 'Every open app is closed first (the browser, the PC player, streaming apps), so nothing is left running.');
  }
  function settingChoices(label, values, selected, change, hold, help) {
    var p = listPanel(label), L;
    function close() { A.popLayer(L); }
    Object.keys(values).forEach(function (id) {
      var r = row(values[id], id === selected ? '✓' : '', function () { close(); change(id); },
        hold ? function () { hold(id, close); } : undefined);
      if (id === selected) r.classList.add('current');
      p.list.appendChild(r);
    });
    if (help) p.box.appendChild(el('p', 'help', help));
    L = A.pushLayer({ el: p.box, first: '.current' });
  }
  function resetOption(label, run) {
    confirmBox('Reset ' + label + ' to defaults?', 'Reset', run);
  }
  // The second clock's place: Off or one of main.js's CLOCK_ZONES, shown with the time there now.
  function zoneName(id) {
    var zone = (A.CLOCK_ZONES || []).filter(function (z) { return z[0] === id; })[0];
    return zone ? zone[1] : 'Off';
  }
  function zoneChoices(title, key, after) {
    var p = scrollPanel(title), L;
    var choices = [['', 'Off']].concat((A.CLOCK_ZONES || []).map(function (z) { return [z[0], z[1]]; }));
    choices.forEach(function (choice) {
      var current = (cfg[key] || '') === choice[0];
      var item = row(choice[1], current ? '✓' : '', function () {
        var change = {}; change[key] = choice[0];
        save(change); A.paintClock();
        A.popLayer(L);
        if (after) after();
      });
      if (current) item.classList.add('current');
      p.list.appendChild(item);
    });
    L = A.pushLayer({ el: p.box, first: '.current' });
  }

  function resetAppearance(id, done) {
    if (id === 'mylook') return confirmBox('Restore the Default theme’s saved appearance?', 'Restore', function () { chooseMyLook(done); });
    resetOption(OVERALL_THEMES[id] + ' appearance', function () {
      save({ overallTheme: id, theme: DEFAULTS.theme, inputPickerTheme: DEFAULTS.inputPickerTheme,
        inputPickerSize: DEFAULTS.inputPickerSize });
      applyTheme(cfg.theme);
      rememberInProfile();
      done();
    });
  }

  function wallpaperRotation() {
    var p = listPanel('Wallpaper rotation'), layer, config = S.walls.rotation, writes = Promise.resolve();
    var times = { 1: '1 minute', 5: '5 minutes', 15: '15 minutes', 30: '30 minutes', 60: '1 hour',
      180: '3 hours', 360: '6 hours', 720: '12 hours', 1440: '1 day' };
    var categories = { all: 'All', nature: 'Nature', animals: 'Animals', city: 'City', others: 'Others', favorites: 'Favorites' };
    function update(key, value) {
      var rotation = Object.assign({}, config);
      rotation[key] = value;
      config = rotation; draw(key);
      writes = writes.then(function () { return A.wallpaperEdit({ action: 'rotation', rotation: rotation }); }).then(function (data) {
        if (config === rotation) config = data.rotation;
      }, function () {
        if (config === rotation) {
          config = S.walls.rotation;
          if (A.topLayer() === layer) draw(key);
        }
        A.needBackend();
      });
    }
    function draw(focus) {
      p.list.textContent = '';
      if (!config) { p.list.appendChild(el('p', 'help', 'Loading wallpaper rotation…')); return; }
      var options = [
        ['enabled', 'Rotate wallpapers', config.enabled ? 'On' : 'Off', function () { update('enabled', !config.enabled); }],
        ['minutes', 'Change every', times[config.minutes], function () {
          settingChoices('Change every', times, String(config.minutes), function (id) { update('minutes', Number(id)); });
        }],
        ['category', 'Wallpaper category', categories[config.category], function () {
          settingChoices('Wallpaper category', categories, config.category, function (id) { update('category', id); });
        }],
        ['random', 'Random order', config.random ? 'On' : 'Off', function () { update('random', !config.random); }]
      ];
      options.forEach(function (option) {
        var item = row(option[1], option[2], option[3]); p.list.appendChild(item);
        if (focus === option[0]) A.setFocus(item);
      });
    }
    draw();
    layer = A.pushLayer({ el: p.box });
    if (!config) A.api('/wallpapers').then(function (data) {
      if (A.topLayer() !== layer) return;
      config = data.rotation;
      if (config) draw('enabled');
      else p.list.textContent = 'Wallpaper rotation needs the Aurora backend.';
    }).catch(function () { p.list.textContent = 'Could not load wallpaper rotation.'; });
  }

  var settingsScreen = function (television, route) {
    television = television === true;
    var heading = television ? 'TV settings' : 'Aurora settings';
    var orderKey = television ? 'tvSettingsOrder' : 'settingsOrder';
    var fromQuickSettings = S.cc;
    A.closeCC(true);
    if (A.loadOverlayApps) A.loadOverlayApps();
    var box = el('div', 'full settings settingsIndex'), L;
    var card = el('section', 'settingsCard'), list = el('div', 'rows');
    card.appendChild(el('h2', '', heading)); card.appendChild(list); box.appendChild(card);
    // A boolean marks a switch. A choice can also have the text Off.
    var onOff = Boolean;
    var tmdb = 'Checking…', mediaRow;
    // The installer reads the package manifest. Older installs can ask the local updater.
    var version = window.auroraVersion, versionRow;
    if (!television && !version) A.api('/update').then(function (result) {
      version = result.current || 'Unavailable';
    }, function () { version = 'Unavailable'; }).then(function () {
      if (versionRow && versionRow.isConnected) versionRow.textContent = version;
    });
    var YOUTUBE_THUMBS = { tiny: 'Very small', small: 'Small', normal: 'Normal', large: 'Large' };
    var labels = { appearance: 'Appearance', home: 'Home & header', quick: 'Quick Settings', inputs: 'Inputs', remote: 'Remote buttons',
      streaming: 'TV & streaming', pc: 'PC', apps: 'Apps', screensaver: 'Screensaver',
      profiles: 'Profiles', privacy: 'Privacy', system: 'System' };
    var ico = { appearance: 'image', home: 'home', quick: 'sliders', inputs: 'input', remote: 'remote', streaming: 'play', pc: 'plex',
      apps: 'apps', screensaver: 'spark', profiles: 'user', privacy: 'dnd', system: 'settings' };
    var pages = {
      appearance: function (draw) { return [
        ['Overall theme', cfg.overallTheme === 'mylook' ? 'Default' : OVERALL_THEMES[cfg.overallTheme], function () {
          var choices = cfg.mylookBase ? Object.assign({}, OVERALL_THEMES, { mylook: 'Default' }) : OVERALL_THEMES;
          settingChoices('Overall theme', choices, cfg.overallTheme, function (id) {
            if (id === 'mylook') return chooseMyLook(function () { draw('Overall theme'); });
            save({ overallTheme: id }); applyTheme(cfg.theme); draw('Overall theme');
          }, function (id, close) {
            if (id === 'mylook') {
              settingChoices('Copy a style to Default', OVERALL_THEMES, cfg.mylookBase, function (source) {
                chooseMyLook(function () { close(); draw('Overall theme'); }, source);
              });
              return;
            }
            resetAppearance(id, function () { close(); draw('Overall theme'); });
          }, cfg.mylookBase ? 'Hold OK on Default to copy a theme style.' : 'Hold OK on a theme to restore its default appearance.');
        }, function () { resetAppearance(DEFAULTS.overallTheme, function () { draw('Overall theme'); }); }],
        hasScarlet() && ['Blue Crimson', '›', crimsonPanel],
        ['Liquid Glass tint', GLASS_TINTS[cfg.glassTint] || 'None', function () {
          settingChoices('Liquid Glass tint', GLASS_TINTS, GLASS_TINTS[cfg.glassTint] ? cfg.glassTint : 'none', function (id) {
            save({ glassTint: id }); applyTint(); draw('Liquid Glass tint');
          }, null, 'Classic is the glass as it was before the tints. None gives the dock the same tint as Quick Settings; a colour tints every glass surface.');
        }, function () { resetOption('Liquid Glass tint', function () { save({ glassTint: 'none', glassTintStrength: 'medium' }); applyTint(); draw('Liquid Glass tint'); }); }],
        GLASS_TINTS[cfg.glassTint] && ['none', 'classic'].indexOf(cfg.glassTint) < 0 ? ['Tint strength', TINT_STRENGTHS[cfg.glassTintStrength] || 'Medium', function () {
          settingChoices('Tint strength', TINT_STRENGTHS, TINT_STRENGTHS[cfg.glassTintStrength] ? cfg.glassTintStrength : 'medium', function (id) {
            save({ glassTintStrength: id }); applyTint(); draw('Tint strength');
          });
        }] : null,
        ['Glass transparency', GLASS_CLEAR[cfg.glassClear] || '10%', function () {
          settingChoices('Glass transparency', GLASS_CLEAR, GLASS_CLEAR[cfg.glassClear] ? cfg.glassClear : '10', function (id) {
            save({ glassClear: id }); applyTint(); draw('Glass transparency');
          }, null, 'How much of the glass surfaces\u2019 tint is taken away: more of the frosted wallpaper (or the picture, over HDMI) shows through. Off is the look before 2.6.5.');
        }, function () { resetOption('Glass transparency', function () { save({ glassClear: '10' }); applyTint(); draw('Glass transparency'); }); }],
        ['Screen glass', SCREEN_GLASS[cfg.screenGlass] || '30%', function () {
          settingChoices('Screen glass', SCREEN_GLASS, SCREEN_GLASS[cfg.screenGlass] ? cfg.screenGlass : '30', function (id) {
            save({ screenGlass: id }); applyTint(); draw('Screen glass');
          }, null, 'Quick Settings and the input picker blur a snapshot of the screen behind them. Choose how much shows through. 30% matches the original input picker. Off skips the snapshot.');
        }, function () { resetOption('Screen glass', function () { save({ screenGlass: '30' }); applyTint(); draw('Screen glass'); }); }],
        // Scarlet's native panel instead of the web overlay; the web overlay stays as the fallback.
        cfg.scarletKit !== false && ['Fast panels over HDMI and apps', onOff(cfg.nativePanels !== false), function () {
          save({ nativePanels: cfg.nativePanels === false });
        }],
        ['Settings pages', SETTINGS_DESIGNS[design()], function () {
          settingChoices('Settings pages', SETTINGS_DESIGNS, design(), function (id) {
            if (id === design()) return;
            save({ settingsDesign: id }); reopenCategory('appearance', 'Settings pages');
          }, null, 'How each Launcher settings page looks. Classic is the look from before 2.5.5. The main Launcher settings list stays the same in all of them.');
        }],
        ['Restore default appearance', '›', function () {
          resetAppearance(cfg.overallTheme, function () { draw('Restore default appearance'); });
        }],
        overallBase() !== 'glass' ? ['Home layout', THEMES[cfg.theme], function () {
          settingChoices('Home layout', THEMES, cfg.theme, function (id) { setTheme(id); draw('Home layout'); });
        }, function () { resetOption('Home layout', function () { setTheme(DEFAULTS.theme); draw('Home layout'); }); }] : null,
        ['Weather location', (A.weatherPlace() || {}).city || '', function () {
          askWeatherPlace(function () { draw('Weather location'); });
        }]
      ]; },
      home: function (draw) { return [
        ['Header tabs', '›', headerPanel],
        ['Second clock', zoneName(cfg.clockZone), function () {
          zoneChoices('Second clock', 'clockZone', function () { draw('Second clock'); });
        }],
        ['Temperature beside the clock', onOff(cfg.clockTemp), function () { save({ clockTemp: !cfg.clockTemp }); A.paintClock(); }],
        ['HDMI shortcuts', cfg.hdmiStyle === 'glass' ? 'Liquid Glass' : 'Dark', function () {
          settingChoices('HDMI shortcuts', { dark: 'Dark', glass: 'Liquid Glass' }, cfg.hdmiStyle === 'glass' ? 'glass' : 'dark', function (id) {
            save({ hdmiStyle: id }); applyTint(); draw('HDMI shortcuts');
          });
        }],
        ['“hello” greeting at start', onOff(cfg.intro), function () { save({ intro: !cfg.intro }); }]
      ]; },
      quick: function (draw) { return [
        ['Second clock in Quick Settings', zoneName(cfg.ccClockZone), function () {
          zoneChoices('Second clock in Quick Settings', 'ccClockZone', function () { draw('Second clock in Quick Settings'); });
        }],
        ['Temperature in Quick Settings', onOff(cfg.ccTemp !== false), function () { save({ ccTemp: cfg.ccTemp === false }); A.paintClock(); }],
        ['Quick settings buttons', '›', ccButtonsPanel],
        ['Large quick settings shortcuts', '›', largeShortcutsPanel],
        ['Notification banners', onOff(cfg.notifications), function () { save({ notifications: !cfg.notifications }); }],
        ['Do Not Disturb', onOff(cfg.dnd), function () { setDnd(!cfg.dnd, true); }],
        ['Menu brightness', A.uiLight() + '%', function () {
          settingChoices('Menu brightness', { 100: '100%', 50: '50%', 30: '30%' }, String(A.uiLight()), function (id) {
            save({ uiLight: Number(id) }); A.applyDim(); draw('Menu brightness');
          }, null, 'The launchers, their panels and YouTube’s menus. The brightness bar changes the picture; this changes what it leaves bright.');
        }],
        ['Hold GREEN for menu brightness', onOff(cfg.greenHold !== false), function () { save({ greenHold: cfg.greenHold === false }); }]
      ]; },
      inputs: function (draw) { return [
        ['Input picker theme', PICKER_THEMES[cfg.inputPickerTheme], function () {
          settingChoices('Input picker theme', PICKER_THEMES, cfg.inputPickerTheme, function (id) {
            save({ inputPickerTheme: id }); draw('Input picker theme');
          });
        }, function () { resetOption('Input picker theme', function () {
          save({ inputPickerTheme: DEFAULTS.inputPickerTheme }); draw('Input picker theme');
        }); }],
        ['Liquid Glass picker size', PICKER_SIZES[cfg.inputPickerSize], function () {
          settingChoices('Liquid Glass picker size', PICKER_SIZES, cfg.inputPickerSize, function (id) {
            save({ inputPickerSize: id }); draw('Liquid Glass picker size');
          });
        }, function () { resetOption('Liquid Glass picker size', function () {
          save({ inputPickerSize: DEFAULTS.inputPickerSize }); draw('Liquid Glass picker size');
        }); }],
        ['Preview input picker', '›', function () { inputMenu(false); }],
        ['Manage picker inputs', '›', function () { inputMenu(true); }]
      ]; },
      streaming: function (draw) {
        return [
        catalogChoice(draw, 'tvTab', 'TV tab', 'ReWatched'),
        catalogChoice(draw, 'animeTab', 'Anime tab', 'ReAnime'),
        (cfg.scarletHome || (A.S.apps && A.S.apps['com.aurora.scarlet'])) && ['Native TV preview', onOff(cfg.scarletTvGrid), function () {
          save({ scarletTvGrid: !cfg.scarletTvGrid }); draw('Native TV preview');
        }],
        (cfg.scarletHome || (A.S.apps && A.S.apps['com.aurora.scarlet'])) && ['Native Anime preview', onOff(cfg.scarletAnimeGrid), function () {
          save({ scarletAnimeGrid: !cfg.scarletAnimeGrid }); draw('Native Anime preview');
        }],
        // Drawn by YouTube's own page (tv/youtube.js); the options YouTube opens with GREEN have the same choice.
        ['YouTube thumbnails', YOUTUBE_THUMBS[cfg.youtubeThumbs] || 'Normal', function () {
          settingChoices('YouTube thumbnails', YOUTUBE_THUMBS, YOUTUBE_THUMBS[cfg.youtubeThumbs] ? cfg.youtubeThumbs : 'normal', function (id) {
            save({ youtubeThumbs: id }); draw('YouTube thumbnails');
          }, null, 'How large the videos on YouTube’s pages are. Also inside YouTube: press GREEN, then Thumbnail size.');
        }],
        ['Search & Cinema Mode', tmdb, function () { A.toast('Save your TMDB key as tv/tmdb.key, then deploy'); }]
      ]; },
      pc: function (draw) {
        var themes = { aurora: 'Aurora Night', classic: 'Classic', native: 'Native Stage',
          cinema: 'Home Theater', fusion: 'Cinema Mix', showcase: 'Showcase' };
        var modes = { native: 'PC player', previous: (themes[cfg.pcTheme] || themes.classic) + ' (previous)' };
        return [
          ['PC appearance', modes[cfg.pcAppearance] || modes.native, function () {
            settingChoices('PC appearance', modes, cfg.pcAppearance, function (mode) {
              save({ pcAppearance: mode }); draw('PC appearance');
            });
          }],
          ['PC player settings', '›', function () { A.openPcSettings(); }],
          ['Open PC player', '›', function () { A.openNativePlex(); }]
        ];
      },
      apps: function () { return [['Hidden apps', (cfg.hiddenLauncherApps || []).length || '›', hiddenAppsPanel]]; },
      screensaver: function (draw) { return [
        ['Screensaver starts after', ssLabel(ssSeconds()), function () { ssTimePanel(function () { draw('Screensaver starts after'); }); }],
        ['After a title is paused', pausedLabel(pausedSeconds()), function () { pausedTimePanel(function () { draw('After a title is paused'); }); }],
        ['Fireworks', '›', function () { if (hooks.screensaverPanel) hooks.screensaverPanel(); }]
      ]; },
      profiles: function () { return [
        ['Profiles', onOff(!cfg.profilesOff), function () { save({ profilesOff: !cfg.profilesOff }); applyProfiles(); }],
        cfg.profilesOff ? null : ['Profile', activeProfile().name, profilePanel]
      ]; },
      privacy: function () { return [['Privacy & ads', '›', function () {
        hooks.privacy();
      }]]; },
      /* Remote buttons (2.5.3, aurorad /remote, tv/remote.js): Aurora's button preset, all at once or one button at a
         time; each row says which button it is and what Aurora makes it do. Off gives the button back to the TV. */
      remote: function (draw) {
        if (!remoteState) {
          A.api('/remote').then(function (r) { remoteState = r; draw(); }, function () { remoteState = { error: true, buttons: [] }; draw(); });
          return [['Reading the remote buttons…', '', function () {}]];
        }
        if (remoteState.error || !remoteState.available) return [['Remote buttons need the Aurora backend and its button preset', '', function () {
          remoteState = null; draw();
        }]];
        function change(body, label) {
          A.api('/remote', body).then(function (r) { remoteState = r; draw(label); }, function () { A.toast('Could not change the remote buttons'); });
        }
        var all = remoteState.on === remoteState.total ? 'All on' : remoteState.on ? remoteState.on + ' of ' + remoteState.total + ' on' : 'All off';
        return [['All remote buttons', all, function () { change({ all: remoteState.on < remoteState.total }, 'All remote buttons'); }]]
          .concat(remoteState.buttons.map(function (b) {
            var label = b.button + ': ' + b.does;
            return [label, onOff(b.on), function () { change({ code: b.code, on: !b.on }, label); }, undefined, 'rowWrap'];
          }));
      },
      system: function (draw) { return [
        ['Start on Aurora at power-on', onOff(cfg.startOnLauncher !== false), function () {
          save({ startOnLauncher: cfg.startOnLauncher === false });
        }],
        // Swap Home between Aurora and Scarlet. The backend installs Scarlet from its kit the first time, makes it Home and opens it.
        hasScarlet() && ['Home launcher', swapping ? 'Switching…' : cfg.scarletHome ? 'Scarlet' : 'Aurora', function () {
          if (swapping) return A.toast('Switching…');
          var on = !cfg.scarletHome;
          swapping = true;
          A.toast(on ? 'Switching to Scarlet…' : 'Switching to Aurora…');
          draw('Home launcher');
          A.api('/scarlet/home', { on: on }, 200000).then(function (r) {
            cfg.scarletHome = !!(r && r.scarletHome);
          }).catch(function (e) {
            A.toast(e && e.status === 409 ? 'Scarlet could not be installed or opened. Aurora stays Home' : 'Could not switch the Home launcher');
          }).then(function () { swapping = false; draw('Home launcher'); });
        }],
        // Off: the TV settings button opens LG's own screens again.
        ['Native TV settings', onOff(cfg.nativeTvSettings !== false), function () {
          save({ nativeTvSettings: cfg.nativeTvSettings === false });
        }],
        ['TV settings', '›', function () {
          if (cfg.nativeTvSettings === false) return A.launchFirst(['com.palm.app.settings'], 'Settings');
          settingsScreen(true);
        }],
        ['Update launcher', '›', launcherUpdate],
        ['Send a report to GitHub', '›', sendReport],
        ['Aurora version', version || 'Checking…', function () { A.toast('Aurora ' + (version || 'Checking…')); }]
      ]; }
    };
    /* The TV's own settings (aurorad /tv-settings, tv/tv-settings.js): the pages, values and choices come from the TV. */
    var tvState = null, tvAsked = false;
    function tvRows(id, draw) {
      if (!tvAsked) {
        tvAsked = true;
        A.api('/tv-settings', undefined, 12000).then(function (r) { tvState = r; draw(); }, function () { tvState = { pages: [], failed: true }; draw(); });
      }
      if (!tvState) return [['Reading the TV’s settings…', '', function () {}]];
      if (tvState.failed) return [['The TV did not answer. Try again', '›', function () { tvState = null; tvAsked = false; draw(); }]];
      var page = tvState.pages.filter(function (p) { return p.id === id; })[0];
      return (page ? page.items : []).map(function (item) {
        META[item.title] = [labels[id], item.off ? 'Not available with this picture or sound output.' : item.about, ico[id]];
        if (item.kind === 'switch') return [item.title, onOff(item.value), function () { setTv(item, !item.value, draw); }];
        return [item.title, item.label, function () { if (item.kind === 'range') tvBar(item, draw); else tvChoices(item, draw); }];
      });
    }
    function setTv(item, value, draw) {
      if (item.off) { A.toast('Not available with this picture or sound output'); return draw(item.title); }
      return A.api('/tv-settings', { id: item.id, value: value }, 12000).then(function (r) {
        Object.assign(item, r.item); tvState.changed = 1;
        if (r.taken === false) A.toast('The TV kept its own value');
        // Another picture mode or sound output has values of its own.
        if (/pictureMode|soundOutput$/.test(item.id)) { tvState = null; tvAsked = false; }
        draw(item.title);
      }, function () { A.toast('The TV did not take the change'); draw(item.title); });
    }
    function tvChoices(item, draw) {
      var values = {}; item.choices.forEach(function (c) { values[c[0]] = c[1]; });
      settingChoices(item.title, values, item.value, function (id) { setTv(item, id, draw); }, null, item.about);
    }
    function tvBar(item, draw) {
      var p = scrollPanel(item.title), value = item.value, sent = value, timer, L;
      var bar = el('div', 'slider f'), track = el('div', 'track'), fill = el('div', 'fill'), text = el('div', 'val');
      track.appendChild(fill); bar.appendChild(track); bar.appendChild(text); p.list.appendChild(bar);
      p.box.appendChild(el('p', 'help', (item.about ? item.about + ' ' : '') + '◀ ▶ change it, BACK is done.'));
      function paint() { fill.style.width = (value - item.min) / (item.max - item.min) * 100 + '%'; text.textContent = value; }
      function push() { clearTimeout(timer); if (value === sent) return; sent = value; setTv(item, value, function () {}); }
      function move(to) { value = Math.max(item.min, Math.min(item.max, Math.round(to))); paint(); clearTimeout(timer); timer = setTimeout(push, 180); }
      bar.addEventListener('click', function (e) { var r = track.getBoundingClientRect(); move(item.min + (e.clientX - r.left) / r.width * (item.max - item.min)); });
      paint();
      L = A.pushLayer({ el: p.box, first: '.slider', onKey: function (dir) {
        if (dir === 'left' || dir === 'right') { move(value + (dir === 'left' ? -item.step : item.step)); return true; }
      }, onClose: function () {
        clearTimeout(timer);
        item.value = value; item.label = String(value);
        if (value !== sent) { sent = value; setTv(item, value, draw); }
        draw(item.title);
      } });
    }
    function undoTv(draw) {
      confirmBox('Put back every TV setting changed here?', 'Put back', function () {
        A.api('/tv-settings', { undo: true }, 60000).then(function (r) {
          A.toast(r.ok ? 'The TV’s settings are as before' : r.left + ' could not be put back'); tvState = null; tvAsked = false; draw();
        }, function () { A.toast('The TV did not answer'); });
      });
    }
    if (television) {
      labels = { picture: 'Picture', motion: 'Clarity & motion', sound: 'Sound', network: 'Network', sources: 'Inputs', gaming: 'HDMI & gaming',
        general: 'Screen & power', pointer: 'Pointer & remote', access: 'Accessibility', privacy: 'Privacy' };
      ico = { picture: 'image', motion: 'spark', sound: 'volume', network: 'wifi', sources: 'input', gaming: 'game',
        general: 'screenOff', pointer: 'remote', access: 'user', privacy: 'dnd' };
      function lg(label, app) {
        return [label, '›', function () {
          A.launchFirst(app ? [app, 'com.palm.app.settings'] : ['com.palm.app.settings'], label);
        }];
      }
      pages = {
        picture: function (draw) { return [['Picture presets', '›', function () { hooks.picturePanel(); }]]
          .concat(tvRows('picture', draw), [lg('LG picture settings', 'com.webos.app.picturesettings')]); },
        motion: function (draw) { return tvRows('motion', draw); },
        sound: function (draw) { return tvRows('sound', draw).concat([lg('LG sound settings', 'com.webos.app.soundsettings')]); },
        gaming: function (draw) { return tvRows('gaming', draw); },
        pointer: function (draw) { return tvRows('pointer', draw); },
        access: function (draw) { return tvRows('access', draw); },
        network: function () { return [['Wi-Fi', '›', function () { hooks.wifi(); }], lg('All LG settings')]; },
        sources: function () { return [['Inputs', '›', function () { inputMenu(false); }],
          ['Manage inputs', '›', function () { inputMenu(true); }]]; },
        general: function (draw) { return tvRows('general', draw).concat([['Screensaver', '›', function () { hooks.screensaverPanel(); }],
          tvState && tvState.changed ? ['Undo all TV changes', '›', function () { undoTv(draw); }] : null, lg('All LG settings')]).filter(Boolean); },
        privacy: function () { return [['Privacy controls', '›', function () { hooks.privacy(); }], lg('All LG settings')]; }
      };
    }
    var remoteState = null;
    /* Remote buttons (2.5.4; drawn after the owner's own remote in 2.5.5): a picture of the remote instead of a list.
       Point at a button, or move to it with the arrows, to read what it does now and what Aurora's preset makes it do; OK
       (or a click) changes it: an Aurora action, nothing, or the TV's own. Power, the numbers, volume, mute, the
       wheel and NETFLIX stay the TV's (drawn dimmed). The layout follows the owner's photo of the remote (2026-12-12):
       power, 1-9, LIST / 0 (QUICK ACCESS) / AD/SAP, the volume and channel rockers with mute and the microphone between
       them, Home and Input, the wheel, BACK and Settings, the four colour keys, then NETFLIX / Apps, Disney+ / VIVO go,
       LG Channels / alexa and the NFC mark; on a 260 x 880 drawing. The codes are what each button sent in the button
       check of 2026-12-12: LIST 362, AD/SAP 994, Apps 1038, VIVO go 1083. [code, face, x, y, width, height, classes, name] */
    var REMOTE_KEYS = [
      ['power', 'svg:power', 94, 54, 44, 44, 'round fixedKey powerKey', 'Power'],
      ['num1', '1', 54, 105, 42, 42, 'round fixedKey digitKey', 'Number 1'], ['num2', '2', 130, 105, 42, 42, 'round fixedKey digitKey', 'Number 2'],
      ['num3', '3', 206, 105, 42, 42, 'round fixedKey digitKey', 'Number 3'], ['num4', '4', 54, 155, 42, 42, 'round fixedKey digitKey', 'Number 4'],
      ['num5', '5', 130, 155, 42, 42, 'round fixedKey digitKey', 'Number 5'], ['num6', '6', 206, 155, 42, 42, 'round fixedKey digitKey', 'Number 6'],
      ['num7', '7', 54, 205, 42, 42, 'round fixedKey digitKey', 'Number 7'], ['num8', '8', 130, 205, 42, 42, 'round fixedKey digitKey', 'Number 8'],
      ['num9', '9', 206, 205, 42, 42, 'round fixedKey digitKey', 'Number 9'],
      ['362', 'svg:list', 54, 255, 42, 42, 'round'], ['num0', '0', 130, 255, 42, 42, 'round fixedKey digitKey', 'Number 0 (held: Quick Access)'],
      ['994', '•••', 206, 255, 42, 42, 'round'],
      ['volume', '+\n\n\n−', 54, 352, 46, 116, 'rocker fixedKey', 'Volume'],
      ['mute', 'svg:mute', 130, 336, 42, 42, 'round fixedKey', 'Mute'],
      ['402', 'svg:chUp', 206, 324, 46, 58, 'rockerTop', 'Channel ▲'], ['403', 'svg:chDown', 206, 381, 46, 58, 'rockerBottom', 'Channel ▼'],
      ['428', 'svg:mic', 130, 404, 42, 42, 'round'],
      ['773', 'svg:home', 54, 440, 44, 44, 'round homeKey'], ['241', 'svg:input', 206, 440, 44, 44, 'round'],
      ['wheel', '', 130, 532, 170, 170, 'wheel fixedKey', 'Wheel and arrows'],
      ['ok', '', 130, 532, 64, 64, 'round okKey fixedKey', 'OK (press the wheel)'],
      ['412', 'svg:back', 54, 625, 44, 44, 'round'], ['139', 'svg:settings', 206, 625, 44, 44, 'round'],
      ['398', '•', 50, 668, 44, 18, 'colour red'], ['399', '••', 104, 668, 44, 18, 'colour green'],
      ['400', '•••', 158, 668, 44, 18, 'colour yellow'], ['blue-hold', '••••', 212, 668, 44, 18, 'colour blue'],
      ['netflix', 'NETFLIX', 76, 708, 100, 32, 'appKey fixedKey netflixKey', 'NETFLIX'], ['1038', 'Apps', 184, 708, 100, 32, 'appKey'],
      ['1042', 'Disney+', 76, 746, 100, 32, 'appKey'], ['1083', 'VIVO go', 184, 746, 100, 32, 'appKey'],
      ['1043', 'LG Channels', 76, 784, 100, 32, 'appKey smallApp'], ['1086', 'alexa', 184, 784, 100, 32, 'appKey']
    ];
    // Printed on the remote, not buttons: the captions under the LIST row and the NFC mark. [text, x, y, classes]
    var REMOTE_PRINT = [['LIST', 54, 282, 'remoteCaption'], ['QUICK\nACCESS', 130, 286, 'remoteCaption'],
      ['AD/SAP', 206, 282, 'remoteCaption'], ['N', 130, 838, 'remoteNfc']];
    function remotePage() {
      var page = el('div', 'full settings settingsCategory remotePage'), card = el('section', 'settingsCard remoteCard');
      var wrap = el('div', 'remoteWrap'), body = el('div', 'remoteBody'), info = el('div', 'remoteInfo');
      var name = el('h3', 'remoteKeyName', 'Remote buttons'), now = el('p', 'remoteNow', 'Reading the remote buttons…');
      var preset = el('p', 'help remotePreset', ''), note = el('p', 'help remoteNote',
        'Point at a button, or move to it with the arrows. OK changes what it does.');
      var nodes = {}, layer, shown = null;
      card.appendChild(el('h2', '', 'Remote buttons'));
      info.appendChild(name); info.appendChild(now); info.appendChild(preset); info.appendChild(note);
      var allRow = row('All remote buttons', '', function () {
        if (!remoteState || !remoteState.available) return;
        change({ all: remoteState.on < remoteState.total });
      });
      allRow.classList.add('remoteAll');
      info.appendChild(allRow);
      wrap.appendChild(body); wrap.appendChild(info); card.appendChild(wrap); page.appendChild(card);
      function buttonOf(code) {
        return remoteState && remoteState.buttons ? remoteState.buttons.filter(function (b) { return b.code === code; })[0] : null;
      }
      function describe(key) {
        shown = key;
        var b = buttonOf(key[0]);
        name.textContent = b ? b.button : key[7] || key[0];
        if (!remoteState) return;
        if (remoteState.error || !remoteState.available) {
          now.textContent = 'Remote buttons need the Aurora backend and its button preset.'; preset.textContent = ''; return;
        }
        if (!b) {
          now.textContent = 'The TV\'s own. Aurora cannot change this button.';
          preset.textContent = '';
          return;
        }
        now.textContent = 'Now: ' + b.does;
        preset.textContent = 'Aurora\'s preset: ' + b.preset + (b.on === true ? ' (as now)' : '');
      }
      function paint() {
        REMOTE_KEYS.forEach(function (key) {
          var node = nodes[key[0]], b = buttonOf(key[0]);
          if (!node) return;
          node.classList.toggle('mapped', !!b && b.action !== 'tv');
          node.classList.toggle('changed', !!b && b.on === false);
        });
        var all = !remoteState || !remoteState.available ? '' : remoteState.on === remoteState.total ? 'All on' :
          remoteState.on ? remoteState.on + ' of ' + remoteState.total + ' as Aurora\'s preset' : 'All off';
        allRow.querySelector('.rValue').textContent = all;
        if (shown) describe(shown);
      }
      function change(body, focusCode) {
        A.api('/remote', body).then(function (r) {
          remoteState = r; paint();
          if (focusCode && nodes[focusCode] && A.topLayer() === layer) A.setFocus(nodes[focusCode]);
        }, function () { A.toast('Could not change the remote buttons'); });
      }
      function remap(key) {
        var b = buttonOf(key[0]);
        if (!b) { describe(key); now.textContent = 'The TV\'s own. Aurora cannot change this button.'; return; }
        var p = scrollPanel(b.button + ': what it does'), choiceLayer;
        b.choices.forEach(function (action) {
          var label = (remoteState.actions || {})[action] || action;
          if (action === b.presetAction) label += ' · Aurora\'s preset';
          var r = row(label, action === b.action ? '✓' : '', function () {
            A.popLayer(choiceLayer);
            if (action !== b.action) change({ code: b.code, action: action }, b.code);
          });
          if (action === b.action) r.classList.add('current');
          p.list.appendChild(r);
        });
        if (b.code === '773') p.box.appendChild(el('p', 'help', 'LG\'s own Home is blocked on this TV: with “The TV\'s own”, Home does nothing.'));
        if (b.code === '412') p.box.appendChild(el('p', 'help', 'BACK is Aurora\'s (held: Recently opened) or the TV\'s own.'));
        choiceLayer = A.pushLayer({ el: p.box, first: '.current' });
      }
      // The channel rocker's arrows are drawn (2.5.5): the ⌃ ⌄ characters are not in the TV's fonts and showed nothing.
      var KEY_ICONS = { chUp: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 15l6-6 6 6"/></svg>',
        chDown: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg>',
        mic: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/></svg>',
        back: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 7 4.5 11.5 9 16"/><path d="M5 11.5h9a5 5 0 0 1 0 10h-2"/></svg>',
        list: '<svg viewBox="0 0 30 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M3 7h9M3 12h9M3 17h9M17 18l4-12M23 12h5"/></svg>',
        power: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M12 3.5v8M7.2 6.6a7.5 7.5 0 1 0 9.6 0"/></svg>',
        mute: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5z"/><path d="M15.5 9.5l5 5M20.5 9.5l-5 5"/></svg>' };
      REMOTE_PRINT.forEach(function (print) {
        var mark = el('span', print[3], print[0]);
        mark.style.left = print[1] + 'px'; mark.style.top = print[2] + 'px';
        body.appendChild(mark);
      });
      REMOTE_KEYS.forEach(function (key) {
        var icon = /^svg:/.test(key[1]) ? key[1].slice(4) : '';
        var node = button('remoteKey ' + key[6], icon ? '' : key[1], function () { remap(key); });
        if (icon) node.innerHTML = KEY_ICONS[icon] || A.UI[icon] || '';
        node.style.left = (key[2] - key[4] / 2) + 'px'; node.style.top = (key[3] - key[5] / 2) + 'px';
        node.style.width = key[4] + 'px'; node.style.height = key[5] + 'px';
        node.dataset.key = key[0];
        node.onFocused = function () { describe(key); };
        node.addEventListener('mouseenter', function () { describe(key); });
        if (key[0] === 'wheel') node.classList.remove('f');    // the OK key in its middle is the one to point at
        nodes[key[0]] = node;
        body.appendChild(node);
      });
      layer = A.pushLayer({ el: page, instant: A.overlay, first: '[data-key="773"]' });
      A.api('/remote').then(function (r) { remoteState = r; paint(); }, function () {
        remoteState = { error: true, buttons: [] }; now.textContent = 'Remote buttons need the Aurora backend.';
      });
    }
    /* Settings pages (2.5.5, the owner's redesign of every Launcher settings page; the main list stays as it is). Four
       designs, chosen in Appearance > Settings pages:
       - Split view (the default): the category's icon, name and summary on the left; its settings on the right in
         named groups, each with a line that says what it does.
       - Tiles: one tile per setting (icon, name, what it does, its value).
       - Sidebar: every category down the left (moving onto one shows it on the right), its settings on the right.
       - Classic: the single list of 2.5.4 and before.
       In the new designs an On / Off setting is drawn as a switch. META: [group, what it does, icon] per setting. */
    var SETTINGS_DESIGNS = { split: 'Split view', tiles: 'Tiles', sidebar: 'Sidebar', classic: 'Classic' };
    function design() { return SETTINGS_DESIGNS[cfg.settingsDesign] ? cfg.settingsDesign : 'split'; }
    var SUMMARY = { picture: 'Picture mode, light, colour and contrast', motion: 'Detail, noise, movement and energy', sound: 'Where the sound comes from and how it sounds',
      network: 'Wi-Fi and connections', sources: 'Choose an input or change the list', gaming: 'HDMI signals, consoles and Game Optimizer',
      general: 'Start, standby and care of the screen', pointer: 'The Magic Remote’s pointer and keys', access: 'Reading aloud and easier menus', appearance: 'Theme, Liquid Glass, tint and the look of these pages', home: 'Header tabs, clocks and the HDMI shortcuts',
      quick: 'What Quick Settings shows', inputs: 'The HDMI picker the Input button opens', remote: 'What each button of the remote does',
      streaming: 'TV and Anime tabs, search and Cinema Mode', pc: 'The PC tab and the PC player', apps: 'Apps hidden from the launcher',
      screensaver: 'When the screensaver starts, and its fireworks', profiles: 'Profiles and who is watching',
      privacy: 'Ads, tracking and LG\'s own services', system: 'Start-up, updates, reports and the version' };
    var META = {
      'Overall theme': ['Look', 'The colours and layout of the whole launcher.', 'image'],
      'Home layout': ['Look', 'How Home is laid out.', 'home'],
      'Blue Crimson': ['Look', 'A theme and a layout of its own for every screen.', 'spark'],
      'Menu brightness': ['Quick Settings', 'The launchers and YouTube’s menus: 100, 50 or 30 %.', 'dim'],
      'Hold GREEN for menu brightness': ['Quick Settings', 'Each long press is one step: 30, 50, 100 %. Not while a title plays.', 'remote'],
      'Settings pages': ['Look', 'How these settings pages look.', 'sliders'],
      'Restore default appearance': ['Look', 'Puts the theme\'s own look back.', 'sync'],
      'Liquid Glass tint': ['Liquid Glass', 'A colour over every glass surface.', 'leaf'],
      'Glass transparency': ['Liquid Glass', 'How much the glass surfaces let through.', 'leaf'],
      'Screen glass': ['Liquid Glass', 'Over HDMI: a blurred picture of the screen behind Quick Settings and the picker.', 'picture'],
      'Tint strength': ['Liquid Glass', 'How strong the tint is.', 'sun'],
      'Weather location': ['Weather', 'The place the weather and temperature are for.', 'sun'],
      'Header tabs': ['Header', 'Which tabs the header shows.', 'apps'],
      'Second clock': ['Clock', 'A second time zone beside the clock.', 'recent'],
      'Temperature beside the clock': ['Clock', 'The outside temperature next to the time.', 'sun'],
      'HDMI shortcuts': ['Home', 'The look of the HDMI shortcuts above the dock.', 'input'],
      '“hello” greeting at start': ['Home', 'A greeting when the launcher starts.', 'user'],
      'Second clock in Quick Settings': ['Clock', 'A second time zone in Quick Settings.', 'recent'],
      'Temperature in Quick Settings': ['Clock', 'The temperature beside the Quick Settings clock.', 'sun'],
      'Quick settings buttons': ['Buttons', 'Which round buttons and app shortcuts show.', 'sliders'],
      'Large quick settings shortcuts': ['Buttons', 'Which large tiles show.', 'apps'],
      'Notification banners': ['Notices', 'Short banners, for example for a new wallpaper.', 'spark'],
      'Do Not Disturb': ['Notices', 'Holds every banner back.', 'moon'],
      'Dim menus': ['Brightness', 'Menus at half brightness, in YouTube too. Films and inputs stay as they are.', 'dim'],
      'Input picker theme': ['Look', 'The look of the HDMI picker.', 'input'],
      'Liquid Glass picker size': ['Look', 'How large the Liquid Glass picker is.', 'picture'],
      'Preview input picker': ['Inputs', 'Opens the picker as the Input button would.', 'play'],
      'Manage picker inputs': ['Inputs', 'Show, hide or rename each input.', 'sliders'],
      'TV tab': ['TV', 'Choose integrated ReWatched, its app or another TV source.', 'play'],
      'Anime tab': ['Anime', 'Choose integrated ReAnime or the installed app.', 'spark'],
      'YouTube thumbnails': ['YouTube', 'How large the videos on its pages are.', 'picture'],
      'Search & Cinema Mode': ['Search', 'Needs a TMDB key on the TV.', 'search'],
      'PC appearance': ['PC', 'The PC tab: the PC player itself, or Aurora\'s catalog.', 'plex'],
      'PC player settings': ['PC player', 'Quality, subtitles and languages of the PC player.', 'settings'],
      'Open PC player': ['PC player', 'Opens the PC player app.', 'play'],
      'Hidden apps': ['Apps', 'Apps hidden from the launcher; bring them back here.', 'apps'],
      'Screensaver starts after': ['Timing', 'Idle time before the screensaver starts.', 'recent'],
      'After a title is paused': ['Timing', 'How soon a paused film or show gets the screensaver.', 'recent'],
      'Fireworks': ['Look', 'Speed and number of the fireworks.', 'spark'],
      'Profiles': ['Profiles', 'A profile circle beside the clock.', 'user'],
      'Profile': ['Profiles', 'Who is watching now.', 'user'],
      'Privacy & ads': ['Privacy', 'Blocklists, and LG\'s ad and tracking settings.', 'dnd'],
      'Start on Aurora at power-on': ['Start-up', 'Aurora comes up when the TV turns on.', 'home'],
      'Home launcher': ['Start-up', 'What the Home button opens.', 'home'],
      'Native TV settings': ['TV', 'The TV\'s settings in the launcher\'s own look. Off brings LG\'s screens back.', 'settings'],
      'TV settings': ['TV', 'Picture, sound, inputs and everything else of the TV.', 'settings'],
      'Update launcher': ['Updates', 'Looks for a newer Aurora on GitHub.', 'sync'],
      'Send a report to GitHub': ['Updates', 'Files a bug report with the logs.', 'spark'],
      'Aurora version': ['Updates', 'The version that runs now.', 'aurora'],
      'Open the picture of the remote': ['Remote', 'Point at a button to see and change what it does.', 'remote'],
      'Restart the TV': ['Power', 'Starts the TV again.', 'sync'],
      'Turn off the TV': ['Power', 'Closes the open apps, then turns the TV off.', 'screenOff']
    };
    var openPage = null;                  // the category page on screen: { layer, id } (Settings pages reopens it)
    var rootLayer = null, switching = false;   // the settings screen's own layer: the index, or the root sidebar
    // Settings pages changed (2.5.5): the settings screen is built again in the new design, on the same setting. Sidebar
    // replaces the main menu as well, so the whole screen is closed (without its onClose) and opened again.
    function reopenCategory(id, focus) {
      switching = true;
      if (rootLayer) A.popLayer(rootLayer);
      else if (openPage && openPage.layer) A.popLayer(openPage.layer);
      switching = false;
      openRoot(id, focus);
    }
    function closeSettings() {
      if (switching) return;
      if (fromQuickSettings) A.openCC();
      else if (A.overlay) A.endOverlay();
    }
    // A row moved into view inside a page's own scroll box (split and sidebar pages scroll, tiles and classic fit).
    function keepInView(box, node) {
      if (!box || !box.contains(node)) return;
      var b = box.getBoundingClientRect(), r = node.getBoundingClientRect();
      // Room above and below for the focused row's shadow (2.6.5); the box scrolls smoothly (settings-ui.css).
      var top = r.top - b.top - 14, bottom = r.bottom - b.bottom + 30;
      if (top < 0) box.scrollTop += top; else if (bottom > 0) box.scrollTop += bottom;
    }
    function settingRow(item, look, catId, run, scroller) {
      var meta = META[item[0]] || [];
      var toggle = typeof item[1] === 'boolean';
      var r = row(item[0], toggle ? (item[1] ? 'On' : 'Off') : item[1], run, item[3]);
      if (item[4]) r.classList.add(item[4]);      // 'rowWrap': a label that may take two lines
      if (scroller) r.onFocused = function () { keepInView(scroller, r); };
      if (look === 'classic') return r;
      var label = r.querySelector('.rLabel'), text = el('span', 'rText');
      r.insertBefore(text, label); text.appendChild(label);
      if (meta[1]) text.appendChild(el('span', 'rDesc', meta[1]));
      if (look === 'tiles') {
        var icon = el('span', 'settingsIcon'); icon.innerHTML = A.UI[meta[2]] || A.UI[ico[catId]] || A.UI.sliders;
        r.insertBefore(icon, r.firstChild);
      }
      if (toggle) {
        var on = item[1];
        r.classList.add('isSwitch');
        r.classList.toggle('switchOn', on);
        r.setAttribute('role', 'switch');
        r.setAttribute('aria-checked', String(on));
        r.setAttribute('aria-label', item[0]);
        // Keep the track empty so layout-specific font sizes cannot reveal a second label.
        r.querySelector('.rValue').textContent = '';
      }
      else if (item[1] === '›') r.classList.add('isLink');
      return r;
    }
    // The settings of category `id` into `holder`, in design `look` (split view groups them under their names).
    function fillRows(id, holder, look, redraw, focus, layerOf, scroller) {
      holder.textContent = '';
      var groups = {}, focused = null;
      pages[id](redraw).filter(Boolean).forEach(function (item) {
        var r = settingRow(item, look, id, function () {
          // A switch slides first, then the page is drawn again with the new value (2.6.5).
          if (r.classList.contains('isSwitch')) {
            r.setAttribute('aria-checked', String(r.classList.toggle('switchOn')));
            item[2]();
            setTimeout(function () {
              if (A.topLayer() !== layerOf()) return;
              var at = S.focus && holder.contains(S.focus) ? S.focus.querySelector('.rLabel') : null;
              redraw(at ? at.textContent : null);
            }, 220);
            return;
          }
          item[2](); if (A.topLayer() === layerOf()) redraw(item[0]);
        }, scroller);
        if (item[0] === 'Search & Cinema Mode') mediaRow = r.querySelector('.rValue');
        if (item[0] === 'Aurora version') versionRow = r.querySelector('.rValue');
        var target = holder;
        if (look === 'split') {
          var name = (META[item[0]] || [])[0] || labels[id];
          if (!groups[name]) {
            var group = el('div', 'settingsGroup'), list = el('div', 'groupRows');
            group.appendChild(el('h4', 'settingsGroupName', name)); group.appendChild(list);
            holder.appendChild(group); groups[name] = list;
          }
          target = groups[name];
        }
        target.appendChild(r);
        if (focus === item[0]) focused = r;
      });
      if (focused && A.topLayer() === layerOf()) A.setFocus(focused);
      return focused;
    }
    var CREDITS = 'Movie and show data: TMDB. This product uses the TMDB API but is not endorsed or certified by TMDB. Where-to-watch data: JustWatch.';
    function category(id, focus) {
      if (id === 'remote') return remotePage();
      var look = design();
      if (look === 'sidebar') return sidebarPage(id, focus);
      var page = el('div', 'full settings settingsCategory settingsDesign-' + look), content = el('section', 'settingsCard');
      var rows = el('div', 'rows'), layer, scroller = null, side = null;
      if (look === 'split') {
        side = el('section', 'settingsCard settingsSplitSide');
        var hero = el('span', 'settingsHeroIcon'); hero.innerHTML = A.UI[ico[id]] || A.UI.sliders;
        side.appendChild(hero); side.appendChild(el('h2', '', labels[id])); side.appendChild(el('p', 'settingsSummary', SUMMARY[id] || ''));
        content.classList.add('settingsSplitMain');
        scroller = el('div', 'settingsScroll'); scroller.appendChild(rows); content.appendChild(scroller);
        page.appendChild(side); page.appendChild(content);
      } else {
        content.appendChild(el('h2', '', labels[id]));
        if (look === 'tiles') content.appendChild(el('p', 'settingsSummary', SUMMARY[id] || ''));
        content.appendChild(rows); page.appendChild(content);
      }
      if (id === 'streaming') (side || content).appendChild(el('p', 'settingsCredits', CREDITS));
      function draw(label) {
        if (layer && A.topLayer() !== layer) return;
        fillRows(id, rows, look, draw, label, function () { return layer; }, scroller);
      }
      draw();
      layer = A.pushLayer({ el: page, instant: A.overlay });
      openPage = { layer: layer, id: id };
      if (focus) draw(focus);
    }
    /* Sidebar design: the categories down the left in your own order, with Power last. Moving onto one shows its
       settings on the right (after a short pause, so running down the list stays quick); OK on it moves into them;
       ◀ from the settings goes back to the category. Remote buttons opens its picture of the remote on OK.
       2.5.5 (the owner): with Sidebar chosen, the main Launcher settings menu is this page too (root): it opens with the
       focus on the first category, hold OK on a category picks it up (▲ ▼ move it, OK puts it here, BACK cancels), and
       BACK closes the settings. */
    function sidebarPage(id, focus, root) {
      var page = el('div', 'full settings settingsCategory settingsDesign-sidebar' + (root ? ' settingsRoot' : '')), layer,
        current = '', timer = 0;
      var side = el('nav', 'settingsCard settingsSidebar'), main = el('section', 'settingsCard settingsSideMain');
      var title = el('h2', '', ''), summary = el('p', 'settingsSummary', ''), scroller = el('div', 'settingsScroll');
      var rows = el('div', 'rows'), credits = el('p', 'settingsCredits', CREDITS), items = {}, powerItem;
      var moving = null, movingFrom = null;
      // The pane's content fades in on a category change (2.6.5).
      var paneBody = el('div', 'settingsSideBody');
      scroller.appendChild(rows); [title, summary, scroller, credits].forEach(function (n) { paneBody.appendChild(n); }); main.appendChild(paneBody);
      side.appendChild(el('h3', 'settingsSideTitle', heading));
      page.appendChild(side); page.appendChild(main);
      function sideItem(cid, name, iconHtml, run, hold) {
        var item = button('row settingsSideItem', undefined, run, hold);
        var icon = el('span', 'settingsIcon'); icon.innerHTML = iconHtml;
        item.appendChild(icon); item.appendChild(el('span', 'rLabel', name));
        item.onFocused = function () {
          clearTimeout(timer);
          if (cid && cid !== current && !moving) timer = setTimeout(function () { if (A.topLayer() === layer && side.contains(S.focus)) show(cid, true); }, 160);
        };
        side.appendChild(item);
        return item;
      }
      function categoryItems() { return Array.prototype.filter.call(side.children, function (node) { return node.dataset.category; }); }
      function pickUp(item) {
        if (moving) return putDown();
        clearTimeout(timer);
        moving = item; movingFrom = categoryItems().map(function (node) { return node.dataset.category; });
        item.classList.add('moving');
        summary.textContent = '▲ ▼ move it · OK puts it here · BACK puts it back';
        A.setFocus(item);
      }
      function putDown(cancel) {
        if (!moving) return false;
        var item = moving; moving = null;
        if (cancel) movingFrom.forEach(function (cid) { side.insertBefore(items[cid], powerItem); });
        else save({ [orderKey]: categoryItems().map(function (node) { return node.dataset.category; }) });
        item.classList.remove('moving');
        summary.textContent = SUMMARY[current] || '';
        A.setFocus(item);
        return true;
      }
      function moveBy(step) {
        var list = categoryItems(), i = list.indexOf(moving), j = i + step;
        if (i < 0 || j < 0 || j >= list.length) return;
        side.insertBefore(moving, step > 0 ? list[j].nextSibling : list[j]);
        A.setFocus(moving);
      }
      order().forEach(function (cid) {
        var item = items[cid] = sideItem(cid, labels[cid], A.UI[ico[cid]] || A.UI.sliders, function () {
          if (moving) return putDown();
          clearTimeout(timer);
          if (cid === 'remote') return remotePage();
          if (cid !== current) show(cid, true);
          var first = rows.querySelector('.f'); if (first) A.setFocus(first);
        }, function () { pickUp(item); });
        item.dataset.category = cid;
      });
      // Power has its own pane too (2.6.5): Restart and Turn off on the right, like every category.
      powerItem = sideItem('power', 'Power', A.UI.screenOff, function () {
        if (moving) return putDown();
        clearTimeout(timer);
        if (current !== 'power') show('power', true);
        var first = rows.querySelector('.f'); if (first) A.setFocus(first);
      });
      function draw(label) {
        if (layer && A.topLayer() !== layer) return;
        if (current === 'power') {
          rows.textContent = '';
          [['Restart the TV', '›', restartTv], ['Turn off the TV', '›', turnOffTv]].forEach(function (item) {
            rows.appendChild(settingRow(item, 'sidebar', 'power', item[2], scroller));
          });
          return;
        }
        if (current === 'remote') {
          rows.textContent = '';
          rows.appendChild(settingRow(['Open the picture of the remote', '›', remotePage], 'sidebar', 'remote', remotePage, scroller));
          return;
        }
        fillRows(current, rows, 'sidebar', draw, label, function () { return layer; }, scroller);
      }
      function show(cid, animate) {
        current = cid;
        Object.keys(items).forEach(function (k) { items[k].classList.toggle('on', k === cid); });
        if (powerItem) powerItem.classList.toggle('on', cid === 'power');
        title.textContent = cid === 'power' ? 'Power' : labels[cid];
        summary.textContent = cid === 'power' ? 'Turn off closes the open apps first, so nothing is left running in standby.' : SUMMARY[cid] || '';
        credits.style.display = cid === 'streaming' ? '' : 'none';
        if (scroller.scrollTo) scroller.scrollTo({ top: 0, behavior: 'instant' }); else scroller.scrollTop = 0;
        draw();
        if (animate && paneBody.animate && !A.overlay) paneBody.animate([{ opacity: 0, transform: 'translate3d(0,10px,0)' }, { opacity: 1, transform: 'none' }],
          { duration: 180, easing: 'cubic-bezier(.2,.8,.2,1)' });
      }
      show(id);
      layer = A.pushLayer({ el: page, instant: A.overlay, first: root && !focus ? '.settingsSideItem.on' : '.settingsSideMain .f',
        onKey: function (direction) {
          if (moving) {
            if (direction === 'up' || direction === 'down') moveBy(direction === 'up' ? -1 : 1);
            return true;
          }
          // 2.6.5: each column is a straight list; ▲ ▼ never cross to the other column, ▶ from a category enters its
          // first setting (showing that category first if the pause had not shown it yet), ◀ goes back to the category.
          var inSide = side.contains(S.focus);
          if (direction === 'up' || direction === 'down') {
            var list = Array.prototype.filter.call((inSide ? side : main).querySelectorAll('.f'), function (n) { return n.offsetParent; });
            var next = list[list.indexOf(S.focus) + (direction === 'up' ? -1 : 1)];
            if (next) A.setFocus(next);
            return true;
          }
          if (direction === 'right' && inSide) {
            var cid = S.focus.dataset.category || (S.focus === powerItem ? 'power' : '');
            if (!cid || cid === 'remote' && !rows.querySelector('.f')) return true;
            clearTimeout(timer);
            if (cid !== current) show(cid, true);
            var first = rows.querySelector('.f'); if (first) A.setFocus(first);
            return true;
          }
          if (direction === 'left' && !inSide) {
            var back = current === 'power' ? powerItem : items[current];
            if (back) A.setFocus(back);
            return true;
          }
          return true;
        },
        onBack: function () { return putDown(true); },
        onClose: root ? closeSettings : undefined });
      openPage = { layer: layer, id: id };
      if (root) rootLayer = layer;
      if (focus) draw(focus);
      return layer;
    }
    function order() {
      var ids = Object.keys(labels), saved = (Array.isArray(cfg[orderKey]) ? cfg[orderKey] : []).filter(function (id) { return labels.hasOwnProperty(id); });
      return saved.concat(ids.filter(function (id) { return saved.indexOf(id) < 0; }));
    }
    /* Your own order of the categories (2.5.4, replaces "Reorder categories"): hold OK on a category (or hold the
       pointer on it) to pick it up, as in Quick Settings; ▲ ▼ or the pointer move it, OK or a click puts it down and
       saves the order, BACK puts it back where it was. */
    var moving = null, movingFrom = null;
    var indexHint = el('p', 'help settingsMoveHint', 'Hold OK on a category to move it.');
    function categoryRows() { return Array.prototype.filter.call(list.children, function (node) { return node.dataset.category; }); }
    function pickUp(r) {
      if (moving) return putDown();
      moving = r; movingFrom = categoryRows().map(function (node) { return node.dataset.category; });
      r.classList.add('moving'); r.querySelector('.rValue').textContent = '✥';
      indexHint.textContent = '◀ ▶ ▲ ▼ or the pointer move it · OK puts it here · BACK cancels';
      A.setFocus(r);
    }
    function putDown(cancel) {
      if (!moving) return false;
      var r = moving; moving = null;
      if (cancel) movingFrom.forEach(function (id) {
        var node = list.querySelector('[data-category="' + id + '"]');
        if (node) list.insertBefore(node, list.querySelector('.settingsPowerRow'));
      });
      else save({ [orderKey]: categoryRows().map(function (node) { return node.dataset.category; }) });
      r.classList.remove('moving'); r.querySelector('.rValue').textContent = '›';
      indexHint.textContent = 'Hold OK on a category to move it.';
      A.setFocus(r);
      return true;
    }
    // ◀ ▶ one place, ▲ ▼ one line of the grid (the index has two columns)
    function columns() {
      var rows = categoryRows(), top = rows.length ? rows[0].offsetTop : 0;
      return Math.max(1, rows.filter(function (node) { return node.offsetTop === top; }).length);
    }
    function moveBy(step) {
      var rows = categoryRows(), i = rows.indexOf(moving), j = i + step;
      if (i < 0 || j < 0 || j >= rows.length) return;
      list.insertBefore(moving, step > 0 ? rows[j].nextSibling : rows[j]);
      A.setFocus(moving);
      if (moving.scrollIntoView) moving.scrollIntoView({ block: 'nearest' });
    }
    list.addEventListener('mousemove', function (e) {
      if (!moving) return;
      var over = e.target.closest && e.target.closest('[data-category]');
      if (!over || over === moving) return;
      var rows = categoryRows();
      list.insertBefore(moving, rows.indexOf(over) > rows.indexOf(moving) ? over.nextSibling : over);
      A.setFocus(moving);
    });
    function powerPanel() {
      var p = listPanel('Power'), layer;
      p.list.appendChild(row('Restart the TV', '›', function () { A.popLayer(layer); restartTv(); }));
      p.list.appendChild(row('Turn off the TV', '›', function () { A.popLayer(layer); turnOffTv(); }));
      p.box.appendChild(el('p', 'help', 'Turn off closes the open apps first, so nothing is left running in standby.'));
      layer = A.pushLayer({ el: p.box });
    }
    function drawIndex() {
      list.textContent = '';
      order().forEach(function (id) {
        var r = row(labels[id], '›', function () { if (moving) return putDown(); category(id); }, function () { pickUp(r); });
        r.dataset.category = id;
        var icon = el('span', 'settingsIcon'); icon.innerHTML = A.UI[ico[id]] || A.UI.sliders;
        r.insertBefore(icon, r.firstChild); list.appendChild(r);
      });
      // Restart and Turn off (2.5.3) in one entry (2.5.4)
      var power = row('Power', '›', function () { if (moving) return putDown(); powerPanel(); });
      power.classList.add('settingsPowerRow');
      var powerIcon = el('span', 'settingsIcon'); powerIcon.innerHTML = A.UI.screenOff;
      power.insertBefore(powerIcon, power.firstChild);
      list.appendChild(power);
    }
    card.appendChild(indexHint);
    // The settings screen in the chosen design (2.5.5): the root sidebar, or the main list with a page opened over it.
    function openRoot(focusId, focusLabel) {
      if (design() === 'sidebar') return sidebarPage(focusId || order()[0], focusLabel, true);
      drawIndex();
      L = rootLayer = A.pushLayer({ el: box, instant: A.overlay, onKey: function (direction) {
        if (!moving) return false;
        var step = direction === 'left' ? -1 : direction === 'right' ? 1 : direction === 'up' ? -columns() : columns();
        moveBy(step);
        return true;
      }, onBack: function () { return putDown(true); }, onClose: closeSettings });
      if (focusId) {
        var at = list.querySelector('[data-category="' + focusId + '"]');
        if (at) A.setFocus(at);
        category(focusId, focusLabel);
      }
    }
    // Only navigate to a known category and allowlisted subpanels. Launch parameters
    // must never implicitly confirm power, reporting, app removal or an update.
    var target = route && route.settingsCategory;
    var valid = typeof target === 'string' && Object.prototype.hasOwnProperty.call(labels, target);
    var label = route && typeof route.settingLabel === 'string' ? route.settingLabel : '';
    openRoot(valid && target !== 'remote' ? target : undefined, label);
    if (target === 'power') powerPanel();
    else if (valid && target === 'remote') remotePage();
    else if (valid && !television && ['Header tabs', 'Second clock', 'Second clock in Quick Settings',
        'Quick settings buttons', 'Large quick settings shortcuts', 'Weather location', 'Restore default appearance',
        'Search & Cinema Mode', 'PC player settings', 'Open PC player', 'Aurora version'].includes(label)) {
      var active = A.topLayer();
      var option = pages[target](function () { if (active === A.topLayer()) reopenCategory(target, label); })
        .filter(Boolean).find(function (item) { return item[0] === label; });
      if (option) option[2]();
    }
    if (television) return;
    A.api('/media/status').then(function (s) {
      tmdb = s.configured ? 'TMDB key found · ' + s.region : 'TMDB key not set';
      if (mediaRow && mediaRow.isConnected) mediaRow.textContent = tmdb;
    }).catch(function () { tmdb = 'Needs the backend'; });
  };


  A.settingsScreens = { aurora: settingsScreen, tvSettings: function (_, route) { settingsScreen(true, route); }, wallRotation: wallpaperRotation };
})(window.Aurora);
