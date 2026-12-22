/* Aurora launcher for LG webOS */
(function () {
  'use strict';

  var API = 'http://127.0.0.1:7777';
  var K = { LEFT: 37, UP: 38, RIGHT: 39, DOWN: 40, OK: 13, BACK: 461, ESC: 27, BKSP: 8 };
  var LONG_MS = 550;
  var PICTURE_MODES = ['standard', 'eco', 'cinema', 'filmMaker', 'game', 'sports', 'vivid'];
  var MODE_NAMES = { standard: 'Standard', eco: 'Eco', cinema: 'Cinema', cinemaHome: 'Cinema Home', cinemaBright: 'Cinema Home', filmMaker: 'Filmmaker',
    game: 'Game Optimizer', sports: 'Sports', vivid: 'Vivid', expert1: 'Expert (Bright space)', expert2: 'Expert (Dark space)' };

  var S = {
    apps: {}, all: [], dock: [],
    view: 'home',            // home | apps | walls | plex
    cc: false,               // control center open
    mode: 'nav',             // nav | menu | move | fireworks
    picking: false,          // apps view: OK adds/removes dock apps
    focus: null,             // focused element
    lastDock: '',            // id of the last focused dock app
    menuItems: [], menuSel: 0, menuAppId: '',
    okDown: false, hold: null, mouseHold: null, swallowClick: 0,
    dockOffset: 0,
    pic: { backlight: NaN, pictureMode: '' },
    walls: { current: '', list: [], rotation: null, refreshing: false },
    inputs: [], logos: {},
    layers: [],              // pop-up screens (panels, search, cinema...), top one has the focus
    theme: 'classic', backHold: 0
  };
  var $ = function (id) { return document.getElementById(id); };
  /* OVERLAY: com.aurora.cc draws Quick Settings, inputs, recents or fireworks over the app already on screen. */
  var OVERLAY = /^com\.aurora\.cc\b/.test((window.PalmSystem && window.PalmSystem.identifier) || '') || /[?&]overlay\b/.test(location.search);
  if (OVERLAY) document.documentElement.classList.add('overlay');
  function endOverlay() { if (OVERLAY) try { window.close(); } catch (e) { /* closed */ } }
  var HOOKS = {};              // filled in by features.js and media.js
  var hook = function (name, a, b) { return HOOKS[name] ? HOOKS[name](a, b) : undefined; };
  var all = function (sel, root) { return Array.prototype.slice.call((root || document).querySelectorAll(sel)); };

  /* ------------------------------------------------------------ helpers */
  function api(path, body, timeoutMs, keepalive) {
    var ctl = window.AbortController ? new AbortController() : null;
    var t;
    var deadline = new Promise(function (_, reject) {
      t = setTimeout(function () { if (ctl) ctl.abort(); reject(new Error('Aurora request timed out')); }, timeoutMs || 8000);
    });
    var request = fetch(API + path, {
      method: body ? 'POST' : 'GET',
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      body: body ? JSON.stringify(body) : undefined,
      signal: ctl ? ctl.signal : undefined,
      keepalive: !!keepalive
    }).then(function (r) {
      if (!r.ok) {
        var error = new Error('Aurora request failed (' + r.status + ')');
        error.status = r.status;
        throw error;
      }
      return r.json();
    });
    return Promise.race([request, deadline]).then(function (r) {
      clearTimeout(t); return r;
    }, function (e) { clearTimeout(t); throw e; });
  }
  // Register before boot in both windows. Keep the small error request alive on overlay exit.
  var launcherReports = 0;
  function reportLauncher(event, detail, tries) {
    if (!tries && launcherReports++ >= 12) return;
    var message = (OVERLAY ? 'overlay ' : '') + String(detail || '').slice(0, 280);
    api('/launcher-event', { event: event, detail: message }, 4000, event !== 'start').catch(function () {
      if (event === 'start' && (tries || 0) < 12) setTimeout(function () {
        reportLauncher(event, detail, (tries || 0) + 1);
      }, 5000);
    });
  }
  window.addEventListener('error', function (e) {
    reportLauncher('error', (e.message || 'error') + ' at ' + String(e.filename || '').split('/').pop() + ':' + (e.lineno || 0));
  });
  window.addEventListener('unhandledrejection', function (e) {
    var r = e.reason; reportLauncher('rejection', r && (r.stack || r.message) || r);
  });
  function store(k, v) { try { localStorage.setItem('aurora.' + k, JSON.stringify(v)); } catch (e) {} }
  function load(k, d) { try { var v = localStorage.getItem('aurora.' + k); return v ? JSON.parse(v) : d; } catch (e) { return d; } }

  function setText(node, value) {
    if (node.textContent !== String(value)) node.textContent = value;
  }

  var toastT = 0;
  function toast(msg) {
    var t = $('toast'); t.textContent = msg; t.classList.remove('hidden');
    clearTimeout(toastT); toastT = setTimeout(function () { t.classList.add('hidden'); }, 2200);
  }
  function hint(msg) {
    var h = $('hint');
    if (!msg) return h.classList.add('hidden');
    h.textContent = msg; h.classList.remove('hidden');
  }
  function iconURL(a) {
    if (a && dockTitle(a.id) === 'YouTube') return 'youtube.webp';
    if (!a || typeof a.icon !== 'string' || !a.icon) return '';
    if (a.icon.indexOf('/icon?') === 0) return API + a.icon;        // served by aurorad (rooted)
    if (a.icon.charAt(0) === '/') return 'file://' + a.icon;         // direct path (no root)
    return a.icon;
  }

  /* ------------------------------------------------------------ direct luna (works without root) */
  var bridges = [];
  function luna(uri, params) {
    return new Promise(function (resolve) {
      var b;
      try { b = new PalmServiceBridge(); } catch (e) { return resolve({ returnValue: false, errorText: 'no PalmServiceBridge' }); }
      bridges.push(b);
      var done = false, t = setTimeout(function () {
        finish({ returnValue: false, errorText: 'timeout' });
        if (typeof b.cancel === 'function') try { b.cancel(); } catch (e) { /* bridge already closed */ }
      }, 8000);
      function finish(r) {
        if (done) return; done = true; clearTimeout(t);
        var i = bridges.indexOf(b); if (i >= 0) bridges.splice(i, 1);
        resolve(r);
      }
      b.onservicecallback = function (msg) { try { finish(JSON.parse(msg)); } catch (e) { finish({ returnValue: false }); } };
      try { b.call(uri, JSON.stringify(params || {})); }
      catch (e) { finish({ returnValue: false, errorText: e.message }); }
    });
  }
  var SELF = 'com.aurora.launcher';
  var PLEX_APP = 'com.aurora.pcplayer';
  function mapApp(a) {
    var ic = a.extraLargeIcon || a.largeIcon || a.icon || '';
    if (ic && ic.charAt(0) !== '/' && a.folderPath) ic = a.folderPath + '/' + ic;
    return { id: a.id, title: a.title || a.id, icon: ic, color: a.iconColor || a.bgColor || '', system: !!a.systemApp };
  }
  function directApps() {
    return luna('luna://com.webos.applicationManager/listLaunchPoints', {}).then(function (r) {
      if (r.returnValue !== false && r.launchPoints) return r.launchPoints;
      return luna('luna://com.webos.applicationManager/listApps', {}).then(function (r2) {
        if (r2.returnValue === false || !r2.apps) throw new Error(r2.errorText || 'listApps denied');
        return r2.apps.filter(function (a) { return a.visible !== false; });
      });
    }).then(function (list) {
      var seen = {};
      return list.map(mapApp).filter(function (a) {
        if (a.id === SELF || seen[a.id]) return false; seen[a.id] = 1; return true;
      }).sort(function (a, b) { return a.title.localeCompare(b.title); });
    });
  }
  var PREFERRED = ['YouTube', 'Nuvio', 'Stremio', 'CSWeb', 'Jellyfin', 'Netflix', 'Prime Video', 'ZEE5', 'JioHotstar', 'Glasshouse', 'SysDVR', 'Homebrew'];
  function defaultDock(apps) {
    var dock = [];
    PREFERRED.forEach(function (t) {
      var a = apps.filter(function (x) { return x.title.toLowerCase().indexOf(t.toLowerCase()) === 0; })[0];
      if (a && dock.indexOf(a.id) < 0) dock.push(a.id);
    });
    if (!dock.length) apps.filter(function (a) { return !a.system; }).slice(0, 12).forEach(function (a) { dock.push(a.id); });
    return dock;
  }
  function wallpaperDay() {
    var date = new Date();
    if (date.getHours() < 6) date.setDate(date.getDate() - 1);
    return [date.getFullYear(), ('0' + (date.getMonth() + 1)).slice(-2), ('0' + date.getDate()).slice(-2)].join('-');
  }
  function directWallpaper() {
    var today = wallpaperDay(), dayKey = today.replace(/-/g, ''), c = load('bing', null);
    if (c && c.day === today) return Promise.resolve(c);
    return fetch('https://www.bing.com/HPImageArchive.aspx?format=js&idx=0&n=3&mkt=en-US')
      .then(function (r) { return r.json(); })
      .then(function (j) {
        var img = j.images.find(function (row) { return row.startdate <= dayKey; });
        if (!img) throw new Error('The daily wallpaper is unavailable');
        var w = { day: img.startdate.replace(/^(\d{4})(\d{2})(\d{2})$/, '$1-$2-$3'),
          url: 'https://www.bing.com' + img.urlbase + '_UHD.jpg', copyright: img.copyright || '' };
        if (img.startdate === dayKey) store('bing', w);
        return w;
      })
      .catch(function () {
        // Bing's JSON has no CORS header; this mirror redirects straight to today's Bing image
        return { day: today, url: 'https://bing.biturl.top/?resolution=UHD&format=image&index=0&mkt=en-US&d=' + today, copyright: '' };
      });
  }

  /* ------------------------------------------------------------ clock */
  var DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
  var MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  var lastMinute = '', clockTimer;
  function two(n) { return (n < 10 ? '0' : '') + n; }
  function tick() {
    var d = new Date();
    var minute = d.toDateString() + ' ' + d.getHours() + ':' + d.getMinutes();
    if (minute !== lastMinute) {
      lastMinute = minute;
      // 24-hour clock (14:05, 09:30)
      var hm = two(d.getHours()) + ':' + two(d.getMinutes());
      if (!OVERLAY) setText($('tTime'), hm);
      $('ccTime').textContent = hm;
      $('ccDate').textContent = DAYS[d.getDay()].slice(0, 3) + ', ' + d.getDate() + ' ' + MONTHS[d.getMonth()].slice(0, 3);
      paintClock(d);
    }
    clearTimeout(clockTimer);
    if (!document.hidden) clockTimer = setTimeout(tick, 60000 - (d.getSeconds() * 1000 + d.getMilliseconds()) + 5);
  }

  /* A second clock beside the time (launcher settings: Home & header for Home, Quick Settings for the drawer).
     Intl gives the zone's time; a small table with the usual summer-time rules covers a browser without zone data.
     [IANA zone, city, short name, standard offset in minutes, summer-time rule] */
  var CLOCK_ZONES = [
    ['UTC', 'UTC', 'UTC', 0, ''], ['Europe/London', 'London', 'LON', 0, 'eu'], ['Europe/Paris', 'Paris', 'PAR', 60, 'eu'],
    ['Europe/Berlin', 'Berlin', 'BER', 60, 'eu'], ['Europe/Athens', 'Athens', 'ATH', 120, 'eu'],
    ['Asia/Jerusalem', 'Tel Aviv', 'TLV', 120, 'il'], ['Europe/Moscow', 'Moscow', 'MOW', 180, ''],
    ['Asia/Dubai', 'Dubai', 'DXB', 240, ''], ['Asia/Kolkata', 'Delhi', 'DEL', 330, ''], ['Asia/Bangkok', 'Bangkok', 'BKK', 420, ''],
    ['Asia/Singapore', 'Singapore', 'SIN', 480, ''], ['Asia/Hong_Kong', 'Hong Kong', 'HKG', 480, ''],
    ['Asia/Tokyo', 'Tokyo', 'TYO', 540, ''], ['Australia/Sydney', 'Sydney', 'SYD', 600, 'au'],
    ['Pacific/Auckland', 'Auckland', 'AKL', 720, 'nz'], ['Pacific/Honolulu', 'Honolulu', 'HNL', -600, ''],
    ['America/Los_Angeles', 'Los Angeles', 'LA', -480, 'us'], ['America/Denver', 'Denver', 'DEN', -420, 'us'],
    ['America/Chicago', 'Chicago', 'CHI', -360, 'us'], ['America/New_York', 'New York', 'NYC', -300, 'us'],
    ['America/Sao_Paulo', 'São Paulo', 'SAO', -180, '']
  ];
  function clockZone(id) { return CLOCK_ZONES.filter(function (z) { return z[0] === id; })[0] || null; }
  // nth Sunday (n = -1: the last) of a month, at a UTC hour
  function sunday(year, month, n, hour) {
    var d;
    if (n < 0) { d = new Date(Date.UTC(year, month + 1, 0)); d.setUTCDate(d.getUTCDate() - d.getUTCDay()); }
    else { d = new Date(Date.UTC(year, month, 1)); d.setUTCDate(1 + (7 - d.getUTCDay()) % 7 + (n - 1) * 7); }
    return d.getTime() + hour * 3600000;
  }
  function summer(z, t) {
    var y = new Date(t).getUTCFullYear(), off = z[3] / 60;
    switch (z[4]) {
      case 'eu': return t >= sunday(y, 2, -1, 1) && t < sunday(y, 9, -1, 1);
      case 'us': return t >= sunday(y, 2, 2, 2 - off) && t < sunday(y, 10, 1, 1 - off);
      case 'il': return t >= sunday(y, 2, -1, 0) - 2 * 86400000 && t < sunday(y, 9, -1, 2 - off - 1);
      case 'au': return t >= sunday(y, 9, 1, 2 - off) || t < sunday(y, 3, 1, 2 - off);
      case 'nz': return t >= sunday(y, 8, -1, 2 - off) || t < sunday(y, 3, 1, 2 - off);
      default: return false;
    }
  }
  var zoneFormats = {};
  function zoneTime(z, d) {
    try {
      var f = zoneFormats[z[0]] || (zoneFormats[z[0]] = new Intl.DateTimeFormat('en-GB', { timeZone: z[0], hour: '2-digit', minute: '2-digit', hour12: false }));
      var text = f.format(d).replace(/^24/, '00');
      if (/^\d\d:\d\d$/.test(text)) return text;
    } catch (e) { /* no zone data: use the table */ }
    var shifted = new Date(d.getTime() + (z[3] + (summer(z, d.getTime()) ? 60 : 0)) * 60000);
    return two(shifted.getUTCHours()) + ':' + two(shifted.getUTCMinutes());
  }
  function extra(node, text) {
    if (!node) return;
    if (node.textContent !== text) node.textContent = text;
    node.hidden = !text;
  }
  function paintClock(d) {
    var c = (window.Aurora && window.Aurora.cfg) || {}, home = clockZone(c.clockZone), quick = clockZone(c.ccClockZone);
    d = d || new Date();
    if (!OVERLAY) extra($('tZone'), home ? home[2] + ' ' + zoneTime(home, d) : '');
    extra($('ccZone'), quick ? quick[1] + ' ' + zoneTime(quick, d) : '');
  }

  /* ------------------------------------------------------------ weather */
  var SVG = function (p) { return '<svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">' + p + '</svg>'; };
  var ICONS = {
    moon: SVG('<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z"/>'),
    sun: SVG('<circle cx="12" cy="12" r="4.2"/><path d="M12 2.5v2M12 19.5v2M4.6 4.6l1.4 1.4M18 18l1.4 1.4M2.5 12h2M19.5 12h2M4.6 19.4L6 18M18 6l1.4-1.4"/>'),
    cloud: SVG('<path d="M7 18h10.5a4 4 0 0 0 .4-8 6 6 0 0 0-11.6 1.6A3.3 3.3 0 0 0 7 18z"/>'),
    rain: SVG('<path d="M7 15h10.5a4 4 0 0 0 .4-8 6 6 0 0 0-11.6 1.6A3.3 3.3 0 0 0 7 15z"/><path d="M9 18l-1 2.5M13 18l-1 2.5M17 18l-1 2.5"/>'),
    storm: SVG('<path d="M7 15h10.5a4 4 0 0 0 .4-8 6 6 0 0 0-11.6 1.6A3.3 3.3 0 0 0 7 15z"/><path d="M12.5 15l-2 3.5h3l-2 3.5"/>'),
    fog: SVG('<path d="M4 9h16M3 13h18M5 17h14"/>'),
    snow: SVG('<path d="M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9"/>')
  };
  function wx(code, day) {
    if (code === 0) return ['Clear', day ? 'sun' : 'moon'];
    if (code <= 2) return [code === 1 ? 'Mainly clear' : 'Partly cloudy', day ? 'sun' : 'moon'];
    if (code === 3) return ['Cloudy', 'cloud'];
    if (code === 45 || code === 48) return ['Fog', 'fog'];
    if (code >= 51 && code <= 57) return ['Drizzle', 'rain'];
    if (code >= 61 && code <= 67) return ['Rain', 'rain'];
    if (code >= 71 && code <= 77) return ['Snow', 'snow'];
    if (code >= 80 && code <= 82) return ['Showers', 'rain'];
    if (code === 85 || code === 86) return ['Snow showers', 'snow'];
    if (code >= 95) return ['Thunderstorm', 'storm'];
    return ['', 'cloud'];
  }
  var weatherCfg = load('weatherCfg', null) || { city: 'London', lat: 51.5074, lon: -0.1278 };
  var WEATHER_REFRESH_MS = 20 * 60 * 1000, weatherTimer = 0;
  var weather = load('ccWeather', null), weatherRequest = '';
  function temperatureLabel(node, text, symbol, hidden) {
    if (!node) return;
    var svg = symbol && Object.prototype.hasOwnProperty.call(ICONS, symbol) && ICONS[symbol];
    // Only the launcher's fixed icon set is markup. Weather data is always plain text.
    var key = (svg ? symbol : '') + '/' + text;
    if (node.dataset.temperature !== key) {
      node.textContent = text;
      if (svg) {
        var icon = document.createElement('span');
        icon.innerHTML = svg;
        icon.style.cssText = 'display:inline-block;width:21px;height:21px;vertical-align:-5px;margin-right:6px';
        icon.firstChild.style.cssText = 'width:100%;height:100%;stroke:currentColor';
        icon.setAttribute('aria-hidden', 'true');
        node.insertBefore(icon, node.firstChild);
      }
      node.dataset.temperature = key;
    }
    node.hidden = hidden;
  }
  function paintTemperature() {
    var matches = weather && weather.lat === weatherCfg.lat && weather.lon === weatherCfg.lon;
    var known = matches && Number.isFinite(weather.temp), c = (window.Aurora && window.Aurora.cfg) || {};
    var symbol = known && (weather.icon || (weather.forecast && weather.forecast.icon));
    temperatureLabel($('ccTemp'), known ? weather.temp + '°C' : '--°', symbol, c.ccTemp === false);
    if (!OVERLAY) temperatureLabel($('tTemp'), known ? weather.temp + '°' : '', symbol, !c.clockTemp || !known);
  }
  function updateWeather() {
    var c = weatherCfg, key = c.lat + ',' + c.lon;
    paintTemperature();
    if (document.hidden || weatherRequest === key) return;
    clearTimeout(weatherTimer);
    if (weather && weather.lat === c.lat && weather.lon === c.lon && Date.now() >= weather.at &&
        Date.now() - weather.at < WEATHER_REFRESH_MS && (OVERLAY ? weather.icon : weather.forecast)) {
      if (!OVERLAY) {
        hook('weather', weather.forecast);
        weatherTimer = setTimeout(updateWeather, Math.max(1, WEATHER_REFRESH_MS - (Date.now() - weather.at)));
      }
      return;
    }
    if (!OVERLAY) weatherTimer = setTimeout(updateWeather, WEATHER_REFRESH_MS);
    weatherRequest = key;
    var url = 'https://api.open-meteo.com/v1/forecast?latitude=' + c.lat + '&longitude=' + c.lon +
      '&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,wind_gusts_10m_max&timezone=auto&forecast_days=1';
    fetch(url).then(function (r) { return r.json(); }).then(function (j) {
      if (weatherCfg.lat !== c.lat || weatherCfg.lon !== c.lon || !j.current || !Number.isFinite(j.current.temperature_2m)) return;
      var cur = j.current, temp = Math.round(cur.temperature_2m);
      var x = wx(cur.weather_code, cur.is_day);
      weather = { lat: c.lat, lon: c.lon, temp: temp, icon: x[1], at: Date.now() };
      paintTemperature();
      if (OVERLAY || !j.daily) { store('ccWeather', weather); return; }
      var d = j.daily;
      weather.forecast = {
        city: c.city, temp: temp, text: x[0], icon: x[1],
        max: Math.round(d.temperature_2m_max[0]), min: Math.round(d.temperature_2m_min[0]),
        gusts: d.wind_gusts_10m_max ? Math.round(d.wind_gusts_10m_max[0]) : 0
      };
      store('ccWeather', weather);
      hook('weather', weather.forecast);
    }).catch(function () {}).then(function () { if (weatherRequest === key) weatherRequest = ''; });
  }

  /* ------------------------------------------------------------ HDMI shortcut icons (Aurora's own drawings) */
  var KIND_ICONS = {
    ps5: SVG('<path d="M7.5 7h9c3 0 4.5 3 5 7.500.3 2.5-.7 4-2.2 4-1.300 0-2.2-1.200-3.300-3H8c-1.100 1.800-2 3-3.300 3-1.500 0-2.500-1.500-2.200-4C3 10 4.500 7 7.500 7z"/><path d="M7.5 9.8v3.4M5.800 11.5h3.400"/><path d="M15.2 11.5h.01M17.8 11.5h.01"/>'),
    pc: SVG('<rect x="3" y="4.500" width="18" height="12" rx="1.500"/><path d="M12 16.5v3M8 19.5h8"/>'),
    streamer: SVG('<rect x="3" y="7" width="18" height="10" rx="3"/><path d="M10.5 9.8l4 2.2-4 2.2z"/><path d="M8 20h8"/>'),
    hdmi: SVG('<path d="M3 8h18v4l-3 4H6l-3-4z"/><path d="M7 11.500h10"/>')
  };

  // A cog wheel outline: 8 square teeth (outer radius 9.6) around a rim (radius 7)
  function gear() {
    var d = '', n = 8, R = 9.6, r = 7, half = Math.PI / n * 0.42;
    for (var i = 0; i < n; i++) {
      var a = i * 2 * Math.PI / n, b = a + Math.PI / n;
      [[r, a - half * 1.25], [R, a - half], [R, a + half], [r, a + half * 1.25], [r, b]].forEach(function (p, j) {
        d += (i === 0 && j === 0 ? 'M' : 'L') + (12 + p[0] * Math.cos(p[1])).toFixed(2) + ' ' + (12 + p[0] * Math.sin(p[1])).toFixed(2);
      });
    }
    return d + 'Z';
  }

  /* ------------------------------------------------------------ control-center icons */
  var UI = {
    sliders: SVG('<path d="M4 8h9M17 8h3M4 16h3M11 16h9"/><circle cx="15" cy="8" r="2"/><circle cx="9" cy="16" r="2"/>'),
    picture: SVG('<rect x="3" y="5" width="18" height="12" rx="2"/><path d="M9 20.5h6"/>'),
    wifi: SVG('<path d="M3 9.5a13 13 0 0 1 18 0M6.2 13a8.4 8.4 0 0 1 11.6 0M9.4 16.4a3.8 3.8 0 0 1 5.2 0"/><path d="M12 19.5h.01"/>'),
    leaf: SVG('<path d="M5 19C5 10 10 5 20 5c0 10-5 14-12 13M5 19c2-5 5-7 9-9"/>'),
    spark: SVG('<path d="M12 3l2 7 7 2-7 2-2 7-2-7-7-2 7-2z"/>'),
    star: SVG('<path d="M12 3l2.7 5.5 6.1.9-4.4 4.2 1 6-5.4-2.8-5.4 2.8 1-6-4.4-4.2 6.1-.9z"/>'),
    image: SVG('<rect x="3" y="4.5" width="18" height="15" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><path d="M4 17.5l5-5 4 4 3-3 4 4"/>'),
    sun: ICONS.sun,
    moon: ICONS.moon,
    screenOff: SVG('<path d="M12 3v8M7 6.5a8 8 0 1 0 10 0"/>'),
    cinema: SVG('<circle cx="12" cy="12" r="9"/><path d="M10 8.500l6 3.500-6 3.500z"/>'),
    bluetooth: SVG('<path d="M7 7.500l10 9-5 4.500V3l5 4.500-10 9"/>'),
    search: SVG('<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500L21 21"/>'),
    volume: SVG('<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.500 9a4 4 0 0 1 0 6M19 6.500a8 8 0 0 1 0 11"/>'),
    soundbar: SVG('<rect x="3" y="8" width="18" height="8" rx="2"/><path d="M7 12h4M16 12h1"/>'),
    recent: SVG('<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3.500 2"/>'),
    user: SVG('<circle cx="12" cy="8.500" r="4"/><path d="M4.500 20c1.500-4 4-5.500 7.500-5.500s6 1.500 7.500 5.500"/>'),
    aurora: SVG('<path d="M4 7h16M4 12h16M4 17h16"/><circle cx="9" cy="7" r="2"/><circle cx="16" cy="12" r="2"/><circle cx="8" cy="17" r="2"/>'),
    settings: SVG('<path d="' + gear() + '"/><circle cx="12" cy="12" r="3"/>'),
    input: SVG('<path d="M10 4h8a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-8M3 12h11M10.5 8l4 4-4 4"/>'),
    apps: SVG('<rect x="4" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.5"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.5"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.5"/>'),
    walls: SVG('<rect x="3" y="4.5" width="18" height="15" rx="2"/><path d="M4 17.5l6-6 4 4 2.5-2.5 3.5 3.5"/>'),
    home: SVG('<path d="M4 11l8-7 8 7M6.5 9.5V20h11V9.5"/>'),
    plex: SVG('<path d="M8 4h4.5l5 8-5 8H8l5-8z"/>'),
    play: SVG('<path d="M8 5l11 7-11 7z"/>'),
    remote: SVG('<rect x="7.5" y="2.5" width="9" height="19" rx="4.5"/><circle cx="12" cy="8.5" r="2.2"/><path d="M12 14h.01M12 17h.01"/>'),
    game: SVG('<path d="M7.500 7h9c3 0 4.500 3 5 7.500.3 2.500-.7 4-2.200 4-1.300 0-2.200-1.200-3.300-3H8c-1.100 1.800-2 3-3.300 3-1.500 0-2.500-1.500-2.200-4C3 10 4.500 7 7.500 7z"/><path d="M7.500 9.800v3.400M5.800 11.500h3.400M15.200 11.500h.01M17.800 11.500h.01"/>'),
    sync: SVG('<path d="M20 12a8 8 0 0 1-14.200 5M4 12a8 8 0 0 1 14.200-5"/><path d="M18.500 3v4.200h-4.200M5.500 21v-4.200h4.200"/>'),
    // Dim menus: a sun whose right half is dark
    dim: SVG('<circle cx="12" cy="12" r="5"/><path d="M12 7a5 5 0 0 0 0 10z" fill="currentColor"/><path d="M12 2.5v1.8M12 19.700v1.800M2.500 12h1.800M5.300 5.300l1.300 1.300M5.300 18.700l1.300-1.300"/>')
  };

  /* ------------------------------------------------------------ wallpaper */
  /* "Liquid glass" without live blur: the wallpaper is blurred once into a small image, and each frosted surface shows
   * the part of it that lies behind it. A live backdrop-filter is recomputed whenever anything inside or behind the
   * surface moves (a focus change, the control center sliding), which the TV's GPU feels; this costs nothing per frame. */
  var glassURL = '', glassBake = 0;
  function clearGlass() {
    ++glassBake;
    if (!glassURL) return;
    URL.revokeObjectURL(glassURL);
    glassURL = '';
    document.documentElement.style.removeProperty('--glass-img');
    document.body.classList.remove('bakedGlass');
  }
  function changeGlassBase(base, previous) {
    if (base === 'midnight') { discardScreenGlass(); clearGlass(); }
    else if (previous === 'midnight' && !OVERLAY && wpShown && $(wpFront).naturalWidth) bakeGlass($(wpFront));
  }
  function bakeGlass(img, soft) {
    if (document.body.dataset.overallTheme === 'midnight') return;
    var request = ++glassBake;
    try {
      // The overlay only needs low frequencies. Half-size on each axis keeps the same
      // 24 px apparent blur and overscan, with one quarter of the pixels to encode.
      var c = document.createElement('canvas'), scale = soft ? .5 : 1;
      c.width = 320 * scale; c.height = 180 * scale;
      var g = c.getContext('2d', soft ? { willReadFrequently: true } : undefined);
      g.filter = 'blur(' + (4 * scale) + 'px) saturate(1.35)';
      g.drawImage(img, -10 * scale, -10 * scale, 340 * scale, 200 * scale);
      // Encode off the UI thread. Discard an old result if the background changed in the meantime.
      c.toBlob(function (blob) {
        afterDrawer(function () {
          if (request !== glassBake) return;
          if (!blob) return clearGlass();
          var previous = glassURL;
          glassURL = URL.createObjectURL(blob);
          placeGlass();
          document.documentElement.style.setProperty('--glass-img', 'url("' + glassURL + '")');
          document.body.classList.add('bakedGlass');
          if (previous) URL.revokeObjectURL(previous);
        });
      }, 'image/jpeg', 0.86);
    } catch (e) { clearGlass(); }   // a wallpaper without CORS keeps the fallback material
  }
  // Screen glass (2.6.5, Launcher settings → Appearance): over other apps and HDMI, Quick Settings and the input picker
  // show a blurred picture of the screen (aurorad captures it just before the overlay opens). Off: the plain glass.
  function screenGlassOn() { if (document.body.dataset.overallTheme === 'midnight') return false; var c = window.Aurora && window.Aurora.cfg; return String((c && c.screenGlass) || '30') !== '0'; }
  var glassRequest = 0;
  function discardScreenGlass() {
    if (!OVERLAY) return;
    ++glassRequest;
    clearGlass();
  }
  function inputGlass() {
    var generation = ++glassRequest;
    clearGlass();
    var img = new Image(), asked = Date.now();
    img.crossOrigin = 'anonymous';
    img.decoding = 'async';
    function decoded() {
      if (generation !== glassRequest) return;
      idleWork(function () { afterDrawer(function () {
        if (generation !== glassRequest || (!S.cc && !topLayer()) || Date.now() - asked > 4000) return;
        try {                                         // a black picture keeps the graphite glass
          var c = document.createElement('canvas'); c.width = 16; c.height = 9;
          var g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(img, 0, 0, 16, 9);
          var d = g.getImageData(0, 0, 16, 9).data, sum = 0;
          for (var i = 0; i < d.length; i += 4) sum += d[i] + d[i + 1] + d[i + 2];
          if (sum / (d.length / 4) < 6) return;
        } catch (e) { return; }
        bakeGlass(img, true);
      }); });
    }
    if (!img.decode) img.onload = decoded;
    img.src = API + '/glass-shot.jpg?t=' + handledT;
    // Image load alone can leave the whole JPEG decode to the first canvas draw.
    if (img.decode) img.decode().then(decoded, function () {});
  }
  // Liquid Glass pop-ups that show the blurred wallpaper (themes.css, "one material everywhere").
  var GLASS_SURFACES = '#layers .glassbg, #layers .panel, #layers .dialog, #layers .settingsCard, #layers .recentsCard, #layers .shelf';
  // Lines each surface's piece of the blurred wallpaper up with what is behind it (positions at rest, not mid-animation)
  // Three layers: the tint colour, the glass tint and the blurred picture (themes.css); only the picture is moved.
  var glassPositions = new WeakMap();
  function glassAt(el, x, y) {
    if (!el) return;
    x = -Math.round(x); y = -Math.round(y);
    var old = glassPositions.get(el);
    // The picture is the last layer: the third, or the sixth of a coloured glass (themes.css body.tinted).
    var tinted = document.body.classList.contains('tinted');
    if (old && old.x === x && old.y === y && old.tinted === tinted && el.style.backgroundPosition) return;
    el.style.backgroundPosition = (tinted ? '0 0, 0 0, 0 0, ' : '') + '0 0, 0 0, ' + x + 'px ' + y + 'px';
    glassPositions.set(el, { x: x, y: y, tinted: tinted });
  }
  function placeGlass() {
    if (!glassURL) return;
    // Batch geometry reads before changing any styles. Home's glass is absent in the overlay.
    var positions = [];
    function align(el, x, y) { positions.push([el, x, y]); }
    if (!OVERLAY) {
      all('#tabs, #dockBar, #timePill, #qsBtn, #hdmiRow .hdmi').forEach(function (el) {
        var r = el.getBoundingClientRect(); if (r.width) align(el, r.left, r.top);
      });
      all('.view:not(.hidden) .viewGlass').forEach(function (el) { align(el, el.offsetLeft, el.offsetTop); });
    }
    var cc = $('cc');
    align(cc, 1920 - 28 - cc.offsetWidth, 28);
    var menu = $('menu');
    if (menu && !menu.classList.contains('hidden')) align(menu, menu.offsetLeft, menu.offsetTop);
    // pop-up cards may still be on their way in: line up with where they come to rest, not where they are now
    all(GLASS_SURFACES).forEach(function (el) {
      var r = el.getBoundingClientRect(), x = r.left, y = r.top;
      try {
        var t = getComputedStyle(el).transform;
        if (t && t !== 'none' && window.DOMMatrix) { var m = new DOMMatrix(t); x -= m.m41; y -= m.m42; }
      } catch (e) { /* keep the measured place */ }
      align(el, x, y);
    });
    positions.forEach(function (p) { glassAt(p[0], p[1], p[2]); });
  }
  /* wpShown is the picture really on screen (set only once it has loaded). A load that fails (the backend not up yet at
   * start, the network down) is tried again after 5 s, 10 s, 20 s... up to every 2 minutes, so the wallpaper always ends up
   * on screen; before, a failed first load left the plain background until the next day. */
  var wpFront = 'wpA', wpShown = '', wpLoading = '', wpFails = 0, wpRetryT = 0;
  var localDay = '';
  var wallId = /^\d{8}(?:-[a-z0-9-]{1,96})?$/;
  // A full preload can run while HDMI is visible. Let webOS present the tiny local
  // preview before decoding the UHD image or reading pixels for the glass effect.
  var waitingForPreview = false;
  var pendingWallpaper = null;
  function flushWallpaper() {
    if (document.hidden || waitingForPreview || drawerMoving || activeMedia?.size || !pendingWallpaper) return;
    var pending = pendingWallpaper;
    pendingWallpaper = null;
    setWallpaper(pending.url, pending.localImage);
  }
  function startWallpaper() {
    // Read the root style once the dock and header are in place, without forcing an earlier layout.
    localDay = getComputedStyle(document.documentElement).getPropertyValue('--wallpaper-day').trim();
    if (!wallId.test(localDay)) return setWallpaper(load('wpUrl', ''));
    waitingForPreview = true;
    document.body.classList.add('wallpaperPreview');
    requestAnimationFrame(function () {
      requestAnimationFrame(function () {
        waitingForPreview = false;
        flushWallpaper();
      });
    });
  }
  function setWallpaper(url, localImage) {
    if (!url || typeof url !== 'string') return;
    if (waitingForPreview || document.hidden || drawerMoving || activeMedia?.size) {
      if (!pendingWallpaper || pendingWallpaper.url !== url || !localImage)
        pendingWallpaper = { url: url, localImage: localImage };
      return;
    }
    var source = localImage || url;
    if (source === wpShown) { wpLoading = ''; return; }
    if (source === wpLoading) return;
    wpLoading = source;
    var back = wpFront === 'wpA' ? 'wpB' : 'wpA';
    var img = $(back);
    if (!localImage && url.indexOf(API + '/') === 0) img.crossOrigin = 'anonymous';
    else img.removeAttribute('crossorigin');
    img.decoding = 'async';
    img.onload = function () {
      if (wpLoading !== source) return;           // a newer picture was asked for meanwhile
      wpLoading = ''; wpFails = 0;
      var firstImage = !wpShown;
      if (firstImage) $(back).classList.add('instant');
      img.classList.add('on');
      document.body.classList.remove('wallpaperEmpty');
      var old = $(wpFront);
      old.classList.remove('instant', 'on');
      // Do not retain two decoded wallpapers after the 300 ms fade. A rapid change may reuse the old slot.
      setTimeout(function () {
        if (old.id === wpFront || wpLoading || old.classList.contains('on')) return;
        old.onload = old.onerror = null;
        old.removeAttribute('src');
      }, 400);
      wpFront = back;
      wpShown = source; store('wpUrl', url);
      requestAnimationFrame(function () {
        setTimeout(function () {
          if (wpShown !== source) return;
          afterDrawer(function () {
            if (wpShown !== source) return;
            bakeGlass(img);
            document.body.classList.remove('wallpaperPreview');
          });
        }, 0);
      });
    };
    img.onerror = function () {
      if (wpLoading !== source) return;
      wpLoading = '';
      if (localImage) { localDay = ''; return setWallpaper(url); }
      clearTimeout(wpRetryT);
      wpRetryT = setTimeout(updateWallpaper, Math.min(120000, 5000 * Math.pow(2, wpFails++)));
    };
    img.src = source;
  }
  var wallpaperRead = null, fallbackAt = 0, wallpaperRevision = 0, fallbackDay = '';
  function fallbackWallpaper() {
    if ((wpShown && (!direct || fallbackDay === wallpaperDay())) || Date.now() < fallbackAt) return;
    fallbackAt = Date.now() + 120000;
    var revision = wallpaperRevision;
    return directWallpaper().then(function (w) {
      if (revision !== wallpaperRevision || (wpShown && !direct)) return;
      if (!wpShown || fallbackDay !== w.day) {
        fallbackDay = w.day;
        setWallpaper(w.url); $('credit').textContent = w.copyright;
      }
    });
  }
  function updateWallpaper(snapshot) {
    if (OVERLAY) return Promise.resolve();          // the overlay shows no wallpaper (the app below stays visible)
    if (activeMedia?.size) return Promise.resolve();
    flushWallpaper();
    if (wallpaperRead) return wallpaperRead;
    clearTimeout(wpRetryT);
    var revision = wallpaperRevision;
    wallpaperRead = (snapshot && typeof snapshot.id === 'string' ? Promise.resolve(snapshot) : api('/wallpaper')).then(function (j) {
      if (revision !== wallpaperRevision) return;
      if (j.id === '' && !j.url) {
        if (j.pending) return fallbackWallpaper();
        if (!wpLoading && !pendingWallpaper && document.body.classList.contains('wallpaperEmpty')) return;
        wpShown = ''; wpLoading = ''; pendingWallpaper = null;
        $('wpA').classList.remove('on'); $('wpB').classList.remove('on');
        clearGlass(); document.body.classList.remove('wallpaperPreview');
        document.body.classList.add('wallpaperEmpty');
        $('credit').textContent = ''; store('wpUrl', '');
        S.walls.current = ''; paintWallCurrent();
        return;
      }
      if (!j.url) throw new Error('none');
      setWallpaper(API + j.url);
      setText($('credit'), j.copyright || '');
      if (j.id && S.walls.current !== j.id) { S.walls.current = j.id; paintWallCurrent(); }
    }).catch(function () {
      if (!wpShown) wpRetryT = setTimeout(updateWallpaper, Math.min(120000, 5000 * Math.pow(2, wpFails++)));
      if (localDay && !wpShown) return; // keep the packaged image while the daemon is starting
      return fallbackWallpaper();
    }).catch(function () {}).then(function () { wallpaperRead = null; });
    return wallpaperRead;
  }
  var wpBusy = false, queuedWallpaperStep = 0;
  function changeWallpaper(body, quiet) {
    if (wpBusy) {
      if (body.direction) queuedWallpaperStep = body.direction;
      return;
    }
    wpBusy = true;
    wallpaperRevision++;
    if (!quiet) toast('Changing wallpaper…');
    api('/wallpaper', body, 15000).then(function (r) {
      if (!r || !r.ok) throw new Error('failed');
      if (!quiet) toast(r.title || 'Wallpaper changed');
      S.walls.current = r.id; paintWallCurrent();
      if (!OVERLAY && r.url) {
        setWallpaper(API + r.url);
        $('credit').textContent = r.copyright || '';
      } else updateWallpaper();
    }).catch(function () { if (!quiet) toast('Could not change the wallpaper'); })
      .then(function () {
        wpBusy = false;
        var step = queuedWallpaperStep;
        queuedWallpaperStep = 0;
        if (step) changeWallpaper({ direction: step });
      });
  }
  function paintWallCurrent() {
    all('#wallGrid .wall').forEach(function (el) { el.classList.toggle('in', el.dataset.wall === S.walls.current); });
  }
  var wallFilter = 'all', wallPoll = 0, wallListSignature = '', wallRevision = 0, manualWallRefresh = false;
  var renderedWalls = '', renderedFilter = '';
  function renderWalls() {
    if (renderedWalls === wallListSignature && renderedFilter === wallFilter && S.walls.list.length) return paintWallCurrent();
    renderedWalls = wallListSignature; renderedFilter = wallFilter;
    var g = $('wallGrid'), fragment = document.createDocumentFragment(), restore;
    var had = S.focus && g.contains(S.focus) ? S.focus.dataset.wall : null;
    g.innerHTML = '';
    var list = S.walls.list.filter(function (item) {
      return wallFilter === 'all' || (wallFilter === 'favorites' ? item.favorite : (item.category || 'others') === wallFilter);
    });
    if (!list.length) {
      var p = document.createElement('p'); p.className = 'empty';
      p.textContent = S.walls.refreshing ? 'Looking for wallpapers…' : wallFilter === 'favorites' ?
        'Hold OK on a wallpaper to mark it as a favorite.' : 'No wallpapers in this category.';
      g.appendChild(p);
    }
    list.forEach(function (w) {
      var el = document.createElement('div'); el.className = 'wall f'; el.dataset.wall = w.id;
      var th = document.createElement('div'); th.className = 'thumb';
      var img = document.createElement('img'); img.src = w.thumb; img.alt = ''; img.loading = 'lazy'; img.decoding = 'async'; th.appendChild(img);
      var c = document.createElement('div'); c.className = 'check'; c.textContent = '✓';
      var l = document.createElement('div'); l.className = 'label'; l.textContent = w.title || w.copyright || w.id;
      el.appendChild(th); el.appendChild(c); el.appendChild(l); fragment.appendChild(el);
      if (w.favorite) {
        var star = document.createElement('span'); star.className = 'wallFavorite'; star.textContent = '★';
        star.setAttribute('aria-label', 'Favorite'); el.appendChild(star);
      }
      if (had === w.id) restore = el;
    });
    g.appendChild(fragment);
    paintWallCurrent();
    if (restore) setFocus(restore);
    if (had && (!S.focus || !S.focus.isConnected)) setFocus(g.querySelector('.f') || $('wallFilters').querySelector('.on'));
  }
  function applyWalls(data) {
    if (!Array.isArray(data.list)) return;
    S.walls = data;
    var signature = JSON.stringify(data.list);
    wallListSignature = signature;
    if (S.view === 'walls') renderWalls();
    $('wallRefresh').textContent = data.refreshing ? 'Refreshing…' : 'Refresh';
    $('wallRotation').classList.toggle('on', !!(data.rotation && data.rotation.enabled));
    $('wallStatus').textContent = data.refreshing ? 'Checking Bing for 4K wallpapers…' :
      data.refresh && data.refresh.error ? 'Bing could not refresh the gallery.' :
      data.refresh && data.refresh.added ? data.refresh.added + (data.refresh.added === 1 ? ' new wallpaper' : ' new wallpapers') :
      data.refresh && manualWallRefresh ? 'No new 4K wallpapers.' : '';
    clearTimeout(wallPoll);
    if (data.refreshing && S.view === 'walls') wallPoll = setTimeout(loadWalls, 1800);
  }
  var wallRead = null;
  function loadWalls() {
    if (wallRead) return wallRead;
    var revision = wallRevision;
    var request = api('/wallpapers').then(function (result) {
      if (revision === wallRevision) applyWalls(result);
    }).catch(function () {
      if (revision === wallRevision) setText($('wallStatus'), 'Could not reach the wallpaper library.');
    }).finally(function () { if (wallRead === request) wallRead = null; });
    wallRead = request;
    return request;
  }
  function wallpaperEdit(body) {
    var revision = ++wallRevision;
    wallRead = null; clearTimeout(wallPoll);
    if (body.action === 'remove') wallpaperRevision++;
    return api('/wallpapers', body, 15000).then(function (result) {
      if (result.ok === false) throw new Error('Wallpaper unavailable');
      if (revision === wallRevision) applyWalls(result);
      if (body.action === 'remove') Promise.resolve(wallpaperRead).then(updateWallpaper);
      return result;
    });
  }
  function wallMenu(el) {
    var w = S.walls.list.find(function (item) { return item.id === el.dataset.wall; });
    if (!w) return;
    showMenu(el, w.title || 'Wallpaper', [
      { t: w.favorite ? 'Remove from favorites' : 'Add to favorites', icon: UI.star, run: function () {
        wallpaperEdit({ action: 'favorite', id: w.id, favorite: !w.favorite }).catch(needBackend);
      } },
      { t: 'Remove wallpaper', icon: MI.remove, run: function () {
        wallpaperEdit({ action: 'remove', id: w.id }).catch(needBackend);
      } }
    ]);
  }
  function prepareWallFilters() {
    var filters = all('#wallFilters [data-filter]');
    filters.forEach(function (button) {
      button.run = function () {
        if (wallFilter === button.dataset.filter) return;
        wallFilter = button.dataset.filter;
        filters.forEach(function (other) {
          var selected = other === button;
          other.classList.toggle('on', selected); other.setAttribute('aria-pressed', String(selected));
        });
        stopGridMotion(); $('wallGrid').parentNode.scrollTop = 0; renderWalls();
      };
    });
    filters[0].classList.add('on');
    $('wallRefresh').run = function () {
      if (S.walls.refreshing) return;
      manualWallRefresh = true;
      wallpaperEdit({ action: 'refresh' }).catch(needBackend);
    };
    $('wallRotation').run = function () { hook('wallRotation'); };
  }

  /* ------------------------------------------------------------ tiles */
  function letterFace(face, title) {
    var s = document.createElement('span'); s.className = 'letter'; s.textContent = (title || '?').charAt(0);
    face.appendChild(s);
  }
  // webOS can open Home several seconds before the icon server starts. Save only small dock
  // previews, one per idle callback. The real icon always wins and refreshes an outdated preview.
  var previews = null, previewQueue = [], previewsDirty = false, failedDockIcons = new Set();
  function previewFor(src) {
    if (!previews) previews = load('dockPreviews', null) || {};
    var cached = previews[src];
    return cached && typeof cached.data === 'string' ? cached : null;
  }
  function savePreview() {
    var img = previewQueue.shift();
    if (img.isConnected && !document.hidden && !drawerMoving && !S.cc && !topLayer() && $('dock').contains(img)) {
      try {
        var canvas = document.createElement('canvas');
        canvas.width = canvas.height = 112;
        canvas.getContext('2d').drawImage(img, 0, 0, 112, 112);
        var data = canvas.toDataURL('image/webp', 0.91);
        if (data.length < 32768) {
          var kept = Object.create(null);
          S.dock.slice(0, 12).forEach(function (id) {
            var url = iconURL(S.apps[id]);
            if (url === img.src) kept[url] = { data: data, at: Date.now() };
            else if (previews[url]) kept[url] = previews[url];
          });
          previews = kept; previewsDirty = true;
        }
      } catch (e) { /* Icons without canvas access keep the letter fallback. */ }
    }
    if (previewQueue.length) idleWork(savePreview);
    else if (previewsDirty) {
      // Write the preview set once per batch instead of serializing every icon on every idle callback.
      previewsDirty = false;
      store('dockPreviews', previews);
    }
  }
  function retryDockIcons() {
    failedDockIcons.forEach(function (retry) { retry(); });
    failedDockIcons.clear();
  }
  function iconWithRetry(face, src, title, dockIcon) {
    var img = document.createElement('img'), tries = 0, timer = 0, preview;
    img.alt = ''; img.decoding = 'async';
    if (!dockIcon) img.loading = 'lazy';
    if (dockIcon && src.indexOf(API + '/icon?') === 0) {
      img.crossOrigin = 'anonymous';
      var cached = previewFor(src);
      if (cached) {
        preview = document.createElement('img'); preview.alt = ''; preview.src = cached.data;
        face.appendChild(preview);
      }
    }
    function retry() {
      clearTimeout(timer); failedDockIcons.delete(retry);
      if (face.isConnected) img.src = src;
    }
    img.onload = function () {
      if (!face.isConnected) return;
      if (img.parentNode !== face) { face.textContent = ''; face.appendChild(img); }
      if (dockIcon && img.crossOrigin && (!cached || Date.now() - cached.at >= 86400000) &&
          S.dock.slice(0, 12).some(function (id) { return iconURL(S.apps[id]) === src; })) {
        previewQueue.push(img);
        if (previewQueue.length === 1) idleWork(savePreview);
      }
    };
    img.onerror = function () {
      if (!face.isConnected) return;
      img.remove();
      if (!face.firstChild) letterFace(face, title);
      if (tries >= 5) return;
      if (dockIcon) failedDockIcons.add(retry);
      timer = setTimeout(retry, 3000 * Math.pow(2, tries++));
    };
    img.src = src;
    if (!preview) face.appendChild(img);
  }
  function makeTile(id, dockIcon) {
    var a = S.apps[id] || { id: id, title: id };
    var t = document.createElement('div'); t.className = 'tile f'; t.dataset.app = id; t.app = a;
    var face = document.createElement('div'); face.className = 'face';
    if (a.color) face.style.background = a.color;
    if (dockTitle(id) === 'YouTube') face.classList.add('youtubeIcon');
    var src = iconURL(a);
    if (src) iconWithRetry(face, src, a.title, dockIcon);
    else letterFace(face, a.title);
    var check = document.createElement('div'); check.className = 'check'; check.textContent = '✓';
    var label = document.createElement('div'); label.className = 'label'; label.textContent = a.title;
    t.appendChild(face); t.appendChild(check); t.appendChild(label);
    return t;
  }
  function titleOf(id) { return (S.apps[id] || {}).title || id; }
  function dockTitle(id) {
    var title = titleOf(id);
    return id === 'youtube.leanback.v4' || /^com\.liskovsoft\.smarttubetv\b/i.test(id) ||
      /^smarttube\b|^youtube\s+add?[\s-]*free$/i.test(title)
      ? 'YouTube' : title;
  }
  var dockTiles = new Map();
  function dockTile(id) { return dockTiles.get(id); }
  function tileFor(old, id, dockIcon) {
    var app = S.apps[id];
    if (old && app && old.app.icon === app.icon && old.app.title === app.title && old.app.color === app.color) {
      old.app = app;
      return old;
    }
    return makeTile(id, dockIcon);
  }
  function renderDock() {
    var dock = $('dock'), next = new Map();
    var focusedId = S.focus && dock.contains(S.focus) ? S.focus.dataset.app : null;
    S.dock.forEach(function (id, i) {
      var t = tileFor(dockTiles.get(id), id, true);
      next.set(id, t);
      setText(t.querySelector('.label'), dockTitle(id));
      if (dock.children[i] !== t) dock.insertBefore(t, dock.children[i] || null);
    });
    dockTiles.forEach(function (tile, id) { if (next.get(id) !== tile) tile.remove(); });
    dockTiles = next;
    dockMetrics = null;
    var add = $('dockAdd');
    if (!S.dock.length) {
      if (!add) {
        add = document.createElement('div'); add.id = 'dockAdd'; add.className = 'f'; add.textContent = '+ Add apps';
        dock.appendChild(add);
      }
    } else if (add) add.remove();
    if (focusedId && dockTile(focusedId)) setFocus(dockTile(focusedId));
    else if (S.view === 'home' && !S.cc && !topLayer() && (!S.focus || !S.focus.isConnected)) focusDock();
    else if (S.view === 'home') scrollDock();
  }
  var dockMetrics = null;
  window.addEventListener('resize', function () { dockMetrics = drawerLayout = null; });
  function scrollDock() {
    var dock = $('dock'), bar = $('dockBar'), t = S.focus && dock.contains(S.focus) ? S.focus : null;
    // Both layouts pad the first tile by at least 24px. Initial focus needs no layout read.
    if (t && t === dock.firstElementChild) {
      dock.style.transform = 'translateX(0px)';
      S.dockOffset = 0;
      return;
    }
    // The focus scale affects the face only. Cache the track until its contents or theme change.
    if (!dockMetrics || dockMetrics.theme !== S.theme) {
      var view = bar.clientWidth;
      if (!view) return;
      dockMetrics = { theme: S.theme, view: view, width: dock.scrollWidth, tiles: new WeakMap() };
    }
    var off = S.dockOffset, metrics = dockMetrics;
    if (t) {
      var tile = metrics.tiles.get(t);
      if (!tile) {
        var left = t.offsetLeft;
        tile = { left: left, right: left + t.offsetWidth };
        metrics.tiles.set(t, tile);
      }
      if (tile.left + off < 24) off = 24 - tile.left;
      if (tile.right + off > metrics.view - 24) off = metrics.view - 24 - tile.right;
    }
    off = Math.max(Math.min(0, metrics.view - metrics.width), Math.min(0, off));
    var transform = 'translateX(' + off + 'px)';
    if (dock.style.transform !== transform) dock.style.transform = transform;
    S.dockOffset = off;
  }
  var gridApps, gridHidden, gridPicking;
  function renderAppGrid() {
    var g = $('appGrid'), hidden = window.Aurora.cfg.hiddenLauncherApps;
    if (gridApps === drawnApps && gridHidden === hidden && gridPicking === S.picking) return paintAppGrid();
    gridApps = drawnApps; gridHidden = hidden; gridPicking = S.picking;
    var had = S.focus && g.contains(S.focus), focused = had && S.focus.dataset.app;
    var existing = new Map(), pinned = new Set(S.dock), excluded = new Set(hidden);
    var stores = [], apps = [], fragment = document.createDocumentFragment(), restore = null;
    g.querySelectorAll('.tile').forEach(function (t) { existing.set(t.dataset.app, t); });
    S.all.forEach(function (a) {
      if (!excluded.has(a.id)) (a.store || a.id === 'com.webos.app.discovery' ? stores : apps).push(a);
    });
    stores.concat(apps).forEach(function (a) {
      var t = tileFor(existing.get(a.id), a.id, false);
      t.classList.toggle('in', pinned.has(a.id));
      fragment.appendChild(t);
      if (a.id === focused) restore = t;
    });
    if (stores.length + apps.length < S.all.length && !S.picking) {
      var manage = document.createElement('button');
      manage.className = 'btn f hiddenAppsButton'; manage.textContent = 'Hidden apps';
      manage.run = function () { hook('hiddenApps'); };
      fragment.appendChild(manage);
    }
    g.textContent = ''; g.appendChild(fragment);
    if (had) setFocus(restore || g.querySelector('.f') || activeTab());
  }
  function paintAppGrid() {
    var pinned = new Set(S.dock);
    $('appGrid').querySelectorAll('.tile').forEach(function (t) { t.classList.toggle('in', pinned.has(t.dataset.app)); });
  }
  function saveDock() {
    dockRevision++; drawnDock = JSON.stringify(S.dock);
    store('dock', S.dock);
    if (!direct) api('/dock', { dock: S.dock }).catch(function () {});
  }
  function toggleDock(id) {
    var i = S.dock.indexOf(id);
    if (i >= 0) S.dock.splice(i, 1); else S.dock.push(id);
    saveDock(); renderDock(); paintAppGrid();
    toast((i >= 0 ? 'Removed ' : 'Added ') + titleOf(id));
  }

  /* ------------------------------------------------------------ HDMI shortcuts */
  var KIND_NAMES = { ps5: 'PS5', pc: 'PC', streamer: 'Streamer' };
  var KIND_CHOICES = [['ps5', 'PS5'], ['pc', 'PC'], ['streamer', 'Streamer'], ['tv', 'TV’s own icon'], ['hdmi', 'HDMI'], ['auto', 'Automatic']];
  function inputById(id) { return S.inputs.find(function (x) { return x.id === id; }); }
  function inputName(i) { return KIND_NAMES[i.shown] || i.label || 'HDMI ' + i.port; }
  function inputChip(id) { return all('#hdmiRow .hdmi').find(function (c) { return c.dataset.input === id; }); }
  // picture for a shortcut: your own image file, else the TV's icon (when chosen), else Aurora's drawing
  function inputIcon(i, box) {
    var drawn = KIND_ICONS[i.shown] || KIND_ICONS.hdmi;
    var src = S.logos[i.shown] || (i.shown === 'tv' ? i.tvIcon : '');
    if (!src || typeof src !== 'string') { box.innerHTML = drawn; return; }
    var img = document.createElement('img'); img.alt = ''; img.src = src.charAt(0) === '/' ? API + src : src;
    img.onerror = function () { box.innerHTML = drawn; };
    box.appendChild(img);
  }
  function renderInputs() {
    if (OVERLAY) return;
    var row = $('hdmiRow');
    var had = S.focus && row.contains(S.focus) ? S.focus.dataset.input : null;
    row.innerHTML = '';
    S.inputs.filter(function (i) { return /^com\.webos\.app\.hdmi[1-3]$/.test(i.id); }).forEach(function (i) {
      var c = document.createElement('div'); c.className = 'hdmi f'; c.dataset.input = i.id;
      var ico = document.createElement('div'); ico.className = 'ico'; inputIcon(i, ico);
      var txt = document.createElement('div'); txt.className = 'txt';
      var name = document.createElement('div'); name.className = 'name'; name.textContent = inputName(i);
      var port = document.createElement('div'); port.className = 'port'; port.textContent = 'HDMI ' + i.port;
      var state = inputState(i);
      if (state !== 'unplugged' && state !== 'unknown') {
        var dot = document.createElement('span');
        dot.className = 'dot' + (state === 'off' || state === 'no-signal' ? ' off' : '');
        dot.title = INPUT_STATES[state]; dot.setAttribute('aria-label', dot.title);
        port.appendChild(dot);
      }
      txt.appendChild(name); txt.appendChild(port); c.appendChild(ico); c.appendChild(txt); row.appendChild(c);
    });
    if (had) { var chip = inputChip(had); if (chip) setFocus(chip); else focusDock(); }
    if (glassURL && !OVERLAY) placeGlass();
  }
  var INPUT_STATES = { on: 'On', idle: 'Connected · display idle', off: 'Off', 'no-signal': 'No signal',
    unplugged: 'Unplugged', unknown: 'Status unavailable' };
  function inputState(input) {
    return input.deviceState || (input.connected === false ? 'unplugged' :
      input.signalActive === false ? 'no-signal' : input.connected === true ? 'on' : 'unknown');
  }
  function validInput(i) { return i && typeof i.id === 'string'; }
  function applyInputs(r) {
    if (!r || !Array.isArray(r.inputs)) return;
    var inputs = r.inputs.filter(validInput);
    var sig = JSON.stringify([inputs, r.logos || {}]);
    if (sig === inputsSignature) return;
    inputsSignature = sig;
    S.inputs = inputs; S.logos = r.logos || {};
    store('inputs', { inputs: S.inputs, logos: S.logos });
    renderInputs();
  }
  var inputsRead = null, inputsRevision = 0, inputsSignature = '';
  function loadInputs() {
    if (inputsRead) return inputsRead;
    var revision = inputsRevision;
    inputsRead = api('/inputs').then(function (r) { afterDrawer(function () {
      if (revision === inputsRevision && S.mode !== 'menu') applyInputs(r);
    }); }).catch(function () {}).then(function () { inputsRead = null; });
    return inputsRead;
  }
  function changeInput(change) {
    var revision = ++inputsRevision;
    return api('/inputs', change).then(function (r) { if (revision === inputsRevision) applyInputs(r); });
  }
  function openInputMenu(el) {
    var i = inputById(el.dataset.input); if (!i) return;
    var items = [{ k: 'open', t: 'Open', icon: MI.open }];
    KIND_CHOICES.forEach(function (c) {
      if (c[0] === 'tv' && !i.tvIcon) return;
      items.push({ k: 'kind', v: c[0], t: c[1] + (i.kind === c[0] ? '  ✓' : ''), icon: KIND_ICONS[c[0]] || KIND_ICONS.hdmi });
    });
    items.push({ t: 'Manage inputs', icon: UI.input, run: function () { hook('inputMenu', true); } });
    S.menuInput = i.id;
    showMenu(el, 'HDMI ' + i.port, items);
  }

  /* ------------------------------------------------------------ launching */
  function appAllowed(id) {
    return id !== 'com.webos.app.livetv' || (window.Aurora && window.Aurora.cfg && window.Aurora.cfg.blockLiveTv === false);
  }
  // resolves true when webOS accepted the launch
  function tryLaunch(id, params, returnToPc) {
    if (!appAllowed(id)) return Promise.resolve(false);
    // A PC player launch without a title names itself, so the TV cannot replay the last title's Play link
    // (aurorad's launch() does the same for requests that go through it).
    if (id === PLEX_APP && !(params && params.plex)) {
      params = Object.assign({}, params, { aurora: Object.assign({ resume: true }, params && params.aurora) });
    }
    var viaLuna = function () {
      return luna('luna://com.webos.applicationManager/launch', { id: id, params: params || {} })
        .then(function (r) { return r.returnValue === true; });
    };
    if (direct) return viaLuna();
    var body = { id: id, params: params };
    if (returnToPc) body.returnToPc = true;
    return api('/launch', body).then(function (r) { return !!r && r.returnValue === true; }, viaLuna);
  }
  function launchFirst(ids, name) {
    tryLaunch(ids[0]).then(function (ok) {
      if (ok) return;
      if (ids.length > 1) return launchFirst(ids.slice(1), name);
      toast('Could not open ' + name);
    });
  }
  var recentLaunchId = '', recentLaunchAt = 0;
  function launch(id) {
    var now = Date.now();
    if (id === recentLaunchId && now - recentLaunchAt < 450) return;
    recentLaunchId = id; recentLaunchAt = now;
    launchFirst([id], titleOf(id));
  }
  var openingPlex = false;
  function openNativePlex(params, returnToPc) {
    if (openingPlex) return;
    openingPlex = true;
    function launched(ok) {
      openingPlex = false;
      if (!ok) toast('Could not open PC player');
      return ok;
    }
    return tryLaunch(PLEX_APP, params, returnToPc).then(launched, function () { return launched(false); });
  }
  function prefersThemedPc() {
    return window.Aurora && window.Aurora.cfg && window.Aurora.cfg.pcAppearance === 'previous';
  }
  function preparePc() {
    return Promise.all([loadAsset('pc-appearance.css'), loadAsset('pc-catalog.js')]);
  }
  /* 2.5.3: which PC submenu to open is the saved PC appearance. Until the backend's settings are in (a page that has just
     started, the overlay app with its own empty cache) the default ("native") used to open the PC player's own menu now
     and then instead of Aurora's PC submenu. The choice waits for the settings now (at most 2.5 s). */
  function knownPcChoice() {
    var A = window.Aurora;
    if (A.cfgLoaded || direct) return Promise.resolve();
    return A.readSettings();
  }
  function openPlex(resume) {
    var id = ++actionId, parent = topLayer(), drawer = S.cc, view = S.view;
    return knownPcChoice().then(function () {
      if (id === actionId && parent === topLayer() && drawer === S.cc && view === S.view) return openPcChoice(resume);
    });
  }
  function openPcChoice(resume) {
    if (!prefersThemedPc() || OVERLAY) return openNativePlex();
    if (S.view !== 'plex') showView('plex', true, resume === true);
    if (resume === true && window.Aurora.pcCatalog) return window.Aurora.pcCatalog.resume();
    if (window.Aurora.pcCatalog) return window.Aurora.pcCatalog.open();
    var view = $('viewPlex');
    view.textContent = '';
    // A catalog script that did not load is asked for again once; the PC player's own menu is no longer opened in its
    // place (2.5.3: the owner wants Aurora's PC submenu only, without the player's menu in between).
    return preparePc().catch(function () {
      return new Promise(function (r) { setTimeout(r, 800); }).then(preparePc);
    }).then(function () {
      if (S.view === 'plex') window.Aurora.pcCatalog.open();
    }).catch(function () {
      if (S.view === 'plex') { showView('home', false, true); toast('Could not open the PC submenu. Try again.'); }
    });
  }
  // Share a load even when two actions arrive before the first script executes. Failed loads can be retried.
  var assets = Object.create(null), actionId = 0;
  function loadAsset(name) {
    if (assets[name]) return assets[name];
    assets[name] = new Promise(function (resolve, reject) {
      var css = /\.css$/.test(name), node = document.createElement(css ? 'link' : 'script');
      if (css) { node.rel = 'stylesheet'; node.href = name; }
      else { node.async = false; node.src = name; }
      node.onload = function () { resolve(); };
      node.onerror = function () { delete assets[name]; node.remove(); reject(new Error('Could not load ' + name)); };
      document.head.appendChild(node);
    });
    return assets[name];
  }
  function lazyHook(name, script, style) {
    HOOKS[name] = function pending(a, b) {
      var id = ++actionId, parent = topLayer(), drawer = S.cc, view = S.view;
      return Promise.all([loadAsset(script), style && loadAsset(style)]).then(function () {
        if (id !== actionId || parent !== topLayer() || drawer !== S.cc || view !== S.view) return;
        if (style && window.Aurora.settingsScreens) Object.assign(HOOKS, window.Aurora.settingsScreens);
        if (HOOKS[name] === pending) throw new Error('Missing ' + name);
        return hook(name, a, b);
      }).catch(function () { if (id === actionId) toast('Could not open this screen. Try again.'); });
    };
  }
  if (!OVERLAY) {
    lazyHook('search', 'media.js');
    lazyHook('cinema', 'media.js');
  }
  // The catalog assets load only when the viewer opens one of these tabs.
  var openingTv = false;
  function openCatalog(kind, initialId, episode, season, section, returnToScarlet, detailsOnly) {
    var anime = kind === 'anime', mode = window.Aurora.cfg[kind + 'Tab'];
    if (mode === 'app') {
      var name = anime ? 'ReAnime' : 'ReWatched';
      return tryLaunch('io.github.kurrokin.' + name.toLowerCase()).then(function (ok) {
        if (!ok) toast('Could not open ' + name + '. Choose Integrated in Launcher settings.');
      }, function () { toast('Could not open ' + name); });
    }
    if (!anime && ['browser', 'livetv'].includes(mode)) return openTv(mode);
    var id = ++actionId;
    return Promise.all([loadAsset('catalog.js'),window.Aurora.prepareCatalog?.(kind)]).then(function () {
      if (id === actionId && !S.cc && !topLayer()) window.Aurora.openCatalog(kind, initialId, episode, season, section, returnToScarlet, detailsOnly);
    }).catch(function () { toast('Could not load ' + (anime ? 'Anime' : 'TV')); });
  }
  function openTv(mode) {
    if (openingTv) return;
    var live = mode === 'livetv';
    // blockLiveTv (config.json) blocks Live TV in the system: say so instead of a launch that cannot work
    if (live && !appAllowed('com.webos.app.livetv')) { toast('Live TV is blocked on this TV'); return; }
    openingTv = true;
    function launched(ok) {
      openingTv = false;
      if (!ok) toast(live ? 'Could not open Live TV' : 'Could not open Watched in the web browser');
    }
    (live ? tryLaunch('com.webos.app.livetv') :
      tryLaunch('com.webos.app.browser', { target: 'https://watched.cx/tvui' }))
      .then(launched, function () { launched(false); });
  }
  function pulse(el) {
    var face = el && el.querySelector('.face');
    if (face && face.animate) face.animate([{ transform: 'scale(1)' }, { transform: 'scale(.92)' }, { transform: 'scale(1)' }],
      { duration: 260, easing: 'ease-out' });
  }

  /* ------------------------------------------------------------ focus */
  // Only the full-screen card grids glide. Their destination stays visible on
  // repeat while a pointer wheel or a view change immediately takes ownership.
  var gridMotion = null;
  function stopGridMotion() {
    if (!gridMotion) return;
    cancelAnimationFrame(gridMotion.frame); gridMotion = null;
  }
  function scrollGrid(wrap, top, bottom) {
    // Own each frame for Apps, Wallpapers and every themed PC library.
    if (wrap.style.scrollBehavior !== 'auto') wrap.style.scrollBehavior = 'auto';
    var start = wrap.scrollTop, height = wrap.clientHeight;
    var active = gridMotion && gridMotion.wrap === wrap;
    var dest = active ? gridMotion.dest : start;
    if (top - 24 < dest) dest = Math.max(0, top - 24);
    else if (bottom + 24 > dest + height) dest = bottom + 24 - height;
    if (wrap.scrollHeight) dest = Math.min(dest, Math.max(0, wrap.scrollHeight - height));
    if (dest === start || !height || reducedMotion()) {
      stopGridMotion();
      if (dest !== start) wrap.scrollTop = dest;
      return;
    }
    if (active) {
      if (gridMotion.last !== start) gridMotion.pos = gridMotion.last = start;
      gridMotion.dest = dest; return;
    }
    stopGridMotion();
    var run = gridMotion = { wrap: wrap, dest: dest, time: performance.now(), pos: start, last: start };
    function tick(now) {
      if (run !== gridMotion) return;
      if (!wrap.isConnected || document.hidden) { gridMotion = null; wrap.scrollTop = run.dest; return; }
      run.pos += (run.dest - run.pos) * (1 - Math.exp(-.027 * Math.min(60, Math.max(0, now - run.time))));
      run.time = now;
      if (Math.abs(run.dest - run.pos) < .65) { gridMotion = null; wrap.scrollTop = run.dest; return; }
      var next = Math.round(run.pos);
      if (next !== run.last) wrap.scrollTop = run.last = next;
      run.frame = requestAnimationFrame(tick);
    }
    run.frame = requestAnimationFrame(tick);
  }
  function setFocus(el) {
    var inDrawer = el && S.cc && $('cc').contains(el);
    if (wallpaperAdjusting && el !== $('ccWallpaperCycle')) adjustWallpaper(false);
    var layer = topLayer(), custom = el && layer && layer.onFocus && layer.el.contains(el);
    if (custom && S.focus === el) return;
    if (S.focus && S.focus !== el) S.focus.classList.remove('focus');
    S.focus = el || null;
    if (!el) return;
    el.classList.add('focus');
    if (inDrawer) {
      // Commit focus and hint before the single measurement of the closed drawer.
      ccHint(el.dataset.act);
      var drawer = $('cc'), rect = drawerLayout && drawerLayout.rects.get(el);
      var y = rect ? rect.top : el.offsetTop, h = rect ? rect.height : el.offsetHeight;
      var scroll = drawer.scrollTop, height = drawer.clientHeight;
      if (y < scroll + 12) drawer.scrollTop = y - 12;
      else if (y + h > scroll + height - 12) drawer.scrollTop = y + h + 12 - height;
      return;
    }
    if (custom) { layer.onFocus(el); return; }
    var strip = el.closest('.hscroll');
    if (strip) {                                  // keep the focused card inside its horizontal row
      var left = el.offsetLeft, right = left + el.offsetWidth;
      if (left - 30 < strip.scrollLeft) strip.scrollLeft = Math.max(0, left - 30);
      else if (right + 30 > strip.scrollLeft + strip.clientWidth) strip.scrollLeft = right + 30 - strip.clientWidth;
    }
    if (el.onFocused) el.onFocused(el);
    var inDock = $('dock').contains(el);
    if (inDock && el.dataset.app) S.lastDock = el.dataset.app;
    setText($('focusTitle'), inDock && el.dataset.app ? dockTitle(el.dataset.app) : '');
    if (inDock) scrollDock();
    var wrap = el.closest('.gridWrap');
    if (wrap) {                                        // keep the focused grid item on screen
      var top = el.offsetTop, bottom = top + el.offsetHeight;
      if (wrap.classList.contains('pcPosters') || el.parentElement &&
          (el.parentElement.id === 'appGrid' || el.parentElement.id === 'wallGrid')) return scrollGrid(wrap, top, bottom);
      if (top - 24 < wrap.scrollTop) wrap.scrollTop = Math.max(0, top - 24);
      else if (bottom + 24 > wrap.scrollTop + wrap.clientHeight) wrap.scrollTop = bottom + 24 - wrap.clientHeight;
    }
  }
  function focusDock() { setFocus(dockTile(S.lastDock) || $('dock').firstElementChild); }
  // the element "above" a view: the current tab
  function activeTab() { return document.querySelector('#tabs .tab.f[data-view="' + S.view + '"]') ||
    document.querySelector('#tabs .tab[data-view="home"]'); }
  var VIEW_IDS = { home: 'viewHome', apps: 'viewApps', walls: 'viewWalls', plex: 'viewPlex' };
  var OPTIONAL_TABS = [['plex', 'PC'], ['tv', 'TV'], ['anime', 'Anime'], ['apps', 'Apps'], ['walls', 'Wallpapers']];
  function renderTabs(hidden) {
    hidden = Array.isArray(hidden) ? hidden : [];
    OPTIONAL_TABS.forEach(function (item) {
      var tab = $(item[0] + 'Tab') || document.querySelector('#tabs [data-view="' + item[0] + '"]');
      var show = hidden.indexOf(item[0]) < 0;
      tab.classList.toggle('hidden', !show); tab.classList.toggle('f', show);
      if (!show && S.focus === tab) setFocus(document.querySelector('#tabs [data-view="home"]'));
    });
  }
  function viewEl() { return $(VIEW_IDS[S.view] || 'viewHome'); }
  function focusFirstInView() {
    if (S.view === 'home') return focusDock();
    setFocus(hook('firstInView', S.view) || viewEl().querySelector('.f') || activeTab());
  }
  // nearest focusable element in a direction, judged by on-screen rectangles
  function nearest(from, list, dir, rects) {
    var a = rects ? rects.get(from) : from.getBoundingClientRect(), best = null, bestScore = Infinity;
    var horiz = dir === 'left' || dir === 'right', sign = dir === 'left' || dir === 'up' ? -1 : 1;
    list.forEach(function (el) {
      if (el === from) return;
      var b = rects ? rects.get(el) : el.getBoundingClientRect();
      if (!b.width && !b.height) return;                // not displayed
      var main = sign * (horiz ? (b.left + b.right - a.left - a.right) : (b.top + b.bottom - a.top - a.bottom)) / 2;
      // must start beyond the current element's edge in that direction
      var beyond = dir === 'left' ? b.right <= a.left + 4 : dir === 'right' ? b.left >= a.right - 4 :
        dir === 'up' ? b.bottom <= a.top + 4 : b.top >= a.bottom - 4;
      if (!beyond || main <= 0) return;
      var gap = horiz ? Math.max(0, b.top - a.bottom, a.top - b.bottom) : Math.max(0, b.left - a.right, a.left - b.right);
      var centers = Math.abs(horiz ? (b.top + b.bottom - a.top - a.bottom) : (b.left + b.right - a.left - a.right)) / 2;
      var score = main + gap * 3 + centers * 0.3;
      score += horiz ? b.top * 0.05 : b.left * 0.05;  // two equally good targets: take the upper / left one
      if (score < bestScore) { bestScore = score; best = el; }
    });
    return best;
  }
  // In uniform tracks the adjacent card wins the same spatial score as a full scan.
  // Keep the original scorer for row ends, partial rows, headers and irregular controls.
  function gridNeighbor(f, dir) {
    var grid = f.parentElement;
    if (!grid) return null;
    var pc = grid.classList && grid.classList.contains('posters');
    if (!pc && grid.id !== 'appGrid' && grid.id !== 'wallGrid') return null;
    // PC layouts use 6, 7, 8 or 10 columns. The library creates a new
    // grid on a theme change, so one computed read serves all repeats.
    if (pc && !grid.pcColumns) {
      var tracks = getComputedStyle(grid).gridTemplateColumns;
      if (!tracks || tracks === 'none') return null;
      grid.pcColumns = tracks.trim().split(/\s+/).length;
    }
    var horizontal = dir === 'left' || dir === 'right';
    var count = horizontal ? 1 : pc ? grid.pcColumns : grid.id === 'wallGrid' ? 4 : S.theme === 'glass' ? 6 : 8;
    var step = dir === 'left' || dir === 'up' ? 'previousElementSibling' : 'nextElementSibling';
    var next = f;
    for (var i = 0; i < count; i++) { next = next[step]; if (!next) return null; }
    if (!next.matches(pc ? '.poster.f' : '.tile.f,.wall.f')) return null;
    if (horizontal ? next.offsetTop !== f.offsetTop : next.offsetLeft !== f.offsetLeft) return null;
    return next;
  }
  function navigate(dir) {
    var f = S.focus, L = topLayer();
    if (!f || !f.isConnected) return L ? setFocus(L.el.querySelector('.f')) : S.cc ? setFocus($('cc').querySelector('.f')) : focusFirstInView();
    var target = null;
    if (L) target = nearest(f, all('.f', L.el), dir);
    else if (S.cc) {
      // Drawer controls have fixed sizes. Offsets ignore both the slide and the focused tile's scale.
      if (!drawerLayout) {
        var nodes = all('#cc .f'), rects = new Map();
        nodes.forEach(function (node) {
          var left = node.offsetLeft, top = node.offsetTop, width = node.offsetWidth, height = node.offsetHeight;
          rects.set(node, { left: left, top: top, right: left + width, bottom: top + height, width: width, height: height });
        });
        drawerLayout = { nodes: nodes, rects: rects };
      }
      if (drawerLayout.rects.has(f)) target = nearest(f, drawerLayout.nodes, dir, drawerLayout.rects);
      else target = $('cc').querySelector('.ccRound .f') || $('cc').querySelector('.f');
    }
    else if ($('dock').contains(f)) {
      if (dir === 'left') target = f.previousElementSibling;
      else if (dir === 'right') target = f.nextElementSibling;
      else if (dir === 'up') {
        if ($('hdmiRow').firstElementChild) target = nearest(f, all('#hdmiRow .f'), 'up') || $('hdmiRow').firstElementChild;
        else if (!hook('upFromHome')) target = activeTab();
      } else if (dir === 'down' && S.theme === 'glass') return showView('apps');    // slide to the app grid
    } else if ($('hdmiRow').contains(f)) {
      if (dir === 'left') target = f.previousElementSibling;
      else if (dir === 'right') target = f.nextElementSibling;
      else if (dir === 'up') { if (!hook('upFromHome')) target = activeTab(); }
      else return focusDock();
    } else if (f.closest('#top')) {
      if (dir === 'down') return focusFirstInView();
      target = nearest(f, all('#top .f'), dir);
    } else {
      target = gridNeighbor(f, dir) || nearest(f, all('.f', viewEl()), dir);
      if (!target && dir === 'up') {
        if (S.theme === 'glass' && S.view === 'apps' && !S.picking) return showView('home');
        target = activeTab();
      }
    }
    if (target) setFocus(target);
  }

  /* ------------------------------------------------------------ layers (pop-up screens) */
  /* Quick Settings opened over a screen (the TV submenu, a player, settings) leaves that screen where it is: the drawer lies
   * on top of it (body.ccOver puts #layers under #cc), takes the keys, and BACK or the Settings button closes only the
   * drawer. A panel opened from the drawer is a new layer above it again. ccBase is the number of layers under the open
   * drawer (-1 when it is closed). Before 2.5.1 the Settings button closed every screen first and left the viewer on Home. */
  var ccBase = -1;
  function ccOnTop() { return S.cc && ccBase >= 0 && S.layers.length <= ccBase; }
  function syncCcStack() {
    if (ccBase > S.layers.length) ccBase = S.layers.length;
    document.body.classList.toggle('ccOver', ccOnTop() && S.layers.length > 0);
    // A local catalog has its own focused document. Return key ownership to the
    // launcher while another layer or Quick Settings is in front.
    var catalog = S.layers[0];
    if (catalog && catalog.syncFocus) catalog.syncFocus(topLayer() === catalog);
  }
  function topLayer() { return ccOnTop() ? undefined : S.layers[S.layers.length - 1]; }
  // L = { el, first?: selector, onKey?(dir) -> handled, onBack?() -> handled, onClose?(), onChar?(c) }
  /* A new screen is added invisible ("pre") and starts sliding in two frames later, once the browser has laid it out and
   * drawn it once. Started in the same frame as the insertion (a CSS animation), the first frames of the slide were spent
   * on that work and were dropped, which looked choppy on the TV. */
  function pushLayer(L) {
    closeMenu(); hint('');
    if (L.el.leaveTimer) { clearTimeout(L.el.leaveTimer); L.el.leaveTimer = 0; L.el.classList.remove('leaving'); }
    L.prev = S.focus;
    S.layers.push(L);
    syncCcStack();
    if (L.instant) {                       // no slide (Recently opened straight after coming from another app)
      $('layers').appendChild(L.el); if (glassURL) placeGlass();
      setFocus((L.first && L.el.querySelector(L.first)) || L.el.querySelector('.f'));
      return L;
    }
    L.el.classList.add('pre', 'entering');
    $('layers').appendChild(L.el); if (glassURL) placeGlass();
    setFocus((L.first && L.el.querySelector(L.first)) || L.el.querySelector('.f'));
    requestAnimationFrame(function () {
      requestAnimationFrame(function () {
        L.el.classList.remove('pre');
        setTimeout(function () { L.el.classList.remove('entering'); }, 450);   // drops the layer hint once in place
      });
    });
    return L;
  }
  function popLayer(L) {
    var i = L ? S.layers.indexOf(L) : S.layers.length - 1;
    if (i < 0) return;
    var gone = S.layers.splice(i), bottom = gone[0];
    syncCcStack();
    gone.reverse().forEach(function (x) { leave(x); if (x.onClose) x.onClose(); });
    var t = topLayer();
    if (bottom.prev && bottom.prev.isConnected && reachable(bottom.prev)) setFocus(bottom.prev);
    else if (t) setFocus(t.el.querySelector('.f'));
    else if (S.cc) setFocus(S.focus && S.focus.isConnected && $('cc').contains(S.focus) ? S.focus : $('cc').querySelector('.f'));
    else if (OVERLAY) setFocus(null);
    else focusFirstInView();
  }
  /* A closed panel, dialog or settings screen fades and slides out (themes.css .leaving) instead of vanishing; it is no
   * longer a layer, so it takes no focus or pointer while it goes. Players and the overlay app close at once. */
  // Creating the query eagerly forces a full layout before the overlay controls even exist on webOS.
  var motionQuery;
  function reducedMotion() {
    if (!motionQuery && window.matchMedia) motionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
    return !!(motionQuery && motionQuery.matches);
  }
  function leave(L) {
    var node = L.el;
    if (OVERLAY || L.instant || document.hidden || reducedMotion() || node.classList.contains('pre') ||
        !node.matches('.panel, .backdrop, .settings, .recentsGlass, .recentsClassic, .shelf')) return node.remove();
    node.classList.add('leaving');
    node.leaveTimer = setTimeout(function () { node.leaveTimer = 0; node.classList.remove('leaving'); node.remove(); }, 180);
  }
  function closeLayers() { if (S.layers.length) popLayer(S.layers[0]); }
  function reachable(el) { var L = topLayer(); return L ? L.el.contains(el) : (!S.cc || !!el.closest('#cc')); }

  /* ------------------------------------------------------------ views */
  function showView(v, keepFocus, instant) {
    stopGridMotion();
    if (!VIEW_IDS[v]) v = 'home';
    var changed = S.view !== v;
    S.view = v;
    if (v !== 'plex') S.pcFromScarlet = false;
    if (v !== 'apps' && S.picking) { S.picking = false; hint(''); }
    Object.keys(VIEW_IDS).forEach(function (name) {
      var el = $(VIEW_IDS[name]);
      if (!el) return;
      el.classList.toggle('hidden', name !== v);
      // a short slide-in for the view that appears (transform + opacity only: composited, no layout)
      if (changed) el.classList.toggle('enter', name === v && !instant && !reducedMotion());
    });
    document.body.dataset.view = v;
    all('#tabs .tab').forEach(function (t) { t.classList.toggle('on', t.dataset.view === v); });
    if (v === 'apps') { renderAppGrid(); $('viewApps').querySelector('.gridWrap').scrollTop = 0; }
    if (v === 'walls') {
      if (!$('wallRefresh').run) prepareWallFilters();
      renderWalls(); loadWalls();
    }
    else clearTimeout(wallPoll);
    if (v === 'home' && keepFocus) scrollDock();
    hook('view', v);
    placeGlass();
    if (!keepFocus) focusFirstInView();
  }
  function startPicking() {
    S.picking = true;
    showView('apps');
    hint('OK adds or removes an app  ·  BACK when done');
  }
  function goBack() {
    if (S.view === 'plex' && S.pcFromScarlet) {
      S.pcFromScarlet = false;
      showView('home', false, true);
      return tryLaunch('com.aurora.scarlet').catch(function () {});
    }
    if (S.view !== 'home') return showView('home');
    hook('openRecents');
  }

  /* ------------------------------------------------------------ control center */
  var CC_HINTS = {
    cinema: 'Dim the TV and get help picking something', wifi: 'Wi-Fi on and off, networks', dnd: 'Silence notifications',
    bluetooth: 'Connect or disconnect a device', sleep: 'Choose when the TV turns off', brightness: '◀ ▶ changes the brightness',
    wallpaper: 'Random wallpaper · hold for the gallery or to move', screenOff: 'Screen off', profile: 'Profiles',
    wallpaperCycle: 'OK to adjust the wallpaper',
    search: 'Search movies and shows', input: 'Inputs', picture: 'Picture mode', apps: 'All apps', volume: 'Sound',
    screensaver: 'Toggle fireworks · hold for speed settings', eco: 'Eco, pressed again Cinema', recent: 'Recently opened apps',
    settings: 'TV settings', plex: 'Your PC library', aurora: 'Launcher settings: theme and features',
    game: 'Game Optimizer on / off', dashboard: 'Open Game Dashboard', soundbar: 'Soundbar power',
    plexSync: 'Sync PC: scan the libraries for new files',
    pictureCycle: '◀ ▶ changes picture mode · OK opens picture settings',
    pixelCleaning: 'Pixel Cleaning', pixelCleaningBig: 'Run Pixel Cleaning',
    uiDim: 'Menus at 50 %, YouTube too · GREEN held: 30, 50, 100 %'
  };
  // the second line under each button says it can be moved (hold OK)
  var CC_MOVABLE = ' · hold OK to move';
  function ccHintFor(act) {
    if (CC_FEATURES[act]) return CC_FEATURES[act][0] + ' · ' + connectionHint(act) + CC_MOVABLE;
    var h = CC_HINTS[act] || '';
    // Pixel Cleaning (2.5.4): when it last completed, from the TV's own record (aurorad /pixel-cleaning)
    if (act === 'pixelCleaning' || act === 'pixelCleaningBig') h += ' · ' + pixelLastRun();
    return h && h.indexOf('hold') < 0 && act !== 'brightness' && act !== 'screenOff' && act !== 'profile' ? h + CC_MOVABLE : h;
  }
  function ccHint(act) {
    if (S.mode === 'ccmove') return;
    setText($('ccHint'), act === 'wallpaperCycle' && wallpaperAdjusting ?
      '◀ ▶ changes wallpaper · OK opens gallery · Back cancels adjustment' : ccHintFor(act));
  }
  var wallpaperAdjusting = false;
  function adjustWallpaper(on) {
    wallpaperAdjusting = on;
    $('ccWallpaperCycle').classList.toggle('wallpaperAdjusting', on);
    $('ccWallpaperHint').textContent = on ? 'OK for gallery' : 'OK to adjust';
    if (S.focus === $('ccWallpaperCycle')) ccHint('wallpaperCycle');
  }
  // Keep service reads and the resulting paints outside the slide. On the C4 the calls
  // spin up several luna-send processes, competing with the first frames after resume.
  var ccReturn = null, drawerMoving = false, drawerTimer = 0, slideStarted = 0;
  var drawerWrites = [], drawerCloseApp = false, drawerWaiting = false, drawerLayout = null;
  var parkDrawer = false, hideGuard = 0, drawerRequestedAt = 0;
  function dismissDrawer(requestedAt) {
    parkDrawer = OVERLAY && !drawerWaiting && !document.hidden && !ccFrom;
    closeCC(false, requestedAt);
  }
  function dismissPicker() {
    if (OVERLAY && !S.layers.length && !S.cc) leaveOverlay(true);
  }
  function leaveOverlay(reuse) {
    // Reuse the window on ordinary drawer/picker dismissal. Selecting an input or app still exits.
    if (reuse && !document.hidden && window.PalmSystem && typeof window.PalmSystem.hide === 'function') {
      try {
        hideGuard = setTimeout(function () {
          if (!document.hidden && !S.cc && !topLayer() && S.mode === 'nav') endOverlay();
        }, 400);
        if (window.PalmSystem.hide() !== false) return;
      } catch (e) { /* webOS versions without hide support close normally */ }
      clearTimeout(hideGuard);
    }
    endOverlay();
  }
  function afterDrawer(run) {
    if (drawerMoving) drawerWrites.push(run);
    else run();
  }
  function firstDrawerControl() {
    var drawer = $('cc');
    return drawer.querySelector('.ccRound .f') || drawer.querySelector('.f');
  }
  function applyDrawerSettings(run) {
    // On a first overlay launch the saved layout can arrive before webOS reveals the window.
    if (!drawerWaiting) return afterDrawer(run);
    run();
    if (ccOnTop() && S.mode === 'nav') setFocus(firstDrawerControl());
  }
  /* The drawer's last values (2.6.5, Layoutc): painted back before its first open in a fresh page, so the first frame
     shows what Quick Settings will show instead of placeholders that change during the TV's slow first second. */
  var CC_TEXT = ['ccPictureMode', 'ccNet', 'ccSleep', 'ccDashboardState', 'ccPixelActivated', 'ccPixelFinished', 'ccTemp', 'ccBrightVal'];
  function saveCcText() {
    var o = {}; CC_TEXT.forEach(function (id) { var n = $(id); if (n) o[id] = n.textContent; }); store('ccText', o);
  }
  function restoreCcText() {
    var o = load('ccText', null); if (!o) return;
    CC_TEXT.forEach(function (id) { var n = $(id); if (n && typeof o[id] === 'string' && o[id]) setText(n, o[id]); });
    var b = parseInt(($('ccBrightVal') || {}).textContent, 10);
    if (!isNaN(b) && $('ccBrightFill')) $('ccBrightFill').style.transform = 'scaleX(' + b / 100 + ')';
  }
  function finishDrawer() {
    if (!drawerMoving || drawerWaiting) return;
    clearTimeout(drawerTimer);
    drawerMoving = false;
    if (!S.cc) saveCcText();
    syncCcStack();
    var writes = drawerWrites; drawerWrites = [];
    // Never let a late status update strand a transparent window over the app underneath.
    if (drawerCloseApp && !S.cc && S.mode !== 'fireworks' && !topLayer()) {
      var retain = parkDrawer;
      parkDrawer = false;
      leaveOverlay(retain);
      // The next open reuses the model. Apply pending settings after handing the window back.
      if (!retain) return;
    }
    writes.forEach(function (run) {
      try { run(); }
      catch (err) { reportLauncher('error', 'drawer update: ' + (err && err.message || err)); }
    });
    flushWallpaper();
  }
  $('cc').addEventListener('transitionend', function (e) {
    if (e.target === $('cc') && e.propertyName === 'transform' && e.timeStamp >= slideStarted) finishDrawer();
  });
  function slideDrawer(open) {
    drawerWaiting = false;
    clearTimeout(drawerTimer);
    slideStarted = performance.now();
    // After resuming the overlay the C4 may present one frame and then stall for
    // a second, even for a timely relaunch. Use the native window show/hide there.
    // Home stays live and can slide unless the launch is already overdue.
    var instant = OVERLAY || (drawerRequestedAt && Date.now() - drawerRequestedAt >= (open ? 150 : 100));
    var drawer = $('cc');
    drawer.classList.toggle('instantDrawer', !!instant);
    drawer.classList.toggle('hidden', !open);
    // webOS may suspend the window or skip the transition on a very quick second press.
    if (document.hidden || (instant && !open) || reducedMotion()) finishDrawer();
    else drawerTimer = setTimeout(finishDrawer, instant ? 100 : open ? 290 : 210);
  }
  function revealDrawer() {
    if (!document.hidden && drawerWaiting && S.cc) slideDrawer(true);
  }
  // Share the opening read, never later polls or updates. Older backends and cold
  // services fall back to the individual routes without blocking the other tiles.
  function drawerRead(opening, key, path, timeout) {
    if (!opening || !opening.data) return api(path, null, timeout);
    return opening.data.then(function (data) { return data[key] || api(path, null, timeout); });
  }
  function openCC(requestedAt, relaunch) {
    if (S.cc) return;
    drawerRequestedAt = typeof requestedAt === 'number' ? requestedAt : 0;
    parkDrawer = false;
    clearTimeout(hideGuard);
    if (OVERLAY) { if (screenGlassOn()) inputGlass(); else discardScreenGlass(); }
    if (!$('cc').classList.contains('prepared')) restoreCcText();
    hook('prepareCC');
    if (!$('hint').classList.contains('hidden')) hint('');
    clearTimeout(drawerTimer);
    ccReturn = S.focus;
    S.cc = true; drawerMoving = true; drawerCloseApp = false;
    ccBase = S.layers.length; syncCcStack();
    setFocus(firstDrawerControl());
    // Focus has already laid out the closed drawer. Start now or as soon as webOS reveals the window.
    if (OVERLAY && document.hidden && !reducedMotion()) drawerWaiting = true;
    else slideDrawer(true);
    function readTiles() {
      if (!S.cc) return;
      var opening;
      if (OVERLAY) {
        var path = '/drawer?open=' + handledT + (pixelButton() ? '&pixel=1' : '');
        opening = { data: api(path, null, 1200).catch(function () { return {}; }) };
        if (relaunch) window.Aurora.readSettings(opening.data);
      }
      refreshPicture(opening);
      refreshStatus(opening);
      refreshConnectionFeatures(opening);
      refreshPixelCleaning(opening);
    }
    // On HDMI the cached reply can travel while the window wakes. Tile painters
    // already wait for the drawer. Home still defers all reads until its slide ends.
    if (OVERLAY) readTiles(); else afterDrawer(readTiles);
  }
  /* Your own order for the control center: hold OK on a tile or a round button, pick Move, then the arrows move it within
   * its group and OK (or BACK) puts it down. The order is kept in the backend's settings (ccOrder) by features.js. */
  var ccMoving = null;
  function ccGroup(el) { return el && el.parentNode && (el.parentNode.classList.contains('ccRound') || el.parentNode.classList.contains('ccGrid')) ? el.parentNode : null; }
  function startCcMove(el) {
    if (!ccGroup(el)) return;
    ccMoving = el; S.mode = 'ccmove';
    el.classList.add('moving'); setFocus(el);
    $('ccHint').textContent = '◀ ▶ ▲ ▼ move  ·  OK puts it here';
  }
  function ccMoveBy(dir) {
    var box = ccGroup(ccMoving); if (!box) return;
    var items = Array.prototype.filter.call(box.children, function (x) { return x.classList.contains('f'); });
    var i = items.indexOf(ccMoving), step = dir === 'left' || dir === 'up' ? -1 : 1;
    var vertical = dir === 'up' || dir === 'down';
    var j = i + step * (vertical ? 4 : 1);
    if (vertical && box.classList.contains('ccGrid')) {
      var row = ccMoving.offsetTop;
      j = i + step;
      while (items[j] && items[j].offsetTop === row) j += step;
      if (items[j]) {
        var next = items[j + step];
        if (next && next.offsetTop === items[j].offsetTop && (ccMoving.dataset.width === 'full' ||
            Math.abs(next.offsetLeft - ccMoving.offsetLeft) < Math.abs(items[j].offsetLeft - ccMoving.offsetLeft))) j += step;
      }
    }
    if (!items[j]) return;
    drawerLayout = null;
    box.insertBefore(ccMoving, j > i ? items[j].nextSibling : items[j]);
  }
  function ccOrder() {
    var pick = function (sel) { return all('#cc ' + sel + ' > [data-act]').map(function (x) { return x.dataset.act; }); };
    return { grid: pick('.ccGrid'), round: pick('.ccRound') };
  }
  function applyCcOrder(o) {
    drawerLayout = null;
    if (!o || typeof o !== 'object') return;
    [['.ccGrid', o.grid], ['.ccRound', o.round]].forEach(function (g) {
      var box = document.querySelector('#cc ' + g[0]);
      if (!box || !Array.isArray(g[1])) return;
      var kids = Array.prototype.slice.call(box.children);
      var rest = kids.filter(function (b) { return g[1].indexOf(b.dataset.act) < 0; });
      var byAct = new Map(kids.map(function (node) { return [node.dataset.act, node]; }));
      var order = Array.from(new Set(g[1])).map(function (act) { return byAct.get(act); }).filter(Boolean).concat(rest);
      order.forEach(function (node, index) {
        if (box.children[index] !== node) box.insertBefore(node, box.children[index] || null);
      });
    });
  }
  function endCcMove() {
    if (!ccMoving) { if (S.mode === 'ccmove') S.mode = 'nav'; return; }
    var el = ccMoving; ccMoving = null;
    el.classList.remove('moving'); S.mode = 'nav';
    hook('ccOrder', ccOrder());
    if (S.cc) setFocus(el);
  }
  function ccItemMenu(el) {
    if (wallpaperAdjusting) adjustWallpaper(false);
    var act = el.dataset.act, items = [];
    if (act === 'wallpaper') items.push({ t: 'Wallpaper gallery', icon: UI.walls, run: function () { ACTIONS.walls(); } });
    if (act === 'screensaver') items.push({ t: 'Fireworks speed', icon: UI.spark, run: function () { hook('screensaverPanel'); } });
    if (act === 'sleep') items.push({ t: 'Cancel sleep timer', icon: UI.recent, run: function () { setSleep(0).catch(needBackend); } });
    if (el.parentNode.classList.contains('ccGrid')) {
      var width = el.dataset.width === 'full' ? 'half' : 'full';
      items.push({ t: 'Use ' + width + ' width', icon: MI.width, run: function () { hook('ccWidth', act, width); } });
    }
    items.push({ t: 'Move', icon: MI.move, run: function () { startCcMove(el); } });
    items.push({ t: 'Remove from quick settings', icon: MI.remove, run: function () { hook('ccRemove', act); } });
    showMenu(el, ccName(act) || 'Control center', items);
  }
  var CC_FEATURES = {
    airplay: ['AirPlay', '<rect x="3" y="4" width="18" height="13" rx="2"/><path d="m7 21 5-6 5 6Z"/>'],
    chromecast: ['Chromecast', '<path d="M3 7V5h18v14h-8M3 12a7 7 0 0 1 7 7m-7-4a4 4 0 0 1 4 4m-4 0h.01"/>'],
    miracast: ['Miracast', '<rect x="4" y="4" width="16" height="12" rx="2"/><path d="M12 16v4m-5 0h10M9 10l2 2 4-4"/>'],
    discovery: ['Device discovery', '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="4"/><path d="m12 12 6-6"/>'],
    voice: ['Voice listener', '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 10v1a7 7 0 0 0 14 0v-1M12 18v3m-4 0h8"/>'],
    webos: ['Optional webOS services', '<rect x="5" y="5" width="14" height="14" rx="2"/><path d="M9 1v4m6-4v4m-6 14v4m6-4v4M1 9h4m-4 6h4m14-6h4m-4 6h4"/><rect x="9" y="9" width="6" height="6" rx="1"/>']
  };
  var CC_FEATURE_IDS = Object.keys(CC_FEATURES);
  var connectionFeatures = {}, featureRead = null, featureBusy = {}, featureErrors = {}, featureVersion = 0;
  function connectionHint(id) {
    var state = connectionFeatures[id];
    if (featureBusy[id]) return 'Updating…';
    if (featureErrors[id]) return 'Could not update';
    if (!state) return 'Checking…';
    if (!state.available) return 'Unavailable on this TV';
    if (!state.applied) return state.enabled ? 'On requested · OK to turn off' : 'Off requested · OK to turn on';
    return state.enabled ? 'On · OK to turn off' : 'Off · OK to turn on';
  }
  function paintConnectionFeatures() {
    all('#cc .ccRound .featureBtn').forEach(function (el) {
      var id = el.dataset.act, state = connectionFeatures[id];
      el.classList.toggle('on', !!(state && state.available && state.applied && state.enabled));
      el.setAttribute('aria-pressed', state && state.available && state.applied ? String(state.enabled) : 'mixed');
      el.setAttribute('aria-disabled', String(!!(featureBusy[id] || (state && !state.available))));
    });
    if (S.cc && S.focus && CC_FEATURES[S.focus.dataset.act]) ccHint(S.focus.dataset.act);
  }
  function refreshConnectionFeatures(opening) {
    if (!document.querySelector('#cc .featureBtn')) return Promise.resolve();
    if (featureRead) return featureRead;
    var version = featureVersion;
    featureRead = drawerRead(opening, 'features', '/connection-features', 25000).then(function (r) {
      if (version === featureVersion) { connectionFeatures = r; featureErrors = {}; }
    }).catch(function () {
      if (version === featureVersion) CC_FEATURE_IDS.forEach(function (id) { featureErrors[id] = true; });
    }).then(function () {
      featureRead = null; afterDrawer(paintConnectionFeatures);
    });
    return featureRead;
  }
  function toggleConnectionFeature(id) {
    if (featureBusy[id]) return;
    var ready = connectionFeatures[id] ? Promise.resolve() : refreshConnectionFeatures();
    return ready.then(function () {
      var state = connectionFeatures[id];
      if (featureBusy[id] || !state || !state.available) return;
      featureBusy[id] = true; delete featureErrors[id]; featureVersion++; paintConnectionFeatures();
      return api('/connection-features', { id: id, enabled: !state.enabled }, 25000).then(function (r) {
        CC_FEATURE_IDS.forEach(function (key) {
          if (r[key] && (key === id || !featureBusy[key])) connectionFeatures[key] = r[key];
        });
      }).catch(function () { featureErrors[id] = true; }).then(function () {
        delete featureBusy[id]; featureVersion++; paintConnectionFeatures();
      });
    });
  }
  function ccName(act) { return /^app:/.test(act) ? titleOf(act.slice(4)) : (CC_FEATURES[act] || [CC_NAMES[act]])[0]; }
  /* The round buttons are built from the launcher settings: the built-in buttons you switched on (CC_BUTTONS) and your app
   * shortcuts ("app:<id>", they open that app). The order is then applied from ccOrder. */
  var CC_BUTTONS = [['picture', 'picture'], ['volume', 'volume'], ['input', 'input'], ['settings', 'settings'], ['screensaver', 'spark'],
    ['wallpaper', 'image'], ['eco', 'leaf'], ['aurora', 'aurora'], ['game', 'game'], ['plexSync', 'sync'], ['soundbar', 'soundbar'], ['plex', 'plex'],
    ['walls', 'walls'], ['search', 'search'], ['apps', 'apps'], ['recent', 'recent'], ['cinema', 'cinema'], ['screenOff', 'screenOff'], ['dnd', 'moon'],
    ['pixelCleaning', 'spark'], ['uiDim', 'dim']]
    .concat(CC_FEATURE_IDS.map(function (id) { return [id, id]; }));
  var CC_DEFAULT = ['picture', 'volume', 'input', 'settings', 'screensaver', 'wallpaper', 'eco', 'aurora', 'game', 'plexSync', 'soundbar', 'pixelCleaning', 'uiDim'].concat(CC_FEATURE_IDS);
  var CC_GRID_DEFAULT = ['pictureCycle', 'wifi', 'bluetooth', 'sleep', 'dashboard', 'wallpaperCycle', 'pixelCleaningBig'];
  function renderCcGrid(shown, widths) {
    drawerLayout = null;
    shown = Array.isArray(shown) ? shown : CC_GRID_DEFAULT;
    all('#cc .ccGrid > [data-act]').forEach(function (node) {
      var act = node.dataset.act, width = widths && widths[act];
      var visible = shown.indexOf(act) >= 0;
      width = width === 'full' || width === 'half' ? width :
        (act === 'pictureCycle' || act === 'pixelCleaningBig' ? 'full' : 'half');
      if (node.dataset.width !== width) node.dataset.width = width;
      node.classList.toggle('hidden', !visible); node.classList.toggle('f', visible);
      if (!visible && S.focus === node) setFocus(document.querySelector('#cc .ccRound .f') || $('cc').querySelector('.f'));
    });
  }
  var ccRoundSignature = '';
  function renderCcRound(shown, apps) {
    var box = document.querySelector('#cc .ccRound'), had = S.focus && box.contains(S.focus) ? S.focus.dataset.act : null;
    shown = Array.isArray(shown) ? shown : CC_DEFAULT;
    var buttons = CC_BUTTONS.filter(function (b) { return shown.indexOf(b[0]) >= 0; });
    var shortcuts = (Array.isArray(apps) ? apps : []).filter(function (id) { return typeof id === 'string'; })
      .map(function (id) { return [id, iconURL(S.apps[id]), titleOf(id).charAt(0)]; });
    var signature = JSON.stringify([buttons, shortcuts]);
    if (signature === ccRoundSignature) return;
    ccRoundSignature = signature; drawerLayout = null;
    // Parse built-in SVGs together. Only the constant button table contributes markup.
    box.innerHTML = buttons.map(function (b) {
      var feature = CC_FEATURES[b[0]];
      return '<div class="cbtn f' + (feature ? ' featureBtn' : '') + '" data-act="' + b[0] + '">' +
        (feature ? SVG(feature[1]) : UI[b[1]] || '') + '</div>';
    }).join('');
    buttons.forEach(function (b, i) {
      if (b[0] !== 'pixelCleaning' && !CC_FEATURES[b[0]]) return;
      var el = box.children[i];
      el.setAttribute('role', 'button'); el.setAttribute('aria-label', ccName(b[0]));
      if (CC_FEATURES[b[0]]) el.run = function () { return toggleConnectionFeature(b[0]); };
    });
    shortcuts.forEach(function (app) {
      var id = app[0], src = app[1], initial = app[2];
      var el = document.createElement('div'); el.className = 'cbtn f appBtn'; el.dataset.act = 'app:' + id;
      if (src) { var img = document.createElement('img'); img.src = src; img.alt = ''; img.onerror = function () { img.remove(); el.textContent = initial; }; el.appendChild(img); }
      else el.textContent = initial;
      el.run = function () { closeCC(); launch(id); };
      box.appendChild(el);
    });
    if (had) { var again = all('.f', box).filter(function (x) { return x.dataset.act === had; })[0]; setFocus(again || box.querySelector('.f') || $('cc').querySelector('.f')); }
    paintPicture();
    paintConnectionFeatures();
  }
  var CC_NAMES = { picture: 'Picture mode', pictureCycle: 'Picture mode', volume: 'Sound', input: 'Inputs', settings: 'TV settings', screensaver: 'Fireworks',
    wallpaper: 'Wallpaper', eco: 'Eco', aurora: 'Launcher settings', wifi: 'Wi-Fi', dnd: 'Do Not Disturb', bluetooth: 'Bluetooth',
    sleep: 'Sleep', cinema: 'Cinema', game: 'Game Optimizer', dashboard: 'Dashboard', plexSync: 'Sync PC', soundbar: 'Soundbar power',
    walls: 'Wallpaper gallery', wallpaperCycle: 'Wallpaper', screenOff: 'Screen off', search: 'Search', apps: 'All apps', recent: 'Recently opened', plex: 'PC',
    pixelCleaning: 'Pixel Cleaning', pixelCleaningBig: 'Pixel Cleaning', uiDim: 'Dim menus' };

  // ccFrom: the app the Settings button opened the control center over (closing it with BACK goes back there)
  var ccFrom = '';
  function closeCC(keepOverlay, requestedAt) {
    if (!S.cc) return;
    drawerRequestedAt = typeof requestedAt === 'number' ? requestedAt : 0;
    if (wallpaperAdjusting) adjustWallpaper(false);
    ccFrom = '';
    if (S.mode === 'ccmove') endCcMove();
    var neverShown = drawerWaiting;
    cancelHold();
    clearTimeout(pictureTimer);
    S.cc = false; ccBase = -1;
    drawerCloseApp = OVERLAY && !keepOverlay;
    drawerMoving = true; drawerWaiting = false;
    if (neverShown) finishDrawer();
    else slideDrawer(false);
    var previous = ccReturn; ccReturn = null;
    if (OVERLAY) { setFocus(null); return; }
    var under = topLayer();
    if (previous && previous.isConnected && reachable(previous)) setFocus(previous);
    else if (under) setFocus(under.el.querySelector('.f')); else focusFirstInView();
    if (S.picking) hint('OK adds or removes an app  ·  BACK when done');
  }
  function paintPicture() {
    var m = S.pic.pictureMode, b = S.pic.backlight;
    var preset = m && currentPicturePreset();
    setText($('ccPictureMode'), preset ? preset.name : MODE_NAMES[m] || m || 'Loading…');
    all('#cc [data-act="eco"]').forEach(function (x) { x.classList.toggle('on', m === 'eco'); });     // only if shown
    var gameOn = S.pic.gameOptimizerActive === true;
    all('#cc [data-act="game"]').forEach(function (x) { x.classList.toggle('on', gameOn); });
    var dashboard = document.querySelector('#cc [data-act="dashboard"]');
    dashboard.classList.toggle('on', gameOn);
    setText($('ccDashboardState'), S.pic.gameOptimizerActive ? 'Game Optimizer on' :
      S.pic.gameOptimizerActive === false ? 'Game Optimizer off' : 'Game Dashboard');
    $('ccBrightFill').style.transform = 'scaleX(' + (isNaN(b) ? 0 : b / 100) + ')';
    setText($('ccBrightVal'), isNaN(b) ? '--' : b);
  }
  var picSeq = 0;             // replies that are older than the latest change are ignored
  /* Picture presets (2.5.4). Every preset: your own list (Picture mode > hold OK to rename, hide or remove), or LG's modes
   * of every kind of picture (SDR, HDR, Dolby Vision; aurorad lists them all). Each one says whether the picture on
   * screen can use it (available), whether you hid it, and for which kinds of picture it exists (ranges). */
  var RANGE_NAMES = { sdr: 'SDR', hdr: 'HDR', dolby: 'Dolby Vision' };
  function allPicturePresets() {
    var cfg = (window.Aurora && window.Aurora.cfg) || {}, modes = S.pic.modes || PICTURE_MODES, all = S.pic.allModes || {};
    var hidden = Array.isArray(cfg.pictureHidden) ? cfg.pictureHidden : [], list;
    if (Array.isArray(cfg.picturePresets)) list = cfg.picturePresets.filter(function (p) { return p && typeof p.mode === 'string'; });
    else {
      var seen = {};
      list = [];
      modes.concat(all.sdr || [], all.hdr || [], all.dolby || []).forEach(function (mode) {
        if (seen[mode]) return;
        seen[mode] = true;
        list.push({ id: mode, mode: mode, name: MODE_NAMES[mode] || mode });
      });
    }
    return list.map(function (preset) {
      return Object.assign({}, preset, { available: modes.indexOf(preset.mode) >= 0, hidden: hidden.indexOf(preset.id) >= 0,
        ranges: Object.keys(RANGE_NAMES).filter(function (range) { return (all[range] || []).indexOf(preset.mode) >= 0; }) });
    });
  }
  // The presets the picture on screen can use, without the hidden ones: the picture cycle (◀ ▶) and the usual list.
  function picturePresets() {
    return allPicturePresets().filter(function (preset) { return preset.available && !preset.hidden; });
  }
  function selectPicturePreset(preset) {
    if (!preset) return Promise.resolve();
    return setMode(preset.mode, preset.backlight, preset.id);
  }
  /* The preset the picture is in now: the one you chose last while the TV is still in its mode (the TV can change the
   * backlight, and two presets can share a mode: the owner's "Dolby vision" preset is Cinema Home with its own
   * backlight, which used to show as "cinemaBright"), else the one with this mode and backlight, else this mode's. */
  function currentPicturePreset(presets) {
    if (!presets) {
      var stored = window.Aurora.cfg.picturePresets, mode = S.pic.pictureMode;
      if ((S.pic.modes || PICTURE_MODES).indexOf(mode) < 0) return;
      if (!Array.isArray(stored)) return { id: mode, mode: mode, name: MODE_NAMES[mode] || mode };
      presets = stored;
    }
    var same = presets.filter(function (p) { return p && p.mode === S.pic.pictureMode; });
    if (!same.length) return undefined;
    return (S.pic.presetId && same.find(function (p) { return p.id === S.pic.presetId; })) ||
      same.find(function (p) { return p.backlight === S.pic.backlight; }) ||
      same.find(function (p) { return p.backlight === undefined; }) ||
      same.reduce(function (a, b) { return Math.abs(b.backlight - S.pic.backlight) < Math.abs(a.backlight - S.pic.backlight) ? b : a; });
  }
  var pictureRead = null, pictureTimer = 0, picturePending = 0, pictureAt = 0;
  function applyPicture(seq, p) {
    if (seq !== picSeq || !p) return;
    pictureAt = Date.now();
    var next = { backlight: parseInt(p.backlight, 10), pictureMode: p.pictureMode || '',
      modes: Array.isArray(p.modes) && p.modes.length ? p.modes : PICTURE_MODES,
      allModes: p.allModes && typeof p.allModes === 'object' ? p.allModes : S.pic.allModes,
      presetId: typeof p.presetId === 'string' ? p.presetId : '',
      gameOptimizerActive: p.gameOptimizerActive, range: p.range || 'sdr' };
    if (JSON.stringify(next) === JSON.stringify(S.pic)) return;
    S.pic = next;
    afterDrawer(function () {
      if (S.pic !== next || seq !== picSeq) return;
      paintPicture(); hook('pictureUpdated');
    });
  }
  function schedulePicture() {
    clearTimeout(pictureTimer);
    if (!document.hidden && (S.cc || HOOKS.pictureUpdated)) pictureTimer = setTimeout(refreshPicture, 2000);
  }
  function refreshPicture(opening) {
    if (pictureRead) return pictureRead;
    if (brightT || picturePending) { schedulePicture(); return modeRequest; }
    var seq = picSeq;
    pictureRead = drawerRead(opening, 'picture', OVERLAY && S.cc ? '/picture?open=' + handledT : '/picture').then(function (p) { applyPicture(seq, p); }).catch(function () {})
      .finally(function () { pictureRead = null; schedulePicture(); });
    return pictureRead;
  }
  var brightT = 0;
  var modeRequest = Promise.resolve();
  function setMode(want, backlight, presetId) {
    clearTimeout(brightT); brightT = 0;
    var seq = ++picSeq;
    picturePending++;
    S.pic.pictureMode = want; S.pic.presetId = presetId || '';
    if (Number.isFinite(backlight)) S.pic.backlight = backlight;
    paintPicture();
    modeRequest = modeRequest.then(function () { return api('/picture', { pictureMode: want, backlight: backlight, presetId: presetId }); }).then(function (p) {
      if (seq === picSeq && p && p.pictureMode !== want) toast('The TV did not accept ' + (MODE_NAMES[want] || want));
      applyPicture(seq, p);
    }).catch(needBackend).finally(function () { picturePending--; schedulePicture(); });
    return modeRequest;
  }
  function setBrightness(v) {
    if (isNaN(v)) return;
    S.pic.backlight = Math.max(0, Math.min(100, Math.round(v))); picSeq++; paintPicture();
    clearTimeout(brightT);
    brightT = setTimeout(function () {
      brightT = 0; picturePending++;
      var seq = ++picSeq, value = S.pic.backlight;
      modeRequest = modeRequest.then(function () {
        if (seq === picSeq) return api('/picture', { backlight: value });
      }).then(function (p) { applyPicture(seq, p); }).catch(needBackend)
        .finally(function () { picturePending--; schedulePicture(); });
    }, 150);
  }
  function needBackend() { toast('This needs the Aurora backend'); }
  function cmd(name) { return api('/cmd/' + name).catch(needBackend); }
  var sleepSeq = 0;
  function paintSleep(left) {
    $('ccSleep').textContent = !left ? 'Off' : left < 60 ? 'Off in ' + left + ' min' : 'Off in ' + Math.floor(left / 60) + ' h ' + (left % 60) + ' min';
    document.querySelector('#cc [data-act="sleep"]').classList.toggle('on', !!left);
  }
  function setSleep(minutes) {
    var seq = ++sleepSeq;
    return api('/sleep', { minutes: minutes }).then(function (r) {
      if (!r || typeof r.minutesLeft !== 'number') throw new Error('old backend');
      if (seq === sleepSeq) paintSleep(r.minutesLeft);
      return r;
    });
  }
  var pixelTime;
  function pixelDate(at) {
    if (!pixelTime) pixelTime = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit' });
    return pixelTime.format(new Date(at));
  }
  var pixelHistory = null;
  function pixelLastRun() {
    if (!pixelHistory) return 'last run: checking…';
    var at = pixelHistory.finishedAt;
    return typeof at === 'number' && isFinite(at) ? 'last completed ' + pixelDate(at) : 'no completed run recorded';
  }
  function paintPixelCleaning(history) {
    function format(at) { return typeof at === 'number' && isFinite(at) ? pixelDate(at) : 'Not recorded'; }
    pixelHistory = history || {};
    setText($('ccPixelActivated'), 'Activated · ' + format(pixelHistory.activatedAt));
    setText($('ccPixelFinished'), 'Finished · ' + format(pixelHistory.finishedAt));
    var act = S.cc && S.focus && S.focus.dataset.act;
    if (act === 'pixelCleaning' || act === 'pixelCleaningBig') ccHint(act);
  }
  // Read whenever Quick Settings opens with a Pixel Cleaning button or tile: its hint names the last completed run.
  var pixelRead = null;
  function pixelButton() { return document.querySelector('#cc [data-act="pixelCleaningBig"].f, #cc [data-act="pixelCleaning"].f'); }
  function refreshPixelCleaning(opening) {
    if (pixelRead) return;
    if (pixelButton()) {
      pixelRead = drawerRead(opening, 'pixel', '/pixel-cleaning').then(function (history) {
        afterDrawer(function () { if (S.cc) paintPixelCleaning(history); });
      }).catch(function () {}).finally(function () { pixelRead = null; });
    }
  }
  var statusRead = null;
  function refreshStatus(opening) {
    if (statusRead) return statusRead;
    var seq = sleepSeq;
    statusRead = drawerRead(opening, 'status', '/status').then(function (s) { afterDrawer(function () {
      if (!S.cc) return;
      if (s.weather) { weatherCfg = s.weather; updateWeather(); }
      if (s.sleep && seq === sleepSeq) paintSleep(s.sleep.minutesLeft);
      var on = s.wired || (s.wifi && s.wifi.on);
      setText($('ccNet'), s.wired ? 'Wired' : s.wifi && s.wifi.on ? (s.wifi.ssid || 'Wi-Fi') : s.wifi && s.wifi.enabled === false ? 'Wi-Fi off' : 'Offline');
      document.querySelector('#cc [data-act="wifi"]').classList.toggle('on', !!on);
    }); }).catch(function () {
      afterDrawer(function () { if (S.cc) setText($('ccNet'), 'Unknown'); });
    }).finally(function () { statusRead = null; });
    return statusRead;
  }
  var ACTIONS = {
    screenOff: function () { closeCC(); cmd('screen-off'); },
    settings: function () {
      if (window.Aurora.cfg.nativeTvSettings !== false && HOOKS.tvSettings) return hook('tvSettings');
      closeCC(); launchFirst(['com.palm.app.settings'], 'Settings');
    },
    pictureCycle: function () { hook('picturePanel'); },
    eco: function () { picSeq++; cmd('eco').then(function () { return refreshPicture(); }); },
    game: function () { picSeq++; cmd('game').then(function () { return refreshPicture(); }); },
    soundbar: function () {
      return cmd('soundbar').then(function (r) {
        if (r && !r.returnValue) toast(r.errorText || 'Could not send soundbar power');
      });
    },
    dashboard: function () {
      return api('/cmd/dashboard').then(function (r) {
        if (r && r.returnValue) closeCC();
        else toast('Could not open Game Dashboard');
      }).catch(needBackend);
    },
    plexSync: function () {
      toast('Syncing PC…');
      api('/plex/refresh', {}, 20000).then(function (r) {
        if (!r || !r.ok) throw new Error('failed');
        toast('The PC is scanning your libraries for new files');
      }).catch(function () { toast('Could not reach the PC'); });
    },
    screensaver: startFireworks,
    wallpaper: function () { changeWallpaper({ random: true }, true); },
    brightness: function () {},
    input: function () { hook('inputMenu'); },
    apps: function () { closeCC(); showView('apps'); },
    walls: function () { closeCC(); showView('walls'); },
    plex: function () { closeCC(); return openPlex(); }
  };
  // actions provided by the feature files
  ['cinema', 'wifi', 'bluetooth', 'dnd', 'sleep', 'profile', 'search', 'volume', 'recent', 'aurora', 'uiDim'].forEach(function (name) {
    ACTIONS[name] = function () { hook(name); };
  });
  ACTIONS.picture = function () { hook('picturePanel'); };
  ACTIONS.pixelCleaning = ACTIONS.pixelCleaningBig = function () { hook('pixelCleaning'); };
  ACTIONS.wallpaperCycle = function () {
    if (!wallpaperAdjusting) { adjustWallpaper(true); return; }
    adjustWallpaper(false);
    return ACTIONS.walls();
  };

  /* ------------------------------------------------------------ actions: tap and hold */
  function activate(el) {
    if (!el) return;
    if (el.getAttribute('aria-disabled') === 'true') return;
    if (el.run) return el.run(el);
    if (el.classList.contains('tab')) return showView(el.dataset.view, true);
    if (el.id === 'qsBtn') return openCC();
    if (el.id === 'dockAdd') return startPicking();
    if (el.dataset.act) return ACTIONS[el.dataset.act]();
    if (el.dataset.input) return launchFirst([el.dataset.input], inputName(inputById(el.dataset.input)));
    if (el.dataset.wall) return changeWallpaper({ id: el.dataset.wall });
    if (el.dataset.app) {
      if (S.picking && el.closest('#appGrid')) return toggleDock(el.dataset.app);
      pulse(el); launch(el.dataset.app);
    }
  }
  // what holding OK (or the pointer button) does on this element, or null
  function holdAction(el) {
    if (!el) return null;
    if (el.hold) return function () { el.hold(el); };
    if (el.dataset.act === 'screenOff') return function () { hook('restartTv'); };
    if (el.dataset.app && !(S.picking && el.closest('#appGrid'))) return function () { openMenu(el); };
    if (el.dataset.input) return function () { openInputMenu(el); };
    if (el.dataset.wall) return function () { wallMenu(el); };
    if (el.closest('#cc') && ccGroup(el)) return function () { ccItemMenu(el); };     // Move (+ the button's extra)
    return null;
  }

  /* ------------------------------------------------------------ menu */
  var MI = {
    open: SVG('<path d="M8 5l11 7-11 7z"/>'),
    move: SVG('<path d="M4 12h16M8 8l-4 4 4 4M16 8l4 4-4 4"/>'),
    width: SVG('<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M12 6v12"/>'),
    remove: SVG('<path d="M5 7h14M10 7V4.5h4V7M7 7l1 13h8l1-13"/>'),
    add: SVG('<path d="M12 5v14M5 12h14"/>')
  };
  function openMenu(el) {
    var id = el.dataset.app, inDock = $('dock').contains(el), docked = S.dock.indexOf(id) >= 0;
    S.menuAppId = id;
    var items = inDock
      ? [{ k: 'open', t: 'Open' }, { k: 'move', t: 'Move' }, { k: 'remove', t: 'Remove from dock' }, { k: 'add', t: 'Add apps…' }]
      : [{ k: 'open', t: 'Open' }, docked ? { k: 'remove', t: 'Remove from dock' } : { k: 'dockadd', t: 'Add to dock' }];
    items.forEach(function (it) { it.icon = MI[it.k === 'dockadd' ? 'add' : it.k]; });
    if (!inDock) items.push({ t: 'Hide from Apps', icon: MI.remove, run: function () { hook('hideApp', id); } });
    if ($('appGrid').contains(el) && S.apps[id] && S.apps[id].removable && window.auroraLocalKey) {
      items.push({ t: 'Delete app', icon: MI.remove, run: function () { confirmUninstall(id); } });
    }
    showMenu(el, titleOf(id), items);
  }
  function confirmUninstall(id) {
    var title = titleOf(id);
    hook('confirmUninstall', title, function () {
      toast('Uninstalling ' + title + '…');
      api('/apps/uninstall', { id: id, localKey: window.auroraLocalKey }, 40000).then(function () {
        dockRevision++;
        indexApps(S.known.filter(function (app) { return app.id !== id; }));
        S.dock = S.dock.filter(function (appId) { return appId !== id; });
        store('apps', S.known); store('dock', S.dock);
        hook('appUninstalled', id);
        redrawApps();
        toast(title + ' uninstalled');
      }).catch(function () {
        toast('Could not confirm the uninstall');
        refresh();
      });
    });
  }
  function showMenu(el, heading, items) {
    setFocus(el);
    S.menuItems = items; S.menuSel = 0; S.mode = 'menu';
    var m = $('menu');
    m.innerHTML = '';
    var title = document.createElement('div'); title.className = 'mtitle'; title.textContent = heading; m.appendChild(title);
    S.menuItems.forEach(function (it, i) {
      var row = document.createElement('div'); row.className = 'mi'; row.dataset.i = i;
      row.innerHTML = it.icon + '<span>' + it.t + '</span>';
      m.appendChild(row);
    });
    paintMenu();
    var r = el.getBoundingClientRect(), w = m.offsetWidth, h = m.offsetHeight;
    m.style.left = Math.round(Math.max(24, Math.min(1920 - w - 24, r.left + r.width / 2 - w / 2))) + 'px';
    var y = r.top - h - 24; if (y < 24) y = Math.min(1080 - h - 24, r.bottom + 12);
    m.style.top = Math.round(y) + 'px';
    m.classList.remove('hidden');
    if (glassURL) glassAt(m, parseFloat(m.style.left), parseFloat(m.style.top));
  }
  function paintMenu() { all('#menu .mi').forEach(function (el, i) { el.classList.toggle('sel', i === S.menuSel); }); }
  function closeMenu() { $('menu').classList.add('hidden'); if (S.mode === 'menu') S.mode = 'nav'; }
  function menuPick() {
    var item = S.menuItems[S.menuSel], k = item.k, id = S.menuAppId;
    closeMenu();
    if (item.run) return item.run();
    if (S.focus && S.focus.dataset.input) {
      if (k === 'open') activate(S.focus);
      else if (k === 'kind') changeInput({ id: S.menuInput, kind: item.v }).catch(needBackend);
      return;
    }
    if (k === 'open') { pulse(S.focus); launch(id); }
    else if (k === 'move') {
      S.mode = 'move'; dockTile(id).classList.add('moving');
      hint('◀ ▶  move   ·   OK  place');
    } else if (k === 'remove') {
      var i = S.dock.indexOf(id), neighbour = S.dock[i + 1] || S.dock[i - 1] || '';
      if (S.focus && $('dock').contains(S.focus)) { S.lastDock = neighbour; S.focus = null; }
      toggleDock(id);
    } else if (k === 'dockadd') toggleDock(id);
    else if (k === 'add') startPicking();
  }

  function moveBy(d) {
    var i = S.dock.indexOf(S.menuAppId), j = i + d;
    if (i < 0 || j < 0 || j >= S.dock.length) return;
    S.dock.splice(j, 0, S.dock.splice(i, 1)[0]);
    renderDock();
  }
  function endMove() {
    var t = dockTile(S.menuAppId); if (t) t.classList.remove('moving');
    S.mode = 'nav'; hint(''); saveDock();
  }

  /* ------------------------------------------------------------ fireworks */
  function fwSpeed() { var c = window.Aurora && window.Aurora.cfg; return (c && c.fwSpeed) || 'slow'; }
  // A dismissal may close the overlay before the backend has received the report.
  var fireworksToken = '', fireworksReports = Promise.resolve(), fireworksRequest = 0;
  function reportFireworks(showing, token) {
    token = token || fireworksToken;
    if (direct || !token) return;
    fireworksReports = fireworksReports.then(function () {
      return api('/screensaver', { showing: showing, overlay: OVERLAY, token: token }, 2000, true);
    }).catch(function () {});
  }
  function startFireworks() {
    if (S.mode === 'fireworks') return dismissFireworks();
    if (OVERLAY) return api('/cmd/screensaver').then(function (r) {
      if (r.returnValue === false || r.ok === false) toast('Could not toggle the screensaver');
    }).catch(needBackend);
    showFireworks();
  }
  function showFireworks(speed, token, acknowledged) {
    if (!window.Fireworks) { if (OVERLAY) endOverlay(); return; }
    /* In Aurora the screensaver (#fw, above every layer) covers what is on screen and leaves it there: a key brings the
     * viewer back to the same place. Before 2.5.1 it closed every screen first, so the TV submenu, the PC catalog or a
     * paused title was gone after the black screen ("0 fireworks") and only Home was left. */
    if (OVERLAY) closeOverlays(true);
    else { cancelHold(); if (S.mode === 'move') endMove(); if (S.mode === 'ccmove') endCcMove(); closeMenu(); closeCC(true); }
    var previous = fireworksToken;
    fireworksToken = token || previous || 'local-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2);
    S.mode = 'fireworks';
    window.Fireworks.start(speed || fwSpeed());
    if (!acknowledged && fireworksToken !== previous) reportFireworks(true);
  }
  function stopFireworks() {
    if (!window.Fireworks) return;
    var was = S.mode === 'fireworks' || window.Fireworks.running;
    window.Fireworks.stop();
    if (S.mode === 'fireworks') S.mode = 'nav';
    if (was) reportFireworks(false);
    fireworksToken = '';
  }
  // Closing the overlay exposes the app already underneath it.
  function dismissFireworks() {
    stopFireworks();
    if (OVERLAY) endOverlay();
  }
  /* A short fade to black before an app opens from Recently opened, so Aurora's home screen does not flash up in between.
   * It stays black until the app is in front (Aurora hidden), 2.5 s at most. */
  var blackT = 0, blackLaunchT = 0, blackFrame = 0;
  function blackout(then) {
    var b = $('blackout');
    if (!b) { b = document.createElement('div'); b.id = 'blackout'; document.body.appendChild(b); }
    endBlackout(true);
    blackFrame = requestAnimationFrame(function () {
      if (!document.hidden) b.classList.add('on');
    });
    blackLaunchT = setTimeout(function () { if (!document.hidden && then) then(); }, 170);
    blackT = setTimeout(endBlackout, 2500);
  }
  function endBlackout(instant) {
    clearTimeout(blackT); clearTimeout(blackLaunchT); cancelAnimationFrame(blackFrame);
    var b = $('blackout'); if (!b || !b.classList.contains('on')) return;
    if (instant) b.style.transition = 'none';
    b.classList.remove('on');
    if (instant) { void b.offsetWidth; b.style.transition = ''; }
  }
  function cancelHold() {
    if (S.backHold) { clearTimeout(S.backHold); S.backHold = 0; }
    if (S.hold) { clearTimeout(S.hold.timer); S.hold = null; }
    if (S.mouseHold) { clearTimeout(S.mouseHold.timer); S.mouseHold = null; }
  }
  function closeOverlays(keepOverlay) {
    actionId++;
    if (keepOverlay) drawerCloseApp = false;
    cancelHold();
    if (S.mode === 'move') endMove();
    closeMenu(); closeLayers(); closeCC(keepOverlay);
  }

  /* ------------------------------------------------------------ input */
  var idleT = 0, reportedAt = 0;
  // tell the backend the user is active, so its idle screensaver doesn't start while they use Aurora
  function reportActivity() {
    if (direct || Date.now() - reportedAt < 3000) return;
    reportedAt = Date.now();
    api('/cmd/activity').catch(function () {});
  }
  var playbackActivityTimer = 0;
  var activeMedia = new Set();
  var playbackReportedAt = 0;
  function playbackActivity() {
    activeMedia.forEach(function (media) {
      if (media.paused || media.ended || !document.body.contains(media)) activeMedia.delete(media);
    });
    if (document.hidden || !activeMedia.size) {
      clearInterval(playbackActivityTimer); playbackActivityTimer = 0;
      return;
    }
    if (!direct && Date.now() - playbackReportedAt >= 2800) {
      playbackReportedAt = Date.now();
      api('/cmd/media-active', null, 2000).catch(function () {});
    }
    if (!playbackActivityTimer) playbackActivityTimer = setInterval(playbackActivity, 3000);
  }
  if (!OVERLAY) {
    document.addEventListener('play', function (e) {
      if (e.target.tagName !== 'VIDEO' && e.target.tagName !== 'AUDIO') return;
      activeMedia.add(e.target); playbackActivity();
    }, true);
    ['pause', 'ended', 'emptied', 'error'].forEach(function (event) {
      document.addEventListener(event, function (e) {
        if (activeMedia.delete(e.target)) { reportActivity(); playbackActivity(); }
      }, true);
    });
  }
  var idleAt = 0;
  function checkIdle() {
    var left = idleAt - performance.now();
    if (left > 0) idleT = setTimeout(checkIdle, left);
    else { idleT = 0; document.body.classList.add('idle'); }
  }
  function poke() {
    idleAt = performance.now() + 20000;
    if (idleT) return;
    document.body.classList.remove('idle');
    idleT = setTimeout(checkIdle, 20000);
  }
  var DIRS = {}; DIRS[K.LEFT] = 'left'; DIRS[K.UP] = 'up'; DIRS[K.RIGHT] = 'right'; DIRS[K.DOWN] = 'down';

  document.addEventListener('keydown', function (e) {
    // webOS sends 1536 / 1537 when the Magic Remote's pointer appears / hides (it hides ~5 s after the remote stops
    // moving). They are not button presses: they used to close the fireworks by themselves after about 5 seconds.
    if (e.keyCode === 1536 || e.keyCode === 1537) return;
    poke();
    if (S.mode === 'fireworks') reportedAt = 0;      // always report the key that closes the screensaver
    reportActivity();
    var k = e.keyCode;
    if (backGuard) {                                  // the BACK that opened Recently opened is still held (see guarded)
      if ((k === K.BACK || k === K.ESC) && guarded()) { e.preventDefault(); return; }
      backGuard = 0;
    }
    if (hook('introKey')) { e.preventDefault(); S.okDown = k === K.OK; return; }
    if (S.mode === 'fireworks') {
      e.preventDefault();
      S.okDown = k === K.OK;           // so the matching keyup / auto-repeat does nothing
      dismissFireworks();
      return;
    }
    var L = topLayer();
    if (L && L.onMedia && L.onMedia(k, e)) { e.preventDefault(); return; }
    var typing = !!(L && L.onChar);    // a screen with a keyboard: letters and Backspace belong to it
    var back = k === K.BACK || k === K.ESC || (k === K.BKSP && !typing), dir = DIRS[k];
    if (back) actionId++;
    if (back || dir || k === K.OK) e.preventDefault();
    if (typing && (k === K.BKSP || (e.key && e.key.length === 1))) { e.preventDefault(); return L.onChar(k === K.BKSP ? '\b' : e.key); }
    if (k === K.OK) {
      if (S.okDown) return;            // auto-repeat while held
      S.okDown = true;
      if (S.mouseHold || (S.focus === pointerPressedEl && Date.now() - pointerPressedAt < 150)) return;
      if (S.mode === 'menu') return menuPick();
      if (S.mode === 'move') return endMove();
      if (S.mode === 'ccmove') return endCcMove();
      var el = S.focus, held = holdAction(el);
      if (!held) return activate(el);
      var h = S.hold = { el: el, timer: 0 };
      h.timer = setTimeout(function () {
        if (S.hold !== h) return;
        S.hold = null;
        if (S.okDown && h.el === S.focus && h.el.isConnected && reachable(h.el) && !document.hidden) held();
      }, LONG_MS);
      return;
    }
    if (S.hold || (S.backHold && !back)) cancelHold();
    if (S.mode === 'menu') {
      var n = S.menuItems.length;
      if (k === K.UP) { S.menuSel = (S.menuSel + n - 1) % n; paintMenu(); }
      else if (k === K.DOWN) { S.menuSel = (S.menuSel + 1) % n; paintMenu(); }
      else if (back || k === K.LEFT || k === K.RIGHT) closeMenu();
      return;
    }
    if (S.mode === 'move') {
      if (k === K.LEFT) moveBy(-1);
      else if (k === K.RIGHT) moveBy(1);
      else if (back) endMove();
      return;
    }
    if (S.mode === 'ccmove') {
      if (dir) ccMoveBy(dir); else if (back) endCcMove();
      return;
    }
    if (L) {
      if (back) { if (!(L.onBack && L.onBack())) popLayer(L); return; }
      if (dir && !(L.onKey && L.onKey(dir))) navigate(dir);
      return;
    }
    if (back) {
      // BACK acts at once. Holding it opens the recent apps: the backend sees the long press in every app (tv/aurorad.js)
      if (e.repeat) return;
      if (S.cc && wallpaperAdjusting) return adjustWallpaper(false);
      // opened over another app by the Settings button: BACK goes back to that app
      if (S.cc) { var from = ccFrom; dismissDrawer(); if (from) launch(from); return; }
      return goBack();
    }
    if (!dir) return;
    if (S.cc && (dir === 'left' || dir === 'right') && S.focus && S.focus.dataset.act === 'brightness')
      return setBrightness(S.pic.backlight + (dir === 'left' ? -5 : 5));
    if (S.cc && wallpaperAdjusting && (dir === 'left' || dir === 'right'))
      return changeWallpaper({ direction: dir === 'left' ? -1 : 1 });
    if (S.cc && (dir === 'left' || dir === 'right') && S.focus && S.focus.dataset.act === 'pictureCycle') {
      var ready = S.pic.pictureMode && (picturePending || Date.now() - pictureAt < 2000);
      return (ready ? Promise.resolve() : refreshPicture()).then(function () {
        if (!S.cc || topLayer() || !S.focus || S.focus.dataset.act !== 'pictureCycle') return;
        var presets = picturePresets();
        if (!presets.length) return hook('picturePanel');
        var selected = currentPicturePreset(presets);
        var at = presets.findIndex(function (p) { return selected && p.id === selected.id; });
        var next = at < 0 ? (dir === 'left' ? presets.length - 1 : 0) :
          (at + (dir === 'left' ? presets.length - 1 : 1)) % presets.length;
        return selectPicturePreset(presets[next]);
      });
    }
    navigate(dir);
  });
  document.addEventListener('keyup', function (e) {
    var k = e.keyCode;
    if (k === K.BACK || k === K.ESC) backGuard = 0;  // let go: BACK works normally again
    if (k !== K.OK) return;
    S.okDown = false;
    var h = S.hold; if (!h) return;
    clearTimeout(h.timer); S.hold = null;
    if (h.el === S.focus) activate(h.el);
  });

  function focusable(t) { return t && t.closest ? t.closest('.f') : null; }
  var mouseX = -1, mouseY = -1, pointerPressedAt = 0, pointerPressedEl = null;
  document.addEventListener('mousemove', function (e) {
    // ignore "moves" caused by content scrolling under a resting pointer
    if (e.clientX === mouseX && e.clientY === mouseY) return;
    poke();
    mouseX = e.clientX; mouseY = e.clientY;
    if (S.mouseHold && !S.mouseHold.fired && (Math.abs(e.clientX - S.mouseHold.x) > 12 || Math.abs(e.clientY - S.mouseHold.y) > 12 ||
        !S.mouseHold.el.contains(e.target))) {
      clearTimeout(S.mouseHold.timer); S.mouseHold = null;
    }
    if (S.mode === 'fireworks' || S.mode === 'move' || S.mode === 'ccmove') return;
    var row = e.target.closest && e.target.closest('#menu .mi');
    if (S.mode === 'menu') { if (row) { S.menuSel = +row.dataset.i; paintMenu(); } return; }
    var el = focusable(e.target);
    if (el && el !== S.focus && reachable(el)) setFocus(el);
  });
  document.addEventListener('mousedown', function (e) {
    poke();
    S.swallowClick = 0;
    if (S.mode === 'fireworks') reportedAt = 0;
    reportActivity();
    if (e.button !== 0) return;
    pointerPressedAt = Date.now();
    pointerPressedEl = focusable(e.target);
    if (S.hold) { clearTimeout(S.hold.timer); S.hold = null; }
    if (S.mode === 'fireworks') { S.swallowClick = Date.now() + 1000; dismissFireworks(); return; }
    if (S.mode === 'menu') { if (!$('menu').contains(e.target)) { closeMenu(); S.swallowClick = Date.now() + 1000; } return; }
    if (S.mode === 'move') { endMove(); S.swallowClick = Date.now() + 1000; return; }
    if (S.mode === 'ccmove') { endCcMove(); S.swallowClick = Date.now() + 1000; return; }
    if (!topLayer() && S.cc && !$('cc').contains(e.target)) { dismissDrawer(); S.swallowClick = Date.now() + 1000; return; }
    var el = pointerPressedEl;
    if (el && !reachable(el)) return;
    var held = holdAction(el);
    if (!held) return;
    var h = S.mouseHold = { el: el, x: e.clientX, y: e.clientY, timer: 0, fired: false };
    h.timer = setTimeout(function () {
      if (S.mouseHold !== h || !h.el.isConnected || !reachable(h.el) || document.hidden) return;
      h.fired = true;
      held();
    }, LONG_MS);
  });
  document.addEventListener('mouseup', function () {
    if (S.mouseHold) {
      clearTimeout(S.mouseHold.timer);
      if (S.mouseHold.fired) S.swallowClick = Date.now() + 1000;
      S.mouseHold = null;
    }
  });
  window.addEventListener('blur', function () { cancelHold(); S.okDown = false; });
  document.addEventListener('click', function (e) {
    if (S.mouseHold) {
      clearTimeout(S.mouseHold.timer);
      if (S.mouseHold.fired) S.swallowClick = Date.now() + 1000;
      S.mouseHold = null;
    }
    if (S.swallowClick > Date.now()) { S.swallowClick = 0; return; }
    if (S.mode === 'menu') {
      var row = e.target.closest('#menu .mi');
      if (row) { S.menuSel = +row.dataset.i; menuPick(); }
      return;
    }
    if (S.mode !== 'nav') return;
    var el = focusable(e.target); if (!el || !reachable(el)) return;
    setFocus(el);
    if (el.matches('input[type="range"]')) return;
    var wallpaperStep = e.target.closest('[data-wall-step]');
    if (wallpaperStep && wallpaperAdjusting && el.dataset.act === 'wallpaperCycle')
      return changeWallpaper({ direction: Number(wallpaperStep.dataset.wallStep) });
    if (el.dataset.act === 'brightness') {
      var r = el.querySelector('.track').getBoundingClientRect();
      if (e.clientX >= r.left - 10 && e.clientX <= r.right + 10) setBrightness((e.clientX - r.left) / r.width * 100);
      return;
    }
    activate(el);
  });
  var wheelAt = 0;
  document.addEventListener('wheel', function (e) {
    poke();
    if (S.mode === 'fireworks') return dismissFireworks();
    // 2.6.5: the Magic Remote wheel moves the focus up and down in settings and every other screen over Home.
    var L = topLayer();
    if (S.mode === 'nav' && !S.cc && L && !L.catalog && Math.abs(e.deltaY) >= 1) {
      var now = Date.now(); if (now - wheelAt < 120) return; wheelAt = now;
      var dir = e.deltaY > 0 ? 'down' : 'up';
      if (!(L.onKey && L.onKey(dir))) navigate(dir);
      return;
    }
    if (S.mode !== 'nav' || S.cc || L) return;
    if (S.view === 'home') {
      if ($('dock').contains(S.focus) || $('hdmiRow').contains(S.focus)) navigate(e.deltaY > 0 ? 'right' : 'left'); else focusDock();
    } else { var gw = viewEl().querySelector('.gridWrap'); if (gw) { stopGridMotion(); gw.scrollTop += e.deltaY; } }
  }, { passive: true });

  /* ------------------------------------------------------------ data */
  var direct = false;
  function fetchAll() {
    return api('/apps?home=1').then(function (r) {
      // A previously installed daemon ignores the query flag.
      if (Array.isArray(r.dock)) return r;
      return api('/dock').then(function (d) { r.dock = d.dock; return r; });
    }).then(function (r) { direct = false; return r; }).catch(function () {
      // A cold page may precede aurorad. Keep a populated dock usable during startup.
      if (S.known.length && performance.now() < 15000) throw new Error('Waiting for Aurora');
      return directApps().then(function (apps) {
        direct = true;
        var saved = load('dock', null);
        return { apps: apps, dock: Array.isArray(saved) ? saved : defaultDock(apps) };
      });
    });
  }
  var drawnApps = '', drawnDock = '';
  // Apps Aurora uses behind the scenes (the owner, 2026-12-12): the PC player (the PC tab plays films in it), LG Input
  // Hook (carries the remote's buttons to Aurora). Never listed (Apps, app pickers,
  // Hidden apps), but still known by S.apps so recent apps and messages show their names and icons. S.known is the full
  // list, kept for the cache.
  var HELPER_APPS = [PLEX_APP, 'org.webosbrew.inputhook'];
  function indexApps(list) {
    S.apps = Object.create(null);
    S.known = []; S.all = [];
    if (!Array.isArray(list)) return;
    list.forEach(function (app) {
      if (!app || typeof app.id !== 'string' || !appAllowed(app.id)) return;
      if (typeof app.title !== 'string') app = Object.assign({}, app, { title: app.id });
      S.apps[app.id] = app;
      S.known.push(app);
      if (HELPER_APPS.indexOf(app.id) < 0) S.all.push(app);
    });
  }
  function redrawApps(persist) {
    var sig = JSON.stringify(S.known), dock = JSON.stringify(S.dock);
    var changed = sig !== drawnApps, moved = dock !== drawnDock;
    if (!changed && !moved) return;
    drawnApps = sig; drawnDock = dock;
    if (persist && changed) { store('apps', S.known); hook('apps', S.all); }
    if (persist && moved) store('dock', S.dock);
    renderDock();
    if (S.view === 'apps') renderAppGrid();
    else if (moved) paintAppGrid();
  }
  var refreshRead = null, refreshRetry = 0, dockRevision = 0;
  function retryHome(ms) {
    refreshRetry = setTimeout(function () {
      if (!document.hidden) refresh();
      else refreshedAt = 0;
    }, ms);
  }
  function refresh() {
    if (refreshRead) return refreshRead;
    clearTimeout(refreshRetry);
    var revision = dockRevision;
    refreshRead = fetchAll().then(function (r) {
      if (S.mode === 'move' || S.mode === 'menu' || S.hold || S.mouseHold || revision !== dockRevision) {
        retryHome(750); return;
      }
      indexApps(r.apps);
      S.dock = (Array.isArray(r.dock) ? r.dock : []).filter(function (id) { return S.apps[id]; });
      redrawApps(true);
      if (direct) retryHome(performance.now() < 90000 ? 3000 : 60000);
      else {
        refreshedAt = Date.now();
        retryDockIcons();
        if (!window.Aurora.cfgLoaded) window.Aurora.readSettings();
      }
    }).catch(function (e) {
      var starting = performance.now() < 90000;
      if (!starting) toast('Could not read installed apps: ' + (e && e.message || 'unknown'));
      retryHome(starting ? 1500 : 10000);
    }).then(function () { refreshRead = null; });
    return refreshRead;
  }

  function launchParams() {
    try { return JSON.parse((window.PalmSystem && window.PalmSystem.launchParams) || '{}') || {}; } catch (e) { return {}; }
  }
  var paramsAt = 0;                        // a launch with a job just came in: the page becoming visible must not undo it
  /* Each launch from the backend carries the time it was made (_t). webOS can hand Aurora its previous parameters again
   * on a later relaunch (the Home button used to bring back the fireworks that were last started over HDMI), so only a
   * launch newer than every one already handled is acted on, and one older than 30 s is ignored. */
  var handledT = 0;
  function fresh(p) {
    if (!p || typeof p !== 'object') return {};
    if (p._t) {
      if (handledT > Date.now() + 60000) handledT = 0;          // the TV's clock was set back
      if (p._t <= handledT || Math.abs(Date.now() - p._t) > 30000) return null;
      handledT = p._t;
    }
    return p;
  }
  function goHome() {
    paramsAt = Date.now();
    if (S.view === 'home' && !S.layers.length && !S.cc && S.mode === 'nav') return;
    closeOverlays();
    if (S.view !== 'home') showView('home', false, true); else focusDock();
  }
  /* Holding BACK in another app opens Recently opened while BACK is still down. Until it is let go (4 s at most), its
   * auto-repeat must not close the screen again, and webOS's own long-BACK action (it opens Home after about 1.5 s) must
   * not take it away: both used to make the screen flicker and Recently opened vanish. */
  var backGuard = 0, shownAt = 0;
  function guarded() { return backGuard && Date.now() - backGuard < 4000; }
  function justShown() { return document.hidden || Date.now() - shownAt < 1000; }
  // relaunch: Aurora was already running and was opened again (Home button, BACK out of an app, a remote button)
  // Native Home delegates editing to these same menus, including profile-aware dock changes.
  function homeMenu(id, input) {
    goHome();
    var request = ++actionId, original = S.focus;
    function show() {
      if (request !== actionId || S.view !== 'home' || S.cc || topLayer() || S.mode !== 'nav') return true;
      var node = input ? inputChip(id) : dockTile(id);
      if (!node || !node.isConnected) return false;
      if (input) openInputMenu(node); else openMenu(node);
      return true;
    }
    if (show()) return;
    (input ? loadInputs() : refresh()).then(function () {
      if (original && original.isConnected && S.focus !== original) return;
      if (!show()) toast('This shortcut is no longer on Home');
    });
  }
  function handleParams(p, relaunch) {
    if (OVERLAY && p && p.prepareDrawer) {
      if (!relaunch && !S.cc && !topLayer() && !handledT) {
        hook('prepareCC');
        void $('cc').offsetHeight;
      }
      return;
    }
    p = fresh(p);
    if (!p) return;
    if (OVERLAY && /^(0|10|30|50|100)$/.test(p.screenGlass)) {
      window.Aurora.cfg.screenGlass = p.screenGlass;
      if (document.documentElement.dataset.screenGlass !== p.screenGlass) document.documentElement.dataset.screenGlass = p.screenGlass;
    }
    clearTimeout(hideGuard);
    parkDrawer = false;
    var request = ++fireworksRequest;
    endBlackout(true);
    if (p.fireworks) {
      if (!p.fwAuto) return showFireworks(p.fwSpeed, p.fwToken);
      // The foreground can change while webOS is still opening the overlay.
      function accepted(reply) {
        if (request !== fireworksRequest || document.hidden || !reply.accepted) {
          if (reply.accepted) reportFireworks(false, p.fwToken);
          if (request === fireworksRequest && OVERLAY && !S.cc && !topLayer()) endOverlay();
          return;
        }
        showFireworks(p.fwSpeed, p.fwToken, true);
      }
      return api('/screensaver', { showing: true, overlay: OVERLAY, token: p.fwToken }, 2000, true)
        .then(accepted, function () { accepted({ accepted: false }); });
    }
    if (p.stopFireworks) {
      paramsAt = Date.now();
      if (S.mode === 'fireworks') dismissFireworks();
      else if (OVERLAY && !S.cc && !topLayer()) endOverlay();
      return;
    }
    stopFireworks();
    // GREEN held: the menus one step brighter. In a player it is the player's own button.
    if (p.uiLight) return document.documentElement.classList.contains('uiPlaying') || document.querySelector('.plexPlayer') ? undefined : hook('uiLight');
    if (p.readSettings) return window.Aurora.readSettings();   // changed by a button of the remote
    if (p.controlCenter) {                 // toggle, so the same remote button closes it again
      paramsAt = Date.now();
      if (S.cc) {
        // Dismiss only the drawer's children. An orphan panel could keep the overlay open with no focus.
        actionId++; closeMenu();
        if (ccBase >= 0 && S.layers.length > ccBase) popLayer(S.layers[ccBase]);
        var back = ccFrom; dismissDrawer(p._t); if (back) launch(back);
      }
      else if (OVERLAY) {
        closeOverlays(true); openCC(p._t, relaunch); ccFrom = p.returnTo || '';
      }
      else {
        // In Aurora: over whatever is on screen (the TV submenu, a playing title, settings), which stays below it.
        cancelHold(); if (S.mode === 'move') endMove(); closeMenu();
        S.layers.filter(function (L) { return L.inputPicker; }).forEach(function (L) { popLayer(L); });
        openCC(p._t); ccFrom = p.returnTo || '';
      }
      return;
    }
    if (p.inputs) {
      paramsAt = Date.now();
      // The Input button opens the picker over whatever is on screen (the TV submenu, a playing title, settings) and
      // closes it again; it no longer closes those screens and drops the viewer on Home.
      var picker = S.layers.filter(function (L) { return L.inputPicker; })[0];
      if (picker) {
        popLayer(picker);
        dismissPicker();
        return;
      }
      if (OVERLAY) { closeOverlays(true); if (screenGlassOn()) inputGlass(); else discardScreenGlass(); }
      else { cancelHold(); if (S.mode === 'move') endMove(); closeMenu(); if (S.cc) closeCC(); }
      hook('inputMenu');
      return;
    }
    if (p.recents) {
      paramsAt = Date.now();
      if (p.hold && !OVERLAY) backGuard = Date.now();
      var instant = justShown();             // coming from another app: appear at once, no slide while Aurora is redrawn
      closeOverlays(true);
      hook('openRecents', p.recent, { instant: OVERLAY || instant, returnTo: p.returnTo });
      return;
    }
    if (!OVERLAY && p.open === 'picturePanel' && (p.presetEditor === 'add' || p.presetEditor === 'rename')) {
      paramsAt = Date.now(); closeOverlays();
      var pictureAction = ++actionId;
      return Promise.all([refresh(), refreshPicture()]).then(function () {
        if (actionId !== pictureAction || S.cc || topLayer() || document.hidden) return;
        hook('picturePanel', p.presetEditor, p.presetId);
      });
    }
    if (!OVERLAY && p.open === 'profile' && (p.profileEditor === 'add' || p.profileEditor === 'edit')) {
      paramsAt = Date.now(); closeOverlays();
      var profileAction = ++actionId;
      return refresh().then(function () {
        if (actionId !== profileAction || S.cc || topLayer() || document.hidden) return;
        hook('profile', p.profileEditor, p.person);
      });
    }
    if (!OVERLAY && typeof p.settingsCategory === 'string') {
      paramsAt = Date.now(); closeOverlays();
      return hook(p.television === true ? 'tvSettings' : 'aurora', undefined, p);
    }
    if (!OVERLAY && typeof p.confirmAppRemoval === 'string') {
      paramsAt = Date.now(); closeOverlays(); showView('apps');
      var removeId = p.confirmAppRemoval, pendingRemoval = ++actionId;
      return refresh().then(function () {
        if (actionId !== pendingRemoval || S.view !== 'apps' || S.cc || topLayer() || document.hidden) return;
        if (window.auroraLocalKey && S.apps[removeId] && S.apps[removeId].removable) confirmUninstall(removeId);
        else toast('This app cannot be deleted');
      });
    }
    if (!OVERLAY && p.pickApps === true) { paramsAt = Date.now(); closeOverlays(); return startPicking(); }
    if (!OVERLAY && typeof p.homeMenu === 'string' && p.homeMenu) {
      paramsAt = Date.now(); return homeMenu(p.homeMenu, p.inputMenu === true);
    }
    if (p.view === 'plex' || p.open === 'openPlex') {
      paramsAt = Date.now(); closeOverlays(true);
      if (!p.resumePc) S.pcFromScarlet = p.returnToScarlet === true && !OVERLAY;
      return openPlex(p.resumePc === true);
    }
    if (p.view && VIEW_IDS[p.view]) { paramsAt = Date.now(); closeOverlays(); showView(p.view); return; }
    if (p.catalog === 'tv' || p.catalog === 'anime') {
      paramsAt = Date.now(); closeOverlays(); return openCatalog(p.catalog, p.initialId, p.episode, p.season, p.section, p.returnToScarlet === true && !OVERLAY, p.detailsOnly === true);
    }
    if (p.open === 'pixelCleaning' && p.returnToScarlet === true && !OVERLAY) {
      paramsAt = Date.now(); closeOverlays(); hook('pixelCleaning', true); return;
    }
    if (p.open && HOOKS[p.open]) { paramsAt = Date.now(); closeOverlays(); hook(p.open); return; }   // from the overlay
    // Back from Aurora TV Player (2.6.3): the TV catalog stayed open under the player; it shows the episode list again
    // (its own visibility handler picks the last episode up). Without a catalog (Aurora restarted), the TV tab opens.
    if (p.returnToCatalog && !OVERLAY) {
      paramsAt = Date.now();
      if (S.cc) closeCC();
      closeMenu();
      var catalogLayer = S.layers.filter(function (L) { return L.catalog && L.kind === 'tv'; })[0];
      if (catalogLayer) {
        while (topLayer() && topLayer() !== catalogLayer) popLayer(topLayer());
        if (catalogLayer.onFocus) catalogLayer.onFocus();
      } else { closeOverlays(); openCatalog('tv'); }
      return;
    }
    if (OVERLAY) { openCC(); return; }
    // the Home button, and anything else that opens Aurora: its Home tab (not webOS's own long-BACK relaunch, see above)
    // aurorad closed the web browser just before the TV ran out of memory (tv/aurorad.js memoryGuard, 2.5.2)
    if (p.memoryNote) toast('The web browser was closed: the TV was about to run out of memory.');
    if (p.home) { actionId++; return goHome(); }
    if (relaunch && !guarded()) goHome();
  }
  document.addEventListener('webOSRelaunch', function (e) {
    var d = e && e.detail;
    var params = d && Object.keys(d).length ? d : launchParams();
    if (OVERLAY && params.prepareDrawer) return;
    var dismissing = OVERLAY && ((params.controlCenter && S.cc) ||
      (params.inputs && S.layers.some(function (layer) { return layer.inputPicker; })));
    try { handleParams(params, true); }
    finally {
      // A delayed second press can have already hidden the window synchronously.
      if (!dismissing && window.PalmSystem && typeof window.PalmSystem.activate === 'function') window.PalmSystem.activate();
    }
  });
  var refreshedAt = 0, visT = 0;
  document.addEventListener('visibilitychange', function () {
    S.okDown = false;
    clearTimeout(visT);
    if (document.hidden) {            // another app took over
      clearTimeout(hideGuard);
      if (OVERLAY) discardScreenGlass();
      clearTimeout(clockTimer); clearTimeout(pictureTimer);
      actionId++; fireworksRequest++;
      cancelHold();
      endBlackout(true);
      // A suspended window may get neither transitionend nor its fallback timer.
      finishDrawer();
      if (S.mode === 'fireworks') dismissFireworks();
      playbackActivity();
      return;
    }
    shownAt = Date.now();
    tick();
    if (OVERLAY) revealDrawer();
    if (S.cc && !drawerMoving) refreshPicture();
    else if (S.cc && !pictureRead) schedulePicture();
    if (OVERLAY) return;
    prepareIdleDrawer();
    // The HDMI dots on Home are read at once when Aurora comes back (the TV answers in about 20 ms), not after the
    // slide-in delay or the next poll.
    loadInputs();
    playbackActivity();
    if (topLayer()?.catalog) topLayer().syncFocus(true);
    else if (S.mode !== 'fireworks' && Date.now() - paramsAt > 1500 && !guarded()) closeOverlays();
    // after the page and whatever opened it (recent apps, control center) have finished sliding in: rebuilding the dock
    // or decoding a wallpaper during the animation is what made it stutter
    visT = setTimeout(function () {
      flushWallpaper();
      if (Date.now() - refreshedAt > 60000) refresh();
      hook('visible');
    }, 700);
  });

  /* ------------------------------------------------------------ boot */
  function idleWork(run) {
    if (window.requestIdleCallback) window.requestIdleCallback(run, { timeout: 1200 });
    else setTimeout(run, 40);
  }
  function prepareIdleDrawer() {
    if (S.cc || document.hidden) return;
    requestAnimationFrame(function () {
      idleWork(function () {
        if (document.hidden || S.cc) return;
        if (!$('cc').classList.contains('prepared')) restoreCcText();
        hook('prepareCC');
      });
    });
  }
  function startHome() {
    indexApps(load('apps', []));
    var cachedInputs = load('inputs', null);
    if (cachedInputs && Array.isArray(cachedInputs.inputs)) {
      S.inputs = cachedInputs.inputs.filter(validInput);
      S.logos = cachedInputs.logos || {};
      inputsSignature = JSON.stringify([S.inputs, S.logos]);
    }
    tick(); paintTemperature();
    if (OVERLAY) return;
    $('pcTab').run = openPlex;
    $('tvTab').run = function () { return openCatalog('tv'); };
    $('animeTab').run = function () { return openCatalog('anime'); };
    $('qsBtn').innerHTML = UI.sliders;
    $('tabs').firstElementChild.classList.add('on');
    var cachedDock = load('dock', []);
    S.dock = Array.isArray(cachedDock) ? cachedDock.filter(function (id) { return !!S.apps[id]; }) : [];
    // Start I/O without waiting for a timer. Cached controls are ready before the first response.
    loadInputs(); refresh();
    if (S.inputs.length) renderInputs();
    poke(); redrawApps();
    startWallpaper();
    prepareIdleDrawer();
  }
  function homeInfo(data, revision) {
    if (data.weather && JSON.stringify(data.weather) !== JSON.stringify(weatherCfg)) {
      weatherCfg = data.weather; store('weatherCfg', weatherCfg);
    }
    window.Aurora.mediaStatus = data.mediaStatus;
    if (revision === wallpaperRevision && !wpBusy) updateWallpaper(data.wallpaper);
    idleWork(function () {
      if (document.hidden) return;
      updateWeather();
      if (data.mediaStatus && data.mediaStatus.configured) loadAsset('media.js').catch(function () {});
      if (prefersThemedPc() && !$('pcTab').classList.contains('hidden') && !S.cc && !topLayer()) {
        preparePc().then(function () { return window.Aurora.pcCatalog.warm(); }).catch(function () {});
      }
    });
  }
  if (!OVERLAY) {
    // Only Home reports ordinary starts. A fresh overlay process is expected on each open.
    setTimeout(function () {
      var nav = performance.getEntriesByType && performance.getEntriesByType('navigation')[0];
      reportLauncher('start', 'page ready ' + Math.round(nav ? nav.domContentLoadedEventEnd : performance.now()) + ' ms' +
        (document.hidden ? ', hidden' : '') + ', JS heap ' +
        (performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1e6) + ' MB' : '?'));
    }, 3000);
    // Keep the 2 s HDMI and 5 s wallpaper checks while Home is visible. Both pause in the background.
    setInterval(function () {
      if (!document.hidden && !drawerMoving && S.mode !== 'fireworks' && !S.layers[0]?.catalog) updateWallpaper();
    }, 5000);
    setInterval(function () {
      if (!document.hidden && S.view === 'home' && !S.cc && !topLayer() && S.mode === 'nav') loadInputs();
    }, 2000);
  }
  window.Aurora = {
    actionVersion: function () { return actionId; },
    catalogActivity: function () { poke(); reportActivity(); }, API: API, S: S, K: K, SVG: SVG, UI: UI, KIND_ICONS: KIND_ICONS, ICONS: ICONS, hooks: HOOKS, overlay: OVERLAY, endOverlay: endOverlay,
    openPlex: openPlex, openNativePlex: openNativePlex,
    openPcSettings: function () { return openNativePlex({ aurora: { settings: true } }); },
    MODES: PICTURE_MODES, MODE_NAMES: MODE_NAMES, RANGE_NAMES: RANGE_NAMES, picturePresets: picturePresets,
    allPicturePresets: allPicturePresets, selectPicturePreset: selectPicturePreset,
    currentPicturePreset: currentPicturePreset,
    startHome: startHome, homeInfo: homeInfo, wallpaperRevision: function () { return wallpaperRevision; },
    applyDrawerSettings: applyDrawerSettings, afterDrawer: afterDrawer, lazyHook: lazyHook, api: api, store: store, load: load, loadAsset: loadAsset, toast: toast, hint: hint, iconURL: iconURL, makeTile: makeTile, titleOf: titleOf,
    setFocus: setFocus, focusDock: focusDock, activeTab: activeTab, pushLayer: pushLayer, popLayer: popLayer, closeLayers: closeLayers, topLayer: topLayer,
    showMenu: showMenu, showView: showView, openCC: openCC, closeCC: closeCC, tryLaunch: tryLaunch, launch: launch, launchFirst: launchFirst,
    renderDock: renderDock, saveDock: saveDock, setMode: setMode, refreshPicture: refreshPicture, setSleep: setSleep, refreshStatus: refreshStatus,
    invalidateDrawer: function () { drawerLayout = null; }, paintPicture: paintPicture,
    paintPixelCleaning: paintPixelCleaning, needBackend: needBackend,
    inputById: inputById, inputName: inputName, inputIcon: inputIcon, inputState: inputState, INPUT_STATES: INPUT_STATES,
    renderAppGrid: renderAppGrid,
    renderInputs: renderInputs, loadInputs: loadInputs, changeInput: changeInput, launchParams: launchParams,
    closeOverlays: closeOverlays, scrollDock: scrollDock,
    goHome: goHome, applyCcOrder: applyCcOrder, blackout: blackout, renderCcRound: renderCcRound, renderCcGrid: renderCcGrid,
    wallpaperEdit: wallpaperEdit,
    renderTabs: renderTabs, OPTIONAL_TABS: OPTIONAL_TABS, CC_GRID_DEFAULT: CC_GRID_DEFAULT,
    CC_BUTTONS: CC_BUTTONS, CC_DEFAULT: CC_DEFAULT, CC_FEATURE_IDS: CC_FEATURE_IDS, ccName: ccName,
    weatherPlace: function () { return weatherCfg; },
    CLOCK_ZONES: CLOCK_ZONES, paintClock: function () { paintClock(); paintTemperature(); },
    setWeatherPlace: function (w) { weatherCfg = w; store('weatherCfg', w); updateWeather(); },
    changeGlassBase: changeGlassBase, placeGlass: placeGlass, discardScreenGlass: discardScreenGlass, dismissPicker: dismissPicker,
    startFireworks: startFireworks, reportActivity: function () { reportedAt = 0; reportActivity(); }
  };
  if (OVERLAY) {
    /* In the overlay, whatever needs the whole screen is handed to the launcher (which then comes in front), and launching
     * an app or input ends the overlay. */
    var plainLaunch = tryLaunch;
    var toLauncher = function (params) {
      return function () {
        api('/home').then(function (h) { return plainLaunch(h.launcherId || SELF, params); })
          .catch(function () { return plainLaunch(SELF, params); }).then(function (ok) {
            if (ok) endOverlay(); else toast('Could not open Aurora');
          });
      };
    };
    ACTIONS.apps = toLauncher({ view: 'apps' }); ACTIONS.walls = toLauncher({ view: 'walls' });
    // the saved PC appearance first (2.5.3, knownPcChoice): an empty cache opened the PC player's menu instead
    ACTIONS.plex = function () { return knownPcChoice().then(function () { return prefersThemedPc() ? toLauncher({ view: 'plex' })() : openNativePlex(); }); };
    ACTIONS.recent = function () { cmd('recents'); };
    ['search', 'cinema'].forEach(function (n) { ACTIONS[n] = toLauncher({ open: n }); });
    window.Aurora.loadOverlayApps = function () {
      return api('/apps').then(function (r) {
        indexApps(r.apps || []); store('apps', S.known);
      }).catch(function () {});
    };
    window.Aurora.tryLaunch = tryLaunch = function (id, params) {
      return plainLaunch(id, params).then(function (ok) { if (ok) endOverlay(); return ok; });
    };
  }
  document.addEventListener('DOMContentLoaded', function () {
    handleParams(launchParams());
  });
})();
