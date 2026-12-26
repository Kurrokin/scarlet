'use strict';
/* Scarlet's submenus as the backend sees them (2026-12-23): which one an app belongs to, what Recently opened shows of them, and
   where the Home button goes back to. PC, TV and Anime are one place each for the viewer, whether Scarlet draws it, its web
   player shows an episode, or a player app is in front. */
const SCARLET = 'com.aurora.scarlet', PLAYER = 'com.aurora.scarlet.player';
const MENUS = ['plex', 'tv', 'anime'], PAGES = ['home', ...MENUS, 'apps', 'walls'];
const APPS = { 'com.aurora.pcplayer': 'plex', 'com.aurora.tvplayer': 'tv', 'io.github.kurrokin.rewatched': 'tv', 'io.github.kurrokin.reanime': 'anime' };

module.exports = function places(settings) {
  let page = '', playing = '', left = null;
  /** The submenu an app shows, or ''. */
  const menu = id => id === SCARLET ? page : id === PLAYER ? playing : APPS[id] || '';
  return {
    menu,
    /** Scarlet says with every question which page is open. */
    onPage(name) { if (typeof name === 'string') page = MENUS.includes(name) ? name : ''; },
    onPlay(kind) { playing = MENUS.includes(kind) ? kind : ''; },
    /** Another app or input came in front. Remembers a submenu that was left for something outside of it. */
    onFront(before, now, overlay) {
      if (!now || overlay) return;
      if (menu(now) || now === SCARLET || now === PLAYER) { if (menu(now)) left = null; return; }
      if (menu(before)) left = { id: before, menu: menu(before) };
      else if (before === SCARLET) left = null;
    },
    /** Home pressed outside Scarlet: the app to go back to, SCARLET for the page it still shows, or '' for its Home. */
    back(front, running) {
      if (settings().homeReturns !== true || !left || front === SCARLET || menu(front)) return '';
      // With "keep their place" off the web player lets go of its episode once it is out of sight.
      const waits = left.id !== PLAYER || settings().keepPlaces !== false;
      return left.id !== SCARLET && waits && running.includes(left.id) ? left.id : SCARLET;
    },
    forget() { left = null; },
    /** The name Recently opened keeps: a submenu is one entry, whatever shows it. */
    recentId(id) { const m = settings().scarletHome === true ? menu(id) : ''; return m ? 'menu:' + m : id; },
    /** Submenus are in Scarlet's Recently opened only when the viewer wants them there. Aurora's lists the PC player, as ever. */
    shown(list) {
      // Either launcher may have written the list.
      if (settings().scarletHome !== true) return [...new Set(list.map(id => id === 'menu:plex' ? 'com.aurora.pcplayer' : id))].filter(id => !id.startsWith('menu:'));
      const want = settings().recentMenus || {};
      return [...new Set(list.map(id => APPS[id] ? 'menu:' + APPS[id] : id))].filter(id => !id.startsWith('menu:') || want[id.slice(5)] === true);
    },
    /** Everything an entry may be written as, to take it off the list. */
    names(id) { const m = String(id).startsWith('menu:') ? id.slice(5) : APPS[id]; return m ? ['menu:' + m, ...Object.keys(APPS).filter(a => APPS[a] === m)] : [id]; },
    /** The apps behind an entry, to close them. */
    apps(id) {
      const m = String(id).replace(/^menu:/, '');
      return Object.keys(APPS).filter(a => APPS[a] === m).concat(playing === m ? PLAYER : []);
    }
  };
};
Object.assign(module.exports, { SCARLET, PLAYER, MENUS, PAGES });

/* The settings only Scarlet has. Everything that is not one of the known values goes. */
const THEMES = ['aurora', 'glass', 'midnight', 'black', 'crimson', 'mylook', 'dynamic'];
const PARTS = ['home', 'quick', 'picker', 'recents', 'tv', 'anime', 'pc', 'settings'];
const LAYOUTS = { home: ['crimson', 'tempest', 'stillwater', 'icons'], quick: ['crimson', 'tempest'], picker: ['crimson', 'tempest'], recents: ['crimson', 'tempest'],
  tv: ['crimson'], anime: ['crimson'], pc: ['crimson'], settings: ['crimson'] };
const INPUTS = ['com.webos.app.hdmi1', 'com.webos.app.hdmi2', 'com.webos.app.hdmi3', 'com.webos.app.hdmi4'];
const HEADERS = ['home', 'pc', 'tv', 'anime'];
const TYPES = { ccTime: 'boolean', ccDate: 'boolean', clockDate: 'boolean', headerModes: 'object', themes: 'object', layouts: 'object', recentMenus: 'object', homeInputs: 'object', settingsRows: 'object', wheel: 'object',
  clockWeather: 'string', keepPlaces: 'boolean', homeReturns: 'boolean',
  // Scarlet's newer ones: scarletd checks their values (scarletd/src/settings.rs); this fallback only keeps them.
  pcEpisodes: 'string', submenuSettings: 'string', hdmiButtons: 'string', hdmiPlace: 'string', hdmiSide: 'string', pointerNav: 'string', settingsGlass: 'string', headerArrow: 'boolean', youtubeThumbsAll: 'boolean', animeShelves: 'object', animeHidden: 'object', buttonHolds: 'object',
  hdmiTabs: 'boolean', hdmiTabDynamic: 'boolean', hdmiTabColour: 'boolean', hdmiTabDot: 'boolean', quickInfo: 'boolean', quickInfoBoxes: 'boolean', quickInfoColour: 'boolean', hdmiShrink: 'boolean', hdmiMenuEdge: 'boolean', hdmiTvInfo: 'boolean', pickerLogos: 'boolean',
  pickerDot: 'boolean', pickerOff: 'boolean', hdmiTabPress: 'string', hdmiTabSize: 'string', hdmiTabLookSlim: 'string', hdmiTabLookMedium: 'string', hdmiTabLookLarge: 'string', hdmiTabLookFull: 'string', hdmiTabLookDynamic: 'string', hdmiMenuLayout: 'string', hdmiMenuLook: 'string', hdmiMenuLight: 'string', brightStep: 'string', quickSide: 'string',
  quickArrow: 'string', tvButton: 'string', quickSize: 'string', quickSlider: 'boolean', quickSliderStyle: 'string', appleTile: 'string', pcLogo: 'string', hdmiSymbols: 'string', quickPins: 'object', hdmiLooks: 'object', hdmiMenuHidden: 'object', squares: 'object' };
const pickOf = (from, keys, ok) => Object.fromEntries(keys.filter(k => ok(from[k], k)).map(k => [k, from[k]]));
function clean(settings) {
  const plain = v => v && typeof v === 'object' && !Array.isArray(v);
  const part = (name, make) => { if (!(name in settings)) return; const v = plain(settings[name]) ? make(settings[name]) : null; if (v) settings[name] = v; else delete settings[name]; };
  if (settings.layouts?.quick === 'square' || settings.inputPickerTheme === 'regular') settings.squares = { ...(plain(settings.squares) ? settings.squares : {}),
    ...(settings.layouts?.quick === 'square' ? { quick: true } : {}), ...(settings.inputPickerTheme === 'regular' ? { picker: true } : {}) };
  part('squares', v => pickOf(v, PARTS, x => x === true));
  part('themes', v => pickOf(v, PARTS, x => THEMES.includes(x)));
  part('layouts', v => pickOf(v, PARTS, (x, k) => LAYOUTS[k].includes(x)));
  part('headerModes', v => pickOf(v, HEADERS, x => x === 'glass' || x === 'blend'));
  part('recentMenus', v => pickOf(v, MENUS, x => typeof x === 'boolean'));
  part('homeInputs', v => pickOf(v, INPUTS, x => typeof x === 'boolean'));
  part('settingsRows', v => Object.fromEntries(Object.entries(v).slice(0, 60).filter(([k, rows]) => /^[a-z][\w-]{0,40}$/.test(k) && Array.isArray(rows))
    .map(([k, rows]) => [k, [...new Set(rows.filter(r => typeof r === 'string' && r && r.length <= 80))].slice(0, 40)])));
  part('hdmiMenuHidden', v => Object.fromEntries(['tiles', 'game', 'pages'].filter(k => Array.isArray(v[k]))
    .map(k => [k, [...new Set(v[k].filter(s => typeof s === 'string' && /^[a-zA-Z.]{2,60}$/.test(s)))].slice(0, 40)])));
  part('wheel', v => Object.fromEntries(['anime', 'tv'].filter(k => plain(v[k])).map(k => {
    const keys = x => [...new Set((Array.isArray(x) ? x : []).filter(s => typeof s === 'string' && s.length < 150))].slice(0, 80);
    return [k, { order: keys(v[k].order), hidden: keys(v[k].hidden) }];
  })));
  if (!['off', 'temp', 'both'].includes(settings.clockWeather)) delete settings.clockWeather;
}
/* Before 2.8 Blue Crimson was one list of switches, and its screens for Home, Quick Settings, the picker and Recently opened were
   the ones now called Tempest. The switches become a layout and a theme each. */
function migrate(settings) {
  const old = settings.crimson;
  if (old && typeof old === 'object') {
    const layouts = { ...settings.layouts };
    for (const k of PARTS) if (old[k] === true && !layouts[k]) layouts[k] = 'crimson';
    if (Object.keys(layouts).length) settings.layouts = layouts;
    // Only Scarlet drew it. While Aurora is Home the overall theme is Aurora's too, and it does not know this one.
    if (old.theme === true) {
      if (settings.scarletHome === true) settings.overallTheme = 'crimson';
      else settings.themes = { ...Object.fromEntries(PARTS.map(k => [k, 'crimson'])), ...settings.themes };
    }
  }
  delete settings.crimson;
  // The catalogs and the input picker had a theme setting of their own: they are parts like the others now.
  if (settings.themes === undefined) {
    const themes = {}, named = { Midnight: 'midnight', 'Liquid Glass': 'glass' };
    for (const [part, prefs] of [['tv', settings.scarletTvPrefs], ['anime', settings.scarletAnimePrefs]]) {
      const theme = named[(prefs?.native || prefs)?.theme];
      if (theme) themes[part] = theme;
    }
    if (['aurora', 'glass'].includes(settings.inputPickerTheme)) themes.picker = settings.inputPickerTheme;
    settings.themes = themes;
  }
  // Temperature beside the clock was a switch.
  if (typeof settings.clockTemp === 'boolean' && settings.clockWeather === undefined && settings.clockTemp) settings.clockWeather = 'both';
  clean(settings);
}
Object.assign(module.exports, { TYPES, THEMES, PARTS, LAYOUTS, clean, migrate });
