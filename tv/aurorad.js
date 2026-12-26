#!/usr/bin/env node
/*
 * aurorad - root helper daemon for the Aurora launcher (LG webOS, rooted via Homebrew Channel)
 *
 *  - HTTP API on 127.0.0.1:7777 for the launcher (apps, icons, dock order, Bing wallpaper, launch)
 *  - /cmd/<name> actions used by remote buttons (lginputhook "Execute" -> tvctl.sh)
 *  - Idle watcher: starts the fireworks screensaver after N seconds without remote input
 *  - Screen-off latch: keeps the panel off (even if an app like YouTube wakes it) until you press a key
 *
 * Runs as root from /var/lib/webosbrew/init.d/aurora. No npm dependencies.
 */
'use strict';
// Each /dev/input reader blocks one libuv worker thread forever; give file I/O and DNS room to run.
process.env.UV_THREADPOOL_SIZE = process.env.UV_THREADPOOL_SIZE || '48';
const http = require('http');
const https = require('https');
const fs = require('fs');
const path = require('path');
const cp = require('child_process');
const crypto = require('crypto');
const { performance } = require('perf_hooks');
const mediaIdle = require('./idle');

const BASE = process.env.AURORA_BASE || '/media/developer/aurora';
const CFG_FILE = path.join(BASE, 'config.json');
const DOCK_FILE = path.join(BASE, 'dock.json');
const WP_DIR = path.join(BASE, 'wallpaper');

const DEFAULTS = {
  port: 7777,
  idleSeconds: 15,
  pausedIdleSeconds: 15,               // the screensaver this long after a title is paused (2.5.2); 0 = idleSeconds (2.5.4)
  screensaver: 'aurora',               // 'aurora' = Aurora fireworks (closes on any key), 'native' = LG app
  nativeScreensaverId: 'com.webos.app.screensaver',
  launcherId: 'com.aurora.launcher',
  launchLauncherOnBoot: false,
  homeTakeover: true,                  // Aurora takes LG Home's place (tv/home.js); false gives LG Home back at the next start
  blockLiveTv: true,
  recentsHoldMs: 1000,                 // hold BACK this long, in any app, to open the recent apps (a normal press is ~150 ms)
  lgScreensaver: false,                // LG's own clock screensaver: off (Aurora's fireworks instead); true gives it back
  brightnessStep: 5,
  toasts: true,
  brightnessToasts: false,
  bingMarket: 'en-US',
  weather: { city: 'London', lat: 51.5074, lon: -0.1278 },
  tmdbRegion: 'US',                    // country used for "where to watch"
  // Apps in which the screensaver never starts (besides "media is playing")
  idleIgnoreApps: [],
  // Not shown in Aurora's app lists. LG's "Sports" settings tile cannot be removed with LG's block list (it has a fixed tile)
  hiddenApps: ['com.webos.app.sportsteamsettings'],
  // LG Sports is blocked (the owner, 2026-12-21): its alert services are held down (services.js) and its apps are closed
  // if anything brings them in front. false lets LG Sports work again.
  blockLgSports: true,
  // LG ads and tips on screen stay off: switched off once, then put back off at each start if LG turns them on again.
  blockLgPromotions: true
};

function readJSON(file, fallback) {
  try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch (e) { return fallback; }
}
function readObject(file) {
  const value = readJSON(file, null);
  return value && typeof value === 'object' && !Array.isArray(value) ? value : {};
}
function writeJSON(file, obj) {
  const tmp = file + '.tmp';
  // Only this service reads its files: a new one must not be open to every app again (private-files.js).
  fs.writeFileSync(tmp, JSON.stringify(obj, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, file);
}
const cfg = Object.assign({}, DEFAULTS, readJSON(CFG_FILE, {}));
const independentHome = fs.existsSync(path.join(BASE, 'home-independent'));
const LIVE_TV = 'com.webos.app.livetv';
const liveTvDisabled = cfg.blockLiveTv !== false;
if (liveTvDisabled) cfg.hiddenApps = (Array.isArray(cfg.hiddenApps) ? cfg.hiddenApps : []).concat(LIVE_TV);
if (independentHome) cfg.launcherId = 'com.aurora.launcher';
else if (fs.existsSync(path.join(BASE, 'home-standalone'))) cfg.launcherId = 'com.webos.app.home';
cfg.weather = Object.assign({}, DEFAULTS.weather, cfg.weather || {});

function log() {
  const args = Array.prototype.slice.call(arguments);
  const line = new Date().toISOString() + ' [aurorad] ' + args.join(' ');
  console.log(line);
  keepLine(args.join(' '), line);
}
/* /tmp/aurorad.log is gone after every TV restart, and the owner's reports of 2026-12-11 (SSH not answering, no
   screensaver after a pause) came after one. Lines about the network, power, SSH, the screensaver and the PC player are
   also kept in BASE/logs/aurorad.log (2.5.4), which survives a restart: two files of 256 KB at most (aurorad.log and
   aurorad.log.1), written in the background, at most a few lines a minute. */
const KEEP_LOG = path.join(BASE, 'logs', 'aurorad.log');
const KEEP_LINES = /^(?:network:|LAN:|Wi-Fi|Plex (?:LAN route|server is at)|launcher start|power:|SSH|Homebrew SSH|Restarting unresponsive|Restored the configured|listening on|paused |nothing plays|no screensaver|idle \d|screensaver|closing LG screensaver|PC player|TV player|memory low|front:|nothing in front|Aurora opened|TV power-off|sleep timer|picture mode)/;
let keepQueue = [], keepWriting = false, keepWritten = 0;
function keepLine(text, line) {
  if (!KEEP_LINES.test(text) || keepQueue.length > 200) return;
  keepQueue.push(line + '\n');
  if (!keepWriting) flushKeep();
}
function flushKeep() {
  if (!keepQueue.length) { keepWriting = false; return; }
  keepWriting = true;
  const chunk = keepQueue.join(''); keepQueue = [];
  fs.mkdir(path.dirname(KEEP_LOG), { recursive: true }, () => {
    const rotate = keepWritten++ % 50 === 0;
    fs.stat(KEEP_LOG, (statError, st) => {
      const next = () => fs.appendFile(KEEP_LOG, chunk, () => flushKeep());
      if (rotate && !statError && st.size > 256 * 1024) fs.rename(KEEP_LOG, KEEP_LOG + '.1', next);
      else next();
    });
  });
}
/* Memory for the crash audit. The C4 has 2 GB and often under 100 MB available (Netflix and the inputs preloaded, the
   PC player kept in the background); webOS then ends apps it does not need. A low moment is logged at most every 10
   minutes, with the app in front. */
let launcherEvents = 0, lowMemoryLoggedAt = -Infinity;
// Seconds since the TV started (/proc/uptime), for the cold-start timeline (2.5.5): "launcher start ... | up 44 s".
function uptimeS() {
  try { return Math.round(parseFloat(fs.readFileSync('/proc/uptime', 'utf8'))); } catch (_) { return -1; }
}
function memorySample() {
  let text = '';
  try { text = fs.readFileSync('/proc/meminfo', 'utf8'); } catch (_) {}
  const value = match => match ? Math.round(+match[1] / 1024) : -1;
  const mb = value(/MemAvailable:\s+(\d+)/.exec(text)), swap = value(/SwapFree:\s+(\d+)/.exec(text));
  const short = mb >= 0 && (mb < 150 || (mb < 250 && swap >= 0 && swap < 64));
  const critical = mb >= 0 && (mb < 90 || (mb < 180 && swap >= 0 && swap < 32));
  return { mb, swap, short, critical };
}
function memAvailableMB() { return memorySample().mb; }
function swapFreeMB() { return memorySample().swap; }
/* The crash of 2026-12-09 at 07:41 (TV clock; /var/spool/klog-formatter/previous_fault_kernel_logs.tar.gz): two minutes
   after the TV tab had been switched to "Browser", the LG browser on watched.cx held about 950 MB (two chrome processes,
   417 MB of it graphics memory), swap was full, and this kernel has vm.panic_on_oom=1: running out of memory restarts the
   whole TV instead of ending one app. The guards (2.5.2):
   - every watched.cx page Aurora opens (the TV tab set to Browser) starts in
     a fresh browser, after the heavy apps in the background are closed to make room (openSiteTrip), and the browser is
     closed once the viewer is back in Aurora or another app (siteTripForeground);
   - when memory runs short (under 150 MB available, or under 250 MB with under 64 MB of swap left), heavy apps that are
     not in front are closed: the browser, the PC player, LG's preloaded streaming apps (they
     start again on demand);
   - last resort, only for the browser in front: when memory is about to run out (under 90 MB available, or under 180 MB
     with under 32 MB of swap left) the browser is closed and Aurora opens with a note. Without that the kernel would
     restart the TV a moment later anyway. No other app in front is ever closed.
   A single /proc/meminfo sample every 2 s, or 0.5 s under pressure or in the browser. */
const BROWSER = 'com.webos.app.browser';
const TV_PLAYER = 'com.aurora.tvplayer';
// Scarlet's submenus and its own web player (tv/scarlet.js)
const scarletLib = require('./scarlet');
const PLAYER = scarletLib.PLAYER;
const places = scarletLib(() => settings);
const YOUTUBE = 'youtube.leanback.v4';
const LG_SPORTS = ['com.webos.app.sportsteamsettings', 'com.webos.app.sportsalarm', 'com.webos.tas.sportsalarm'];
const HEAVY_BACKGROUND = [BROWSER, 'com.aurora.pcplayer', 'netflix', 'amazon', 'com.disney.disneyplus-prod',
  'com.apple.appletv', 'youtube.leanback.v4', 'airplay', PLAYER];
let siteTrip = null, memoryGuardAt = -Infinity, memoryBusy = false;
async function closeApp(id, why) {
  const r = await luna('luna://com.webos.applicationManager/closeByAppId', { id }, 4000);
  log('closed', id, '(' + why + '):', r.returnValue === false ? 'refused ' + (r.errorText || '') : 'ok');
  return r.returnValue !== false;
}
async function runningApps() {
  const r = await luna('luna://com.webos.applicationManager/running', {}, 3000);
  return Array.isArray(r?.running) ? r.running.map(app => app.id).filter(Boolean) : [];
}
/* Aurora TV Player (2.6.3, tv/tvplayer-guard.js): while it is in front, its watched.cx page gets tv/tvplayer-page.js over
   the local DevTools port. It stops the media pipeline's false ends (the jump to the next episode after a seek), asks
   "Leave this episode?" on BACK and reports the episode and position. Back to episodes returns to the TV catalog, which
   stays open in Aurora under the player, on the episode last played (GET /tvplayer/last). */
// A missing file (an older recovery copy) must not stop aurorad: the player then works as in 2.6.2.
let tvGuardLib;
try { tvGuardLib = require('./tvplayer-guard'); } catch (err) {
  log('TV player guard unavailable:', err.message);
  tvGuardLib = { createGuard: () => ({ attached: () => false, start() {}, stop() {}, back: async () => null }), parsePath: () => null };
}
/* YouTube (tv/youtube.js): thumbnail size and darker menus, while YouTube is in front. Without the file or the DevTools port
   YouTube stays as it is. */
let youtube = null;
try {
  youtube = require('./youtube')({
    log, inFront: () => actualForeground === YOUTUBE,
    want: () => ({ size: settings.youtubeThumbs || '9', light: uiLight() / 100, all: settings.youtubeThumbsAll === true }),
    save: size => saveSettings({ youtubeThumbs: size })
  });
} catch (err) { log('YouTube options unavailable:', err.message); }
let bluetooth = null;
try {
  const before = path.join(BASE, 'bluetooth-before.json');
  bluetooth = require('./bluetooth')({ luna, log, stream: listen,
    remember: output => writeJSON(before, { output }), recall: () => readJSON(before, {}).output || '' }); } catch (err) { log('Bluetooth list unavailable:', err.message); }
let steadyPicture = null;
try { steadyPicture = require('./steady-picture')({ luna, log,
  first: was => { if (!state.momentPictureWas) { state.momentPictureWas = was; saveState(); } } }); } catch (err) { log('Steady picture unavailable:', err.message); }
try { require('./private-files')({ base: BASE, log }).start(uptimeS()); } catch (err) { log('Own files stay open:', err.message); }
let tvSettings = null;
try { tvSettings = require('./tv-settings')({ base: BASE, luna, log }); } catch (err) { log('TV settings unavailable:', err.message); }
// The stream relay (2.6.3, tv/stream-relay.js): progressive streams for both TV players, so seeks keep playing.
let streamRelay = null;
try { streamRelay = require('./stream-relay'); } catch (err) { log('stream relay unavailable:', err.message); }
let tvPlayback = null;                  // { path, key, season, n, time, duration, at } of the hosted player's episode
let tvLeaving = false, tvOrigin = '';
let tvKept = null;                      // the report that is in Scarlet's list already
/* Where a hosted episode was left, for Scarlet's own list (Continue watching): on BACK, when anything else comes in front and when the
   TV goes off. Each report is written once. Aurora's page reads GET /tvplayer/last itself. */
function keepHostedPosition() {
  if (!tvPlayback || !tvPlayback.key || tvPlayback === tvKept || !fromScarletPlayer()) return;
  try { if (require('./catalog-list').hosted(BASE, tvPlayback, settings.scarletHome === true)) tvKept = tvPlayback; } catch (err) { log('hosted position:', err.message); }
}
function noteTvPlayback(data) {
  const where = tvGuardLib.parsePath(data.path);
  if (!where) return;
  const same = tvPlayback && tvPlayback.path === where.path;
  const time = Number.isFinite(data.time) && data.time >= 0 ? Math.round(data.time) : same ? tvPlayback.time : 0;
  const duration = Number.isFinite(data.duration) && data.duration > 0 ? Math.round(data.duration) : same ? tvPlayback.duration : 0;
  tvPlayback = Object.assign(where, { time, duration, at: Date.now() });
}
const tvGuard = tvGuardLib.createGuard({
  inFront: () => actualForeground === TV_PLAYER,
  relayBase: streamRelay ? 'http://127.0.0.1:' + cfg.port + '/relay/' + streamRelay.TOKEN + '/' : '',
  log,
  onMessage(data) {
    if (data.type === 'rescue') {
      const n = v => (Number.isFinite(+v) ? Math.round(+v) : '?');
      const where = tvGuardLib.parsePath(data.path);
      log('TV player: false end stopped, reload at ' + n(data.at) + ' of ' + n(data.duration) + ' s (from ' + n(data.from) + ', ' + n(data.count) + ')' + (where ? ' in ' + where.path : ''));
      return;
    }
    if (data.type === 'route' || data.type === 'progress' || data.type === 'leave') noteTvPlayback(data);
    if (data.type === 'leave') returnFromTvPlayer('back to episodes').catch(err => log('TV player return:', err.message));
  }
});
// Back to the TV catalog's episodes: Aurora comes in front first (no black gap), then the player is closed.
// Who opened the TV player; after a restart of the service, whoever is Home.
const fromScarletPlayer = () => tvOrigin === SCARLET || (!tvOrigin && settings.scarletHome === true);
async function returnFromTvPlayer(why) {
  if (tvLeaving) return;
  tvLeaving = true;
  try {
    const scarlet = fromScarletPlayer();
    log('TV player:', why, '->', scarlet ? 'Scarlet\'s title page' : 'Aurora\'s episodes');
    keepHostedPosition();                 // before Scarlet comes back and reads its list
    const r = await launch(scarlet ? SCARLET : launcherId(), scarlet ? {} : { returnToCatalog: true });
    if (r.returnValue !== true) log('The launcher did not open from the TV player:', r.errorText || '?');
    tvGuard.stop();
    await closeApp(TV_PLAYER, why);
  } finally { tvLeaving = false; }
}
// A short BACK in the TV player: the page's question ("Leave this episode?") when the guard is attached, else straight
// back to the episodes (2.6.2 sent BACK to the site, which went to its own title page and replayed on the next BACK).
async function tvPlayerBack() {
  const answer = await tvGuard.back();
  if (answer === 'leave') return returnFromTvPlayer('back to episodes');   // the binding message may not come
  if (answer) return;
  await returnFromTvPlayer('BACK');
}
async function openSiteTrip(params) {
  const running = await runningApps(), front = actualForeground;
  if (running.includes(BROWSER) && front !== BROWSER) await closeApp(BROWSER, 'a fresh page for watched.cx');
  for (const id of HEAVY_BACKGROUND) {
    if (id !== BROWSER && running.includes(id) && id !== front) await closeApp(id, 'room for the browser on watched.cx');
  }
  if (running.includes(BROWSER) && front !== BROWSER) await new Promise(resolve => setTimeout(resolve, 700));
  siteTrip = { at: Date.now(), arrived: false };
  log('watched.cx in the browser:', params.target, '| MemAvailable', memAvailableMB() + ' MB, swap free', swapFreeMB() + ' MB');
  return launch(BROWSER, { target: params.target });
}
function siteTripForeground(previous, current) {
  if (!siteTrip) return;
  if (current === BROWSER) { siteTrip.arrived = true; return; }
  if (!siteTrip.arrived || previous !== BROWSER || current === CC_APP) return;
  siteTrip = null;
  // the viewer is back (in Aurora or another app): the page and its video go, with their memory
  setTimeout(() => { if (actualForeground !== BROWSER) closeApp(BROWSER, 'back from watched.cx').catch(() => {}); }, 3000);
}
async function memoryGuard(sample) {
  const { mb, swap, short, critical } = sample;
  if (short && performance.now() - lowMemoryLoggedAt >= 600000) {
    lowMemoryLoggedAt = performance.now();
    log('memory low:', mb + ' MB available,', swap + ' MB swap free, in front:', actualForeground || '?');
  }
  if (!short || (!critical && performance.now() - memoryGuardAt < 20000)) return;
  memoryGuardAt = performance.now();
  const running = await runningApps();
  if (!running.length || !memorySample().short) return;
  const front = actualForeground || await readForeground();
  if (!front) return;
  // A menu or video may have come forward during the previous asynchronous close.
  if (overlayIdle && !overlayVisible && running.includes(CC_APP) && actualForeground !== CC_APP && fwApp !== CC_APP) {
    await closeApp(CC_APP, 'release hidden drawer under memory pressure');
    if (!memorySample().short) return;
  }
  if (nativePanel?.alive() && !nativePanel.active()) {
    await endPanel('memory short');
    if (!memorySample().short) return;
  }
  for (const id of HEAVY_BACKGROUND) {
    if (!running.includes(id) || id === front || id === actualForeground || id === fgApp) continue;
    if (!actualForeground) return;
    await closeApp(id, 'memory short: ' + mb + ' MB available, ' + swap + ' MB swap free');
    if (!memorySample().short) return;
  }
  if (front !== BROWSER || !running.includes(BROWSER) || !memorySample().critical) return;
  if (await readForeground() !== BROWSER) return;
  const now = memorySample();
  if (!now.critical) return;
  siteTrip = null;
  const closed = await closeApp(BROWSER, 'the TV was about to run out of memory: ' + now.mb +
    ' MB available, ' + now.swap + ' MB swap free');
  if (closed && (!actualForeground || actualForeground === BROWSER)) {
    if (primaryHomeId() === SCARLET) { await launchHome(); toast('The web browser was closed: the TV was about to run out of memory.', true); }
    else await launch(launcherId(), { home: true, memoryNote: true });
  }
}
function checkMemory() {
  const sample = memorySample();
  // Sample faster near the cliff or in the browser. Never overlap cleanup passes.
  const watch = actualForeground === BROWSER || (sample.mb >= 0 && sample.mb < 300);
  setTimeout(checkMemory, watch ? 500 : 2000).unref();
  if (memoryBusy || !sample.short) return;
  memoryBusy = true;
  memoryGuard(sample).catch(e => log('memory guard:', e.message)).finally(() => { memoryBusy = false; });
}
setTimeout(checkMemory, 2000).unref();
const pixelCleaning = require('./pixel-cleaning')({ base: BASE, luna, log });

/* ------------------------------------------------------------------ luna */
function luna(uri, params, timeoutMs) {
  return new Promise(function (resolve) {
    cp.execFile('luna-send', ['-n', '1', '-w', String(timeoutMs || 5000), uri, JSON.stringify(params || {})],
      { timeout: (timeoutMs || 5000) + 2000, maxBuffer: 8 * 1024 * 1024 },
      function (err, stdout) {
        const out = String(stdout || '');
        const i = out.search(/[\[{]/);
        if (i < 0) return resolve({ returnValue: false, errorText: err ? String(err.message) : 'no output' });
        try { resolve(JSON.parse(out.slice(i))); }
        catch (e) { resolve({ returnValue: false, errorText: 'bad json' }); }
      });
  });
}

function toast(msg, important) {
  if (!cfg.toasts || (!important && settings.dnd)) return;
  luna('luna://com.webos.notification/createToast',
    { sourceId: 'com.webos.service.secondscreen.gateway', message: msg, noaction: true }, 2000);
}

/* ------------------------------------------------------------ launcher settings (theme, profiles, DND...) */
const SETTINGS_FILE = path.join(BASE, 'settings.json');
const MYLOOK_FILE = path.join(BASE, 'mylook-theme.json');
const SETTING_TYPES = { theme: 'string', intro: 'boolean', notifications: 'boolean', dnd: 'boolean', profiles: 'object', activeProfile: 'string',
  fwSpeed: 'string', ccOrder: 'object', weather: 'object', idleSeconds: 'number', pausedIdleSeconds: 'number', blueHold: 'boolean', ccShown: 'object', ccApps: 'object', profilesOff: 'boolean',
  plexLibs: 'object', plexPlayer: 'string', pcTheme: 'string', pcAppearance: 'string', tvTab: 'string', animeTab: 'string',
  headerHidden: 'object', ccGridShown: 'object', ccGridWidths: 'object', hiddenLauncherApps: 'object', settingsOrder: 'object',
  tvSettingsOrder: 'object', nativeTvSettings: 'boolean', settingsDesign: 'string', scarletHome: 'boolean', scarletTvPrefs: 'object', scarletAnimePrefs: 'object',
  overallTheme: 'string', inputPickerTheme: 'string', inputPickerSize: 'string',
  ccFeatureButtonsManaged: 'boolean', ccPixelButtonsManaged: 'boolean', ccCastTilesManaged: 'boolean', askLgSettings: 'boolean', btOpen: 'boolean', dynamicHeader: 'boolean', clockMerged: 'boolean', barSide: 'string', picturePresets: 'object',
  clockZone: 'string', clockTemp: 'boolean', ccClockZone: 'string', ccTemp: 'boolean',
  ccDimButtonManaged: 'boolean', startOnLauncher: 'boolean', glassTint: 'string', glassTintStrength: 'string',
  hdmiStyle: 'string', hdmiMark: 'string', hdmiOff: 'string', pictureShowAll: 'boolean', pictureHidden: 'object', glassClear: 'string', screenGlass: 'string', uiLight: 'number', youtubeThumbs: 'string',
  ...scarletLib.TYPES };
// A second clock's time zone: an IANA name such as America/New_York, or '' for none.
const TIME_ZONE = /^(?:|UTC|[A-Z][A-Za-z_]+(?:\/[A-Z][A-Za-z_+-]+){1,2})$/;
const GLASS_TINTS = ['none', 'classic', 'blue', 'purple', 'pink', 'red', 'orange', 'gold', 'green', 'teal'];
// How bright the menus are drawn (Quick Settings > Dim menus, and the remote's Guide button): percent.
const UI_LIGHTS = [15, 30, 100];   // 15: Scarlet with Eco mode
const uiLight = () => UI_LIGHTS.includes(settings.uiLight) ? settings.uiLight : 100;
const PC_THEMES = ['aurora', 'classic', 'native', 'cinema', 'fusion', 'showcase'];
const OPTIONAL_TABS = ['plex', 'tv', 'anime', 'apps', 'walls'];
const LARGE_SHORTCUTS = ['pictureCycle', 'wifi', 'bluetooth', 'sleep', 'dashboard', 'wallpaperCycle', 'pixelCleaningBig',
  'airplayBig', 'chromecastBig', 'miracastBig', 'discoveryBig', 'voiceBig', 'webosBig', 'quickSize'];
const SETTINGS_CATEGORIES = ['appearance', 'home', 'quick', 'inputs', 'remote', 'streaming', 'pc', 'apps', 'screensaver', 'profiles', 'privacy', 'system'];
// Screensaver start time: the launcher's setting (seconds, 0 = never) wins over config.json
function idleSecs() {
  const s = settings.idleSeconds;
  return typeof s === 'number' && s >= 0 && s <= 7200 ? s : cfg.idleSeconds;
}
let firstLook = null;
try { firstLook = require('./first-look')({ base: BASE, log }); } catch (err) { log('Dynamic Default unavailable:', err.message); }
// New only where the service never ran: state.json comes with its first start, settings.json not before something is chosen.
const newHere = !!firstLook && !fs.existsSync(SETTINGS_FILE) && !fs.existsSync(path.join(BASE, 'state.json'));
/* Written over a file that a power cut damaged, the next change would lose every other choice. The copy of the last good start
   takes its place, and the damaged file is kept. */
function storedSettings() {
  const now = readObject(SETTINGS_FILE), copy = SETTINGS_FILE + '.bak';
  try {
    if (Object.keys(now).length) fs.copyFileSync(SETTINGS_FILE, copy);
    else if (fs.existsSync(SETTINGS_FILE)) {
      const kept = readObject(copy), found = Object.keys(kept).length > 0;
      fs.renameSync(SETTINGS_FILE, path.join(BASE, 'settings-damaged.json'));
      log('settings.json was damaged:', found ? 'the copy of the last start is used' : 'there is no copy yet');
      if (found) { writeJSON(SETTINGS_FILE, kept); return kept; }
    }
  } catch (err) { log('copy of the settings:', err.message); }
  return now;
}
const settings = newHere ? firstLook.first() : storedSettings();
let refreshBootActivity = () => {};
if (settings.tvTab === 'watched') settings.tvTab = 'integrated';
// Explicit choices survive upgrades. Always send the defaults to replace stale launcher caches.
const RETIRED_SETTINGS = ['tvLaunchMode', 'tvAppId', 'streamingTheme', 'glassTvSettings', 'ccGlassButtonManaged', 'tvSettingsLayout', 'greenHold', 'scarletTvGrid', 'scarletAnimeGrid', 'nativePanels'];
if (settings.uiLight === 50) settings.uiLight = 30;   // the step 2.7.0 had
RETIRED_SETTINGS.forEach(k => { delete settings[k]; });
scarletLib.migrate(settings);
if (newHere) writeJSON(SETTINGS_FILE, settings);
const savedMyLook = readJSON(MYLOOK_FILE, null);
const mylookTheme = ['aurora', 'glass', 'midnight'].includes(savedMyLook?.appearance?.overallTheme) &&
  /^\d{8}-mylook$/.test(savedMyLook?.wallpaper?.id || '') ? savedMyLook : null;
function settingsResponse() {
  // scarletKit: this TV has Scarlet's package or its panel; without them the launchers hide what only Scarlet draws.
  const result = { ...settings, scarlet: true, scarletKit: !!scarletKit() || fs.existsSync(PANEL_FILE), tvTab: settings.tvTab || 'integrated', animeTab: settings.animeTab || 'integrated', blockLiveTv: liveTvDisabled };
  if (mylookTheme) result.mylookBase = mylookTheme.appearance.overallTheme;
  return result;
}
// Only Scarlet has the Bluetooth switch: with Aurora as Home nobody could switch it on again.
const btOpen = () => settings.btOpen !== false || settings.scarletHome !== true;
function saveSettings(change) {
  const oldHome = settings.scarletHome, oldPower = settings.startOnLauncher;
  Object.keys(SETTING_TYPES).forEach(function (k) {
    if (typeof change[k] === SETTING_TYPES[k] && change[k] !== null) settings[k] = change[k];
  });
  if (!['auto', 'aurora-play', 'aurora', 'plxnative'].includes(settings.plexPlayer)) delete settings.plexPlayer;
  if (!PC_THEMES.includes(settings.pcTheme)) delete settings.pcTheme;
  if (!['native', 'previous'].includes(settings.pcAppearance)) delete settings.pcAppearance;
  if (!['integrated', 'app', 'browser', 'livetv'].includes(settings.tvTab)) delete settings.tvTab;
  if (!['integrated', 'app'].includes(settings.animeTab)) delete settings.animeTab;
  if (!scarletLib.THEMES.includes(settings.overallTheme) || (settings.overallTheme === 'mylook' && !mylookTheme))
    delete settings.overallTheme;
  if (!['small', 'medium', 'large'].includes(settings.inputPickerSize)) delete settings.inputPickerSize;
  if (!GLASS_TINTS.includes(settings.glassTint)) delete settings.glassTint;
  if (!['light', 'medium', 'strong'].includes(settings.glassTintStrength)) delete settings.glassTintStrength;
  if (!['split', 'tiles', 'sidebar', 'classic'].includes(settings.settingsDesign)) delete settings.settingsDesign;
  scarletLib.clean(settings);
  if (!['overall', 'aurora', 'glass'].includes(settings.inputPickerTheme)) delete settings.inputPickerTheme;
  if (!['dark', 'glass'].includes(settings.hdmiStyle)) delete settings.hdmiStyle;
  if (!['0', '10', '30', '50', '100'].includes(settings.glassClear)) delete settings.glassClear;
  if (!['0', '10', '30', '50', '100'].includes(settings.screenGlass)) delete settings.screenGlass;
  if (settings.uiLight === 50) settings.uiLight = 30;   // an open page of 2.7.0 can still send it
  if (!UI_LIGHTS.includes(settings.uiLight)) delete settings.uiLight;
  settings.youtubeThumbs = { tiny: '2', small: '6', normal: '9', large: '10' }[settings.youtubeThumbs] || settings.youtubeThumbs;
  if (!/^(?:[1-9]|10)$/.test(settings.youtubeThumbs)) delete settings.youtubeThumbs;
  ['clockZone', 'ccClockZone'].forEach(function (key) {
    if (typeof settings[key] === 'string' && (settings[key].length > 40 || !TIME_ZONE.test(settings[key]))) delete settings[key];
  });
  if (Array.isArray(settings.settingsOrder))
    settings.settingsOrder = [...new Set(settings.settingsOrder.filter(id => SETTINGS_CATEGORIES.includes(id)))];
  else delete settings.settingsOrder;
  if (Array.isArray(settings.tvSettingsOrder)) {
    const categories = ['picture', 'motion', 'sound', 'network', 'sources', 'gaming', 'general', 'pointer', 'access', 'privacy'];
    settings.tvSettingsOrder = [...new Set(settings.tvSettingsOrder.filter(id => categories.includes(id)))];
  } else delete settings.tvSettingsOrder;
  if (settings.barSide !== undefined && !['left', 'right'].includes(settings.barSide)) delete settings.barSide;
  if (Array.isArray(settings.hiddenLauncherApps))
    settings.hiddenLauncherApps = [...new Set(settings.hiddenLauncherApps.filter(id => typeof id === 'string' && /^[\w.-]{1,180}$/.test(id)))];
  else delete settings.hiddenLauncherApps;
  [['headerHidden', OPTIONAL_TABS], ['ccGridShown', LARGE_SHORTCUTS]].forEach(function ([key, allowed]) {
    if (Array.isArray(settings[key])) settings[key] = allowed.filter(value => settings[key].includes(value));
    else delete settings[key];
  });
  if (settings.ccGridWidths) settings.ccGridWidths = Object.fromEntries(LARGE_SHORTCUTS
    .map(act => [act, settings.ccGridWidths[act]]).filter(([, width]) => width === 'full' || width === 'half'));
  if (settings.weather && !validWeather(settings.weather)) delete settings.weather;
  const presets = require('./picture-presets')(settings.picturePresets);
  if (presets) settings.picturePresets = presets; else delete settings.picturePresets;
  // Picture presets hidden from the list and the picture cycle (2.5.4): preset ids
  if (Array.isArray(settings.pictureHidden))
    settings.pictureHidden = [...new Set(settings.pictureHidden.filter(id => typeof id === 'string' && /^[a-zA-Z0-9_-]{1,64}$/.test(id)))].slice(0, 80);
  else delete settings.pictureHidden;
  writeJSON(SETTINGS_FILE, settings);
  youtube?.update();
  if (typeof change.btOpen === 'boolean' || oldHome !== settings.scarletHome) bluetooth?.open(btOpen());
  if (oldHome !== settings.scarletHome || oldPower !== settings.startOnLauncher) refreshBootActivity();
  if (oldHome !== settings.scarletHome) { panelMisses = 0; if (settings.scarletHome !== true) endPanel('Aurora is Home'); else prepareOnInput(); }
  return settings;
}
// A weather place from the launcher: {city, lat, lon}
function validWeather(w) {
  return w && typeof w.city === 'string' && w.city.length <= 80 && isFinite(w.lat) && isFinite(w.lon) &&
    Math.abs(w.lat) <= 90 && Math.abs(w.lon) <= 180 ? { city: w.city, lat: +w.lat, lon: +w.lon } : null;
}

/* ------------------------------------------------------------ volume, Wi-Fi list */
async function getVolume() {
  let r = await luna('luna://com.webos.audio/getVolume', {}, 3000);
  if (!r.returnValue) r = await luna('luna://com.webos.service.audio/master/getVolume', {}, 3000);
  const v = r.volumeStatus || r;
  return { volume: typeof v.volume === 'number' ? v.volume : null };
}
async function setVolume(v) {
  v = Math.max(0, Math.min(100, Math.round(v)));
  const r = await luna('luna://com.webos.audio/setVolume', { volume: v }, 3000);
  if (!r.returnValue) await luna('luna://com.webos.service.audio/master/setVolume', { volume: v }, 3000);
  return getVolume();
}
async function listNetworks() {
  const r = await luna('luna://com.webos.service.wifi/findnetworks', {}, 8000);
  const seen = {};
  return (r.foundNetworks || []).map(function (n) { return n.networkInfo || {}; })
    .filter(function (n) { if (!n.ssid || seen[n.ssid]) return false; seen[n.ssid] = 1; return true; })
    .map(function (n) { return { ssid: n.ssid, bars: n.signalBars || 0, secure: !!(n.availableSecurityTypes || []).filter(function (t) { return t !== 'none'; }).length }; })
    .slice(0, 6);
}
/* Wi-Fi on and off (2.6.4, Quick Settings → Wi-Fi). LG's connection manager switches the radio. Once on, the TV joins
   its saved network by itself; if it has not after 15 s, Aurora asks it to join the network it was on (or the saved one
   the TV knows), first through LG's Wi-Fi service, then through connman. */
// The network the TV was on when Wi-Fi was switched off is kept in state.json (state.wifiJoined): Aurora rejoins it.
let wifiBusy = null;
async function wifiState() {
  const [w, c] = await Promise.all([luna('luna://com.webos.service.wifi/getstatus', {}, 3000),
    luna('luna://com.webos.service.connectionmanager/getStatus', {}, 3000)]);
  const wifi = (c && c.wifi) || {};
  const connected = wifi.state === 'connected';
  const answered = connected || !!(w && w.returnValue !== false), enabled = connected || !(answered && w.status === 'serviceDisabled');
  return { enabled, connected, answered, ssid: connected ? String(wifi.ssid || '').slice(0, 64) : '' };
}
function connman(args) {
  return new Promise(resolve => cp.execFile('connmanctl', args, { timeout: 8000 }, (err, out) => resolve(err ? null : String(out || ''))));
}
// Asks again every second until done(state) or the time is up; returns the last state.
async function waitForWifi(ms, done) {
  const end = Date.now() + ms;
  let s = await wifiState();
  while (!done(s) && Date.now() < end) { await new Promise(r => setTimeout(r, 1000)); s = await wifiState(); }
  return s;
}
// The saved network (connman's favourites, marked "*" with or without AutoConnect): the one the TV was on, or the first.
async function joinSavedWifi() {
  const saved = String(await connman(['services']) || '').split('\n')
    .map(line => /^\*.. (.*?) +(wifi_[0-9a-f]+_[0-9a-f]+_managed_[a-z0-9]+)\s*$/.exec(line)).filter(Boolean);
  const pick = saved.find(m => m[1] === state.wifiJoined) || saved[0];
  if (!pick) return false;
  await connman(['config', pick[2], '--autoconnect', 'yes']);      // the next "on" rejoins by itself
  const r = await luna('luna://com.webos.service.wifi/connect', { ssid: pick[1] }, 8000);
  if (!r || r.returnValue === false) await connman(['connect', pick[2]]);
  return true;                                                      // a join can finish after the answer: wait for it
}
async function setWifi(on) {
  const before = await wifiState();
  if (!on && before.ssid && state.wifiJoined !== before.ssid) { state.wifiJoined = before.ssid; saveState(); }
  if (before.enabled === on && (!on || before.connected)) return before;
  const radio = s => s.enabled === on;
  const r = await luna('luna://com.webos.service.connectionmanager/setstate', { wifi: on ? 'enabled' : 'disabled' }, 6000);
  let s = await waitForWifi(3000, radio);
  if (!radio(s)) {    // refused, or answered without switching the radio
    log('Wi-Fi: the connection manager ' + (r && r.returnValue !== false ? 'did not switch' : 'refused') + ', trying connman');
    await connman([on ? 'enable' : 'disable', 'wifi']);
    s = await waitForWifi(4000, radio);
  }
  log('Wi-Fi', on ? 'on' : 'off', 'from Quick Settings' + (radio(s) ? '' : ': the radio did not switch'));
  if (!on || !s.enabled) return s;
  s = await waitForWifi(15000, x => x.connected);
  if (!s.connected && await joinSavedWifi()) s = await waitForWifi(12000, x => x.connected);
  log('Wi-Fi after switching on:', s.connected ? 'connected to ' + s.ssid : 'not connected');
  return s;
}
/* Off and on for a new connection (tv/ssh.js). Without an address the LAN check stands still, so nothing else would switch Wi-Fi on
   again: state.wifiRejoin stays until the TV says the radio is on. A try that failed is repeated after 30 s, then after twice as long
   each time, at most 10 minutes. Wi-Fi the viewer switched off stays off: their switch takes the mark away. */
let wifiWait = 30, wifiNext = 0;
function wifiMark(on) {
  if (on === !!state.wifiRejoin) return;
  if (on) state.wifiRejoin = true; else delete state.wifiRejoin;
  saveState();
}
async function wifiBackOn() {
  const s = await setWifi(true);
  if (s.enabled && s.answered) { wifiWait = 30; return wifiMark(false); }
  wifiNext = performance.now() + wifiWait * 1000;
  log('Wi-Fi did not come on again, the next try is in', wifiWait + ' s');
  wifiWait = Math.min(600, wifiWait * 2);
}
async function wifiOffOn() {
  if (!(await wifiState()).enabled) return;
  wifiMark(true);                                                   // before it goes off: the service may end in between
  await setWifi(false);
  await new Promise(resolve => setTimeout(resolve, 1500));
  await wifiBackOn();
}
function wifiRepair(work) {
  return wifiBusy = work().catch(err => log('Wi-Fi:', err.message)).finally(() => { wifiBusy = null; });
}
function checkWifiMark() {
  if (!state.wifiRejoin || wifiBusy) return;
  if (lastConn?.wifi?.state === 'connected') wifiMark(false);       // it came on some other way
  else if (performance.now() >= wifiNext) wifiRepair(wifiBackOn);
}

/* ------------------------------------------------------------ picture */
// Every input and app has a brightness of its own: what was read counts only while the same one is in front.
let brightCache = null, brightAt = 0, brightApp = '', brightBeforeZero = null;
let brightQueue = Promise.resolve();

async function getBacklight() {
  if (brightCache !== null && brightApp === actualForeground && Date.now() - brightAt < 10000) return brightCache;
  const r = await luna('luna://com.webos.settingsservice/getSystemSettings',
    { category: 'picture', keys: ['backlight'] });
  const v = r && r.settings ? parseInt(r.settings.backlight, 10) : NaN;
  if (isNaN(v)) throw new Error('The TV did not say its brightness');
  brightCache = v;
  brightAt = Date.now(); brightApp = actualForeground;
  return brightCache;
}
async function setBacklight(v) {
  v = Math.max(0, Math.min(100, Math.round(v)));
  const r = await luna('luna://com.webos.settingsservice/setSystemSettings',
    { category: 'picture', settings: { backlight: v } });
  if (r && r.returnValue === false) brightCache = null;
  else { brightCache = v; brightAt = Date.now(); brightApp = actualForeground; }
  if (cfg.brightnessToasts) toast('Brightness ' + v);
  return Object.assign({ backlight: v }, r);
}
function queueBright(fn) {
  brightQueue = brightQueue.then(fn, fn);
  return brightQueue;
}

const STATE_FILE = path.join(BASE, 'state.json');
const state = readObject(STATE_FILE);
function saveState() { try { writeJSON(STATE_FILE, state); } catch (e) {} }

let soundbarQueue = Promise.resolve();
function toggleSoundbar() {
  soundbarQueue = soundbarQueue.then(sendSoundbarPower, sendSoundbarPower);
  return soundbarQueue;
}
async function sendSoundbarPower() {
  const service = 'luna://com.webos.service.irdbmanager/';
  const devices = await luna(service + 'getDevices', {}, 3000);
  const soundbar = devices.returnValue && Array.isArray(devices.deviceList) && devices.deviceList.some(function (device) {
    return device.deviceType === 'audio' && device.connectedInput === 'OPTICAL' && device.hasPowerKey === true;
  });
  if (!soundbar) return { returnValue: false, errorText: 'Set up the optical soundbar in LG Universal Control' };
  const result = await luna(service + 'sendIrCommand', { deviceType: 'audio', buttonState: 'single', keyCode: 'IR_KEY_POWER' }, 3000);
  log('soundbar power', result.returnValue ? 'accepted' : result.errorText || 'failed');
  return result;
}

/* Picture modes have one name per kind of picture: SDR "eco" / "cinema" / "normal" (Standard), HDR "hdrEco" / "hdrCinema"
 * / "hdrStandard", Dolby Vision "dolbyHdrCinema"... (Dolby Vision has no Eco). The launcher and the buttons speak in base
 * names (eco, cinema, standard...); these turn them into the name for the picture on screen now. */
function rangePrefix(dim) {
  const d = String((dim && dim.dynamicRange) || '').toLowerCase();
  if (d.indexOf('dolby') === 0) return 'dolbyHdr';
  if (d.indexOf('hdr') === 0 || d.indexOf('hlg') === 0) return 'hdr';
  return '';
}
function baseMode(raw) {
  raw = String(raw || '');
  let b = raw.replace(/^dolbyHdr|^hdr/, '');
  if (b !== raw) b = b.charAt(0).toLowerCase() + b.slice(1);
  return b === 'normal' ? 'standard' : b;
}
function rawMode(base, prefix) {
  if (!prefix) return base === 'standard' ? 'normal' : base;
  return prefix + base.charAt(0).toUpperCase() + base.slice(1);
}
function pictureModeRange(raw) {
  return /^dolbyHdr/.test(raw) ? 'dolbyHdr' : /^hdr/.test(raw) ? 'hdr' : '';
}
const pictureModesByRange = new Map();
async function knownModes(prefix) {
  const cached = pictureModesByRange.get(prefix);
  if (cached && Date.now() - cached.at < 15000) return cached.names;
  const r = await luna('luna://com.webos.settingsservice/getSystemSettingDesc', { category: 'picture', keys: ['pictureMode'] });
  const v = r && r.results && r.results[0] && r.results[0].values;
  const list = (v && (v.arrayExt || v.array)) || [];
  const names = list.map(function (x) { return typeof x === 'string' ? x : x && x.active !== false && x.value; }).filter(Boolean);
  if (names.length) pictureModesByRange.set(prefix, { names: names, at: Date.now() });
  return names;
}
async function getGameOptimizer() {
  // LG reports the current gameInput dimension on the quick-game setting.
  const r = await luna('luna://com.webos.settingsservice/getSystemSettings',
    { category: 'other', keys: ['gameMode', 'enableQuickGame'] });
  const mode = r.settings && r.settings.gameMode;
  const input = r.dimension && r.dimension.gameInput;
  const value = mode && typeof mode === 'object' ? mode[input] : mode;
  return { mode: mode, input: input, value: value };
}
/* The preset the viewer chose last (2.5.4): two presets can share a picture mode (the owner's "Dolby vision" is
   Cinema Home with backlight 33), and the TV's backlight can differ from the preset's. The launcher shows this preset's
   name while the TV is still in its mode. Kept in memory only. */
let chosenPreset = null;
async function getPicture() {
  const [pic, optimizer] = await Promise.all([getPicturePreset(), getGameOptimizer()]);
  return Object.assign(pic, { gameOptimizerActive: optimizer.value === 'on',
    presetId: chosenPreset && chosenPreset.mode === pic.pictureMode && chosenPreset.range === pic.range ? chosenPreset.id : '' });
}
async function getPicturePreset() {
  const r = await luna('luna://com.webos.settingsservice/getSystemSettings',
    { category: 'picture', keys: ['backlight', 'pictureMode'] });
  const s = (r && r.settings) || {};
  const raw = s.pictureMode || '';
  const prefix = raw ? pictureModeRange(raw) : rangePrefix(r && r.dimension);
  const known = await knownModes(prefix);
  const accepted = known.filter(mode => pictureModeRange(mode) === prefix).map(baseMode);
  const preferred = ['standard', 'eco', 'cinema', 'filmMaker', 'game', 'sports', 'vivid'];
  const modes = accepted.length ? preferred.filter(mode => accepted.includes(mode)).concat(accepted.filter(mode => !preferred.includes(mode))) :
    preferred.filter(mode => prefix !== 'dolbyHdr' || !['eco', 'sports'].includes(mode));
  const current = baseMode(raw);
  if (current && modes.indexOf(current) < 0) modes.push(current);
  return { backlight: parseInt(s.backlight, 10), pictureMode: current, raw: raw,
    range: prefix === 'dolbyHdr' ? 'dolby' : prefix || 'sdr', modes: modes, allModes: modesByRange(known) };
}
/* Every range's picture modes (2.5.4, Picture mode > Show all presets): the TV lists the SDR, HDR and Dolby Vision
   modes together (getSystemSettingDesc arrayExt), so the launcher can show the presets of the other kinds of picture too
   (marked, and not selectable until such a picture is on screen). Only the modes LG's own menu offers. */
const MENU_MODES = ['vivid', 'standard', 'eco', 'cinemaBright', 'cinema', 'sports', 'game', 'filmMaker', 'expert1', 'expert2'];
function modesByRange(known) {
  const out = { sdr: [], hdr: [], dolby: [] };
  known.forEach(function (value) {
    const range = pictureModeRange(value), key = range === 'dolbyHdr' ? 'dolby' : range || 'sdr', base = baseMode(value);
    if (MENU_MODES.includes(base) && !out[key].includes(base)) out[key].push(base);
  });
  Object.keys(out).forEach(key => out[key].sort((a, b) => MENU_MODES.indexOf(a) - MENU_MODES.indexOf(b)));
  return out;
}
// `mode` is a base name (eco, cinema...); returns {returnValue:false} without changing anything if this picture lacks it
async function setPictureMode(mode, quiet) {
  const pic = await getPicturePreset();
  const prefix = pic.range === 'dolby' ? 'dolbyHdr' : pic.range === 'hdr' ? 'hdr' : '';
  const known = await knownModes(prefix);
  const raw = known.find(value => pictureModeRange(value) === prefix && baseMode(value) === baseMode(mode)) || rawMode(baseMode(mode), prefix);
  if (known.length && known.indexOf(raw) < 0) {
    log('picture mode', mode, 'is not available for', pic.range, 'pictures');
    if (!quiet) toast('No ' + mode + ' mode for this picture', true);
    return { returnValue: false, errorText: 'not available' };
  }
  const r = await luna('luna://com.webos.settingsservice/setSystemSettings',
    { category: 'picture', settings: { pictureMode: raw } });
  brightCache = null; // backlight changes with the mode
  log('picture mode', pic.raw, '->', raw, r.returnValue === false ? 'refused: ' + r.errorText : '');
  if (!quiet) toast('Picture mode: ' + mode.charAt(0).toUpperCase() + mode.slice(1));
  return r;
}
// Eco button (LG Channels): Eco, and pressed again, Cinema. Remote shortcuts never show a pop-up (the user asked for none).
// One after another: right after a start a change takes seconds, and presses in that time all read the same mode.
let ecoQueue = Promise.resolve();
function toggleEco() {
  return ecoQueue = ecoQueue.then(switchEco, switchEco);
}
function switchEco() {
  return getPicturePreset().then(function (pic) { return setPictureMode(pic.pictureMode === 'eco' ? 'cinema' : 'eco', true); });
}
// Both shortcuts use the same queue so fast presses read the result of the preceding change.
let gameQueue = Promise.resolve();
function toggleGame() {
  gameQueue = gameQueue.then(switchGame, switchGame);
  return gameQueue;
}
async function switchGame() {
  const [pic, optimizer] = await Promise.all([getPicturePreset(), getGameOptimizer()]);
  const supported = optimizer.value === 'on' || optimizer.value === 'off';
  const enabled = supported ? optimizer.value === 'off' : pic.pictureMode !== 'game';
  const input = supported ? optimizer.input : '';
  if (supported) {
    const value = enabled ? 'on' : 'off';
    const mode = typeof optimizer.mode === 'object' ? Object.assign({}, optimizer.mode, { [input]: value }) : value;
    const r = await luna('luna://com.webos.settingsservice/setSystemSettings', { category: 'other', settings: { gameMode: mode } });
    if (!r.returnValue) return r;
  }
  if (enabled && pic.pictureMode && pic.pictureMode !== 'game') {
    if (input) {
      if (!state.lastNonGameModeByInput) state.lastNonGameModeByInput = {};
      state.lastNonGameModeByInput[input] = pic.pictureMode;
    } else {
      state.lastNonGameMode = pic.pictureMode;
    }
    saveState();
  }
  const previous = input && state.lastNonGameModeByInput && state.lastNonGameModeByInput[input];
  if (enabled) return setPictureMode('game', true);
  if (pic.pictureMode === 'game') return setPictureMode(previous || state.lastNonGameMode || 'cinema', true);
  return { returnValue: true };
}

/* ---------------------------------------------------------- screen off */
let panelRequest = null;
const isPictureOff = state => /^screen off$/i.test(state);
async function setPicturePower(method) {
  let r = await luna('luna://com.webos.service.tvpower/power2/' + method, {}, 2000);
  if (!r.returnValue) r = await luna('luna://com.webos.service.tvpower/power/' + method, {}, 2000);
  return r;
}
function screenOff() {
  if (panelRequest) return panelRequest;
  noteActivity(false);
  panelRequest = setPicturePower('turnOffScreen').then(r => {
    log('screen-off', r.returnValue ? 'accepted' : r.errorText || 'refused');
    return r;
  }).finally(() => { panelRequest = null; });
  return panelRequest;
}
async function restorePicture() {
  if (panelRequest) await panelRequest;
  if (isPictureOff(tvPower)) await setPicturePower('turnOnScreen');
}

/* ---------------------------------------------------------- launching */
/* Aurora handles relaunches itself, and webOS can hand a running app its previous launch parameters again when the next
 * launch has none (Home pressed after the fireworks had been started over HDMI used to start them again). Every launch of
 * Aurora carries the time it was made (_t): Aurora acts on each one once, and ignores old ones. */
let lastLaunchStamp = 0;
function launch(id, params, timeout) {
  if (id === CC_APP) {
    clearTimeout(prepareTimer);
    overlayRequested++;
    overlayIdle = false;
    preparingOverlay = false;
  }
  if (id === LIVE_TV && liveTvDisabled) return Promise.resolve({ returnValue: false, errorText: 'Live TV is blocked' });
  params = Object.assign({}, params || {});
  // The retail TV hands an app its previous parameters again when it is relaunched with none. For the PC player
  // those were the last title's Play link, which ended the film that was waiting in the background and started it
  // again from the server's older position. Every launch without a title now names itself, so the player stays
  // where it was (PlxNative ignores keys it does not know).
  if (id === PC_PLAYER && !params.plex) params.aurora = Object.assign({ resume: true }, params.aurora);
  if (isLauncher(id) || id === CC_APP || id === PC_PLAYER) {
    const now = Date.now();
    lastLaunchStamp = lastLaunchStamp > now + 1000 ? now : Math.max(now, lastLaunchStamp + 1);
    params._t = lastLaunchStamp;
    if (id === CC_APP && (params.inputs || params.controlCenter)) {
      params.screenGlass = settings.screenGlass || '30';
      overlayStamp = params._t;
    }
  }
  const payload = { id, params };
  if (isLauncher(id)) payload.keepAlive = true;
  return luna('luna://com.webos.applicationManager/launch', payload, timeout);
}
const CC_APP = 'com.aurora.cc';        // the control center, inputs, recents and fireworks overlay (build.sh)
const PC_PLAYER = 'com.aurora.pcplayer';
// Prepare one hidden page on a settled HDMI input. Ordinary dismissals reuse the
// same page. Never loop on an app stop or fight webOS when it evicts the page.
let prepareTimer, overlayRequested = 0, overlayIdle = false, preparingOverlay = false, prepareDisabled = false;
function prepareOnInput() {
  clearTimeout(prepareTimer);
  const input = actualForeground, request = overlayRequested;
  if (nativePanelOn()) {
    // One waiting process serves every app and input. It is started again here after a memory shortage.
    if (!panelProcess && tvPower === 'Active') prepareTimer = setTimeout(() => {
      if (tvPower === 'Active' && memAvailableMB() >= 260 && swapFreeMB() >= 64) panelService()?.prepare().catch(() => {});
    }, 1800);
    return;
  }
  if (prepareDisabled || tvPower !== 'Active' || !INPUT_ID.test(input)) return;
  const eligible = () => !prepareDisabled && request === overlayRequested && tvPower === 'Active' &&
    actualForeground === input && !fwApp && memAvailableMB() >= 300 && swapFreeMB() >= 128;
  prepareTimer = setTimeout(async () => {
    if (!eligible()) return;
    const r = await luna('luna://com.webos.applicationManager/running', {}, 3000);
    if (!Array.isArray(r.running) || r.running.some(app => app.id === CC_APP) || !eligible()) return;
    preparingOverlay = true;
    const result = await luna('luna://com.webos.applicationManager/launch',
      { id: CC_APP, preload: 'full', params: { prepareDrawer: true } }, 5000);
    if (result.returnValue === false) preparingOverlay = false;
  }, 1800);
}
let pcReturn = null;
/* The player left for one of Scarlet's pages without a film (its settings, a title that did not open): it is closed, which gives
   its memory back and leaves nothing open in it for the next film. A film that is paused in it stays. */
let pcTidy = 0;
function tidyPcPlayer() {
  clearTimeout(pcTidy);
  const mine = pcTidy = setTimeout(async () => {
    // Looked at again after every wait: what is opened meanwhile has a player of its own.
    const free = () => pcTidy === mine && actualForeground === SCARLET && !pcReturn;
    if (!free() || await pcFilmOpen().catch(() => null) !== false) return;
    const running = await runningApps();
    if (free() && running.includes(PC_PLAYER)) await closeApp(PC_PLAYER, 'no film in it');
  }, 2500);
}
// The player is opened again: it is not left any more.
function keepPcPlayer() { clearTimeout(pcTidy); pcTidy = 0; }

function resumePcCatalog(origin) {
  if (origin !== SCARLET) return launch(launcherId(), { view: 'plex', resumePc: true });
  return launch(SCARLET, {});
}
async function launchPcTitle(params) {
  const origin = await readForeground();
  if (!/^\d+$/.test(String(params?.plex?.ratingKey || '')) || (!isLauncher(origin) && origin !== SCARLET))
    return { returnValue: false, errorText: 'PC title launch is unavailable' };
  keepPcPlayer();
  const handoff = pcReturn = { origin, expires: performance.now() + 20000, arrived: false };
  // A player that still runs keeps what was open in it: a film chosen now waited for ever behind its settings (2026-12-23).
  // A film always starts in a fresh one.
  if ((await runningApps()).includes(PC_PLAYER)) {
    await closeApp(PC_PLAYER, 'a new film');
    for (let i = 0; i < 12 && (await runningApps()).includes(PC_PLAYER); i++) await new Promise(resolve => setTimeout(resolve, 150));
    const front = await readForeground();
    if (pcReturn !== handoff || (front !== null && front !== origin)) {
      if (pcReturn === handoff) pcReturn = null;
      return { returnValue: false, errorText: 'PC title launch is unavailable' };
    }
  }
  const result = await launch(PC_PLAYER, params);
  if (!result.returnValue && pcReturn === handoff) pcReturn = null;
  return result;
}

/* Is a film open in the PC player (playing, paused or loading)? Its media state or a media pipeline with decoders says
   so; null when the TV did not answer. */
async function pcFilmOpen() {
  const [media, pipelines] = await Promise.all([
    luna('luna://com.webos.media/getForegroundAppInfo', {}, 1500),
    luna('luna://com.webos.media/getActivePipelines', {}, 1500)
  ]);
  const list = Array.isArray(pipelines) ? pipelines : Array.isArray(pipelines?.pipelines) ? pipelines.pipelines : null;
  const infos = Array.isArray(media?.foregroundAppInfo) ? media.foregroundAppInfo : null;
  if (!list && !infos) return null;
  const playState = item => String(item.playState || item.playbackState || item.mediaState || item.state || '').replace(/^playstate_/i, '');
  if ((infos || []).some(item => item && (!item.appId || item.appId === PC_PLAYER) &&
      /^(play(?:ing)?|pause[ds]?|buffering|seeking|loading|loaded|preroll|starting)$/i.test(playState(item)))) return true;
  return (list || []).some(item => item && item.currentAppId === PC_PLAYER && item.type !== 'avconnector' &&
    Array.isArray(item.resource) && item.resource.some(r => /^(VDEC|ADEC|MSVC|VDECPORT)/i.test(r?.resource || '')));
}
/* A short BACK in the PC player opened from Aurora's PC catalog. While a film is open the player gets the BACK itself,
   so it can ask "Stop watching?" (a playing film) or leave a paused one (native/pc-controls.patch); before 2.5.0 Aurora
   sent STOP here, which ended the film at once and the question never showed. On the player's own screens (no film
   open) BACK comes back to Aurora's PC catalog. */
async function returnFromPcTitle() {
  const open = await pcFilmOpen();
  if (open !== false) {
    const sent = await sendBack();
    log('PC player: BACK passed to the film (' + (open ? 'open' : 'state unknown') + ')' + (sent.returnValue === false ? ', not sent' : ''));
    watchPcStop();
    return sent;
  }
  const origin = pcReturn?.origin;
  pcReturn = null;
  if (await readForeground() !== PC_PLAYER) return;
  const result = await resumePcCatalog(origin);
  if (!result.returnValue && actualForeground === PC_PLAYER) await sendBack();
}
/* "Stop watching?" → Stop (or BACK on a paused film) ends the film in the PC player, which then showed its own Home.
   Since 2.5.1 Aurora watches for that after the BACK it passed on: once no film has been open for about a second while
   the PC player is still in front, Aurora comes back on the PC submenu the film was started from, and the PC player is
   closed a moment later, which gives its memory (about 135 MB on the C4) back to the TV. "Keep watching" keeps the film
   open, so nothing happens; the watch ends after 30 s or when another app comes in front. */
let pcStopWatch = null;
function watchPcStop() {
  if (pcStopWatch) { pcStopWatch.until = performance.now() + 30000; return; }
  const watch = pcStopWatch = { until: performance.now() + 30000, closedSince: 0 };
  const tick = async () => {
    if (pcStopWatch !== watch) return;
    if (performance.now() > watch.until || actualForeground !== PC_PLAYER) { pcStopWatch = null; return; }
    const open = await pcFilmOpen().catch(() => null);
    if (pcStopWatch !== watch) return;
    if (open === false) {
      // 2.5.5: a film Aurora started quits the player by itself when it ends (native/pc-return.patch), and Next on an
      // episode Aurora grouped closes one film and opens the next behind a black frame (native/pc-next.patch): for those
      // films only a player left without a film for longer than that (12 s) is brought back here.
      const closedFor = pcReturn?.arrived ? 12500 : 900;
      if (!watch.closedSince) watch.closedSince = performance.now();
      else if (performance.now() - watch.closedSince >= closedFor) {
        pcStopWatch = null;
        return leavePcPlayer('film stopped');
      }
    } else watch.closedSince = 0;
    setTimeout(tick, 400);
  };
  setTimeout(tick, 600);
}
async function leavePcPlayer(reason) {
  const origin = pcReturn?.origin;
  pcReturn = null;
  if (await readForeground() !== PC_PLAYER) return;
  log('PC player:', reason, '-> the PC page');
  const result = await resumePcCatalog(origin);
  if (!result.returnValue) { log('PC player: Aurora did not open:', result.errorText); return; }
  setTimeout(async () => {
    if (actualForeground === PC_PLAYER || await pcFilmOpen().catch(() => null) === true) return;
    const closed = await luna('luna://com.webos.applicationManager/closeByAppId', { id: PC_PLAYER }, 4000);
    log('PC player closed after the film:', closed.returnValue === false ? 'refused ' + closed.errorText : 'ok');
  }, 2500);
}

/* Aurora runs under two ids: its own, and LG Home's while it has taken Home's place (tv/home.js). */
const HOME_ID = 'com.webos.app.home';
let homeTaken = false;                  // set by the home takeover once sam runs Aurora as Home
let stockHomeBlocked = false;
function launcherId() { return homeTaken ? HOME_ID : cfg.launcherId; }
let homeRequest = null, tvPower = '';
// Scarlet owns no global keys. A waiting foreground window may take the
// next shortcut. Otherwise the established overlay and BACK routes apply.
const SCARLET = 'com.aurora.scarlet';
// Aurora goes when Scarlet comes to a TV for the first time: then Scarlet itself is all there is.
const auroraThere = () => fs.existsSync('/media/developer/apps/usr/palm/applications/com.aurora.launcher/appinfo.json');
const spareId = () => auroraThere() ? launcherId() : SCARLET;
let scarletWaiter, scarletSeen = -1, scarletTrial = null, scarletMisses = 0;
function scarletKey(key, payload) {
  if (actualForeground !== SCARLET || overlayVisible || !scarletWaiter) return false;
  return scarletWaiter(key, payload);
}
/* Scarlet asks for its next button after each answer. A button pressed in between waits for that question, so it never
   opens the web overlay over a Scarlet that runs. */
let scarletAnswered = -1e9;
/* The Home button brought a waiting Scarlet forward: it still shows the page it was left on, so its next question is answered
   with Home. One that only just started is on Home already (its first question says so). */
let scarletHomeDue = -1e9;
// A submenu chosen in Recently opened over another app: { page, at }.
let scarletPageDue = null;
const scarletLate = [];
function scarletPress(key) {
  if (scarletKey(key)) return Promise.resolve(true);
  if (actualForeground !== SCARLET || overlayVisible || scarletWaiter || performance.now() - scarletAnswered > 1000) return Promise.resolve(false);
  return new Promise(resolve => {
    const press = { key, done: took => { clearTimeout(timer); resolve(took); } };
    const timer = setTimeout(() => {
      const at = scarletLate.indexOf(press);
      if (at >= 0) scarletLate.splice(at, 1);
      resolve(false);
    }, 600);
    scarletLate.push(press);
  });
}
function scarletPlayback() {
  const active = actualForeground === SCARLET && !fwApp;
  if (active) noteActivity(false);
  return active;
}
function waitForScarlet(res, homeOnly, saver, recents, start, page) {
  scarletSeen = performance.now(); scarletMisses = 0;
  if (page) places.onPage(page);
  if (scarletWaiter) scarletWaiter('');
  const timer = setTimeout(() => finish(''), 9000);
  function clear() {
    clearTimeout(timer);
    if (scarletWaiter === finish) scarletWaiter = null;
  }
  function finish(key, payload) {
    if (!recents && key === 'recents') return false;
    if (!saver && (key === 'fireworks' || key === 'stopFireworks')) return false;
    if (homeOnly && key && key !== 'home') return false;
    clear();
    if (res.destroyed || res.writableEnded) return false;
    // The wallpaper on screen rides along, so Scarlet's Home follows a rotation without polling for it.
    const wallpaper = typeof wallpapers === 'undefined' ? '' : wallpapers.current().id;
    send(res, 200, { key, ...payload, wallpaper });
    scarletAnswered = performance.now();
    return true;
  }
  res.once('close', clear);
  scarletWaiter = finish;
  const home = !start && performance.now() - scarletHomeDue < 4000;
  scarletHomeDue = -1e9;
  const due = scarletPageDue;
  scarletPageDue = null;
  if (due && performance.now() - due.at < 8000) return void finish('page', { page: due.page });
  if (home) return void finish('home');
  // A stop can arrive between two polls. Never leave a black frame after a service restart.
  if (saver && saver !== 'ready' && (fwApp !== SCARLET || fwToken !== saver)) finish('stopFireworks');
  else if (scarletLate.length) {
    const press = scarletLate.shift();
    press.done(scarletKey(press.key));
  }
}
// Keep launcherId() as the compatibility target for media and web-only views.
function primaryHomeId() { return settings.scarletHome === true ? SCARLET : launcherId(); }
function isHome(id) { return id === SCARLET || isLauncher(id); }
/* Scarlet proves that it runs by asking for its keys, which it does all the time while it is in front (9 s per question).
   When it has not asked 15 s after it was opened as Home, it crashed or hangs: Aurora opens instead, so a Scarlet that does not
   start never keeps the viewer from the launcher. Right after the switch, or the second time in a row, Aurora also becomes Home
   again; one slow start (the TV waking up, for example) does not undo the viewer's choice. Another app or input the viewer has
   opened since is left alone. */
function watchScarletStart(chosen) {
  // Home pressed again on a screen that stays black is still the same start.
  if (scarletTrial && scarletSeen < scarletTrial.since) {
    scarletTrial.activity = userActivity;
    scarletTrial.chosen = scarletTrial.chosen || chosen === true;
    return;
  }
  const trial = scarletTrial = { since: performance.now(), activity: userActivity, chosen: chosen === true };
  // When an app quits, webOS can show the input under it: without a key press the viewer did not choose that.
  const elsewhere = () => !!actualForeground && !isHome(actualForeground) && userActivity !== trial.activity;
  setTimeout(async () => {
    if (scarletTrial !== trial) return;
    scarletTrial = null;
    if (settings.scarletHome !== true || scarletSeen >= trial.since || poweringOff || tvPower !== 'Active' || elsewhere()) return;
    // Behind another app Scarlet does not ask: it runs, and the viewer opened that app, perhaps before this service was there.
    // An empty list is no answer: that ends nothing.
    if (actualForeground && !isHome(actualForeground)) {
      const running = await runningApps();
      if (!running.length || running.includes(SCARLET)) return;
    }
    const undo = (trial.chosen || ++scarletMisses >= 2) && auroraThere();
    log('Scarlet did not start: ' + (undo ? 'Aurora is Home again' : auroraThere() ? 'Aurora opens this time' : 'it is tried again'));
    if (undo) { scarletMisses = 0; saveSettings({ scarletHome: false }); }
    await closeApp(SCARLET, 'it did not start').catch(() => {});
    // Closing can take seconds: the viewer may have opened something else by now.
    if (elsewhere()) return;
    if (!isLauncher(actualForeground)) await launch(auroraThere() || independentHome ? spareId() : HOME_ID, { home: true }, 1800).catch(() => {});
    toast('Scarlet did not start. ' + (undo ? 'Aurora is Home again' : auroraThere() ? 'Aurora opened instead' : 'Press Home to try again'), true);
  }, 15000);
}
// Something else than the web player is in front. An empty screen and our own panel do not count.
const leftFor = front => !!front && ![PLAYER, SCARLET, CC_APP].includes(front);
async function openScarletPage(page) {
  if (!scarletLib.PAGES.includes(page)) return { returnValue: false, errorText: 'Unknown page' };
  if (fgApp === TV_PLAYER) keepHostedPosition();      // before Scarlet reads its list
  if (scarletWaiter && scarletWaiter('page', { page })) scarletPageDue = null;
  else scarletPageDue = { page, at: performance.now() };
  return launch(SCARLET, {}, 5000);
}
// pressed: the viewer pressed Home. Whatever else opens Home (power-on, an empty screen, Close all) means Home itself.
async function launchHome(pressed) {
  if (primaryHomeId() === SCARLET) {
    if (await scarletPress('home')) return { returnValue: true };
    // "Home goes back to where you were": the submenu, or the title that waits in its player.
    const back = pressed && settings.homeReturns === true ? places.back(actualForeground, await runningApps()) : '';
    if (back) {
      const result = await launch(back, back === PLAYER ? { resume: true } : {}, 1800).catch(() => null);
      if (result && result.returnValue) { places.forget(); if (back === SCARLET) watchScarletStart(); return result; }
    }
    // A question still open from before it was left takes the answer now: Home is then its first picture.
    if (!scarletWaiter || !scarletWaiter('home')) scarletHomeDue = performance.now();
    const result = await launch(SCARLET, {}, 1800).catch(() => null);
    if (result && result.returnValue) { watchScarletStart(); return result; }
  }
  return launch(spareId(), { home: true }, 1800);
}
function openHome() {
  if (homeRequest) return homeRequest;
  if (nativePanelOn()) nativePanel?.stop();
  noteActivity();
  const started = performance.now();
  const ready = panelRequest || isPictureOff(tvPower) ? restorePicture() : Promise.resolve();
  homeRequest = ready.then(() => launchHome(true)).then(result => {
    log('Home request', result.returnValue ? 'accepted' : 'failed', Math.round(performance.now() - started) + 'ms');
    return result;
  }).finally(() => { homeRequest = null; });
  return homeRequest;
}
function isLauncher(id) { return id === cfg.launcherId || (homeTaken && id === HOME_ID); }
// The app whose page holds a catalog's player: Aurora, or Scarlet's own web player.
function catalogInFront() { return isLauncher(actualForeground) || actualForeground === PLAYER; }
function canAutoScreensave(id) {
  return !!id && id !== CC_APP && id !== cfg.nativeScreensaverId &&
    !mediaIdle.isInput(id) && !(Array.isArray(cfg.idleIgnoreApps) && cfg.idleIgnoreApps.includes(id));
}

let ssActive = false, ssStarting = false, failedSaverApp = '';
let fwApp = '', fwToken = '', fwShownAt = 0, fwConfirmed = false, fwGuard = null;
function clearFireworks() {
  fwApp = ''; fwToken = ''; fwConfirmed = false; fwGuard = null;
}
async function startScreensaver(automatic = false) {
  if (fwApp || ssStarting) return { returnValue: true };
  ssStarting = true;
  // The web overlay closes its panels for the screensaver; the native panel is a window of its own and has to be told.
  nativePanel?.stop();
  const app = isLauncher(actualForeground) ? actualForeground : CC_APP;
  const previous = actualForeground;
  const activity = userActivity;
  try {
    if (cfg.screensaver === 'native') {
      const r = await launch(cfg.nativeScreensaverId, {});
      if (r.returnValue) {
        if (automatic && (userActivity !== activity || (actualForeground !== previous && actualForeground !== cfg.nativeScreensaverId)))
          await luna('luna://com.webos.applicationManager/closeByAppId', { id: cfg.nativeScreensaverId });
        else ssActive = true;
        return r;
      }
      if (automatic && (userActivity !== activity || actualForeground !== previous)) return r;
      log('native screensaver failed, using Aurora fireworks:', r.errorText);
    }
    const token = crypto.randomBytes(8).toString('hex');
    fwApp = app; fwToken = token; fwShownAt = performance.now();
    if (automatic) fwGuard = { previous, activity };
    if (previous === SCARLET && scarletKey('fireworks', { token, speed: settings.fwSpeed || 'slow' })) {
      fwApp = SCARLET;
      return { returnValue: true };
    }
    const r = await launch(app, { fireworks: true, fwToken: token, fwAuto: automatic, fwSpeed: settings.fwSpeed || 'slow' });
    if (fwToken === token) {
      if (!r.returnValue) clearFireworks();
      else if (automatic && (userActivity !== activity || (actualForeground !== previous && actualForeground !== app)))
        await stopScreensaver();
    }
    return r;
  } finally {
    ssStarting = false;
  }
}
// A button the hook takes for itself never reaches the window showing the fireworks.
async function stopScreensaver() {
  if (!fwApp) return { ok: true, wasShowing: false };
  const app = fwApp;
  clearFireworks();
  resetIdle();
  /* The overlay screensaver over an app (2.5.4): the overlay window lies above the app in front, which stays the
     foreground app, so it is closed whatever is in front. Before, it was closed only when webOS named the overlay as
     the app in front, which it does not: BACK, Home or the Movies button left the black overlay on the screen while the
     app below went on (C4, 2026-12-11: a paused PC film, its screensaver, then Stop: the screen stayed black). */
  if (app === SCARLET) {
    scarletKey('stopFireworks');
    return { ok: true };
  }
  if (app === CC_APP) return luna('luna://com.webos.applicationManager/closeByAppId', { id: app });
  if (await readForeground() !== app || fwApp) return { ok: true, wasShowing: false };
  return launch(app, { stopFireworks: true });
}
function toggleScreensaver() {
  if (actualForeground === cfg.nativeScreensaverId) {
    resetIdle();
    return luna('luna://com.webos.applicationManager/closeByAppId', { id: cfg.nativeScreensaverId });
  }
  return fwApp ? stopScreensaver() : startScreensaver();
}

/* ---------------------------------------------------------- sleep timer */
// Kept in memory only: restarting aurorad (or the TV) cancels it.
const SLEEP_MAX_MINUTES = 24 * 60;
let sleepAt = 0, sleepTimer = 0, sleepWarnTimer = 0;
function sleepInfo() {
  return { minutesLeft: sleepAt ? Math.max(1, Math.ceil((sleepAt - Date.now()) / 60000)) : 0 };
}
async function powerOff(reason) {
  let r = await luna('luna://com.webos.service.tvpower/power2/shutDown', { reason }, 4500);
  if (!r.returnValue) r = await luna('luna://com.webos.service.tvpower/power/shutDown', { reason }, 4500);
  if (!r.returnValue) r = await luna('luna://com.webos.service.power2/shutdown', { reason }, 4500);
  if (!r.returnValue) r = await luna('luna://com.webos.service.power/shutdown', { reason }, 4500);
  if (!r.returnValue) log('TV power-off was refused:', r.errorText || '?');
  return r;
}
let poweringOff = null;
function requestPowerOff(reason) {
  if (!poweringOff) poweringOff = powerOff(reason).finally(() => { poweringOff = null; });
  return poweringOff;
}
function setSleep(minutes) {
  clearTimeout(sleepTimer); clearTimeout(sleepWarnTimer);
  sleepAt = 0;
  if (!(minutes > 0)) return sleepInfo();
  const ms = Math.min(SLEEP_MAX_MINUTES, minutes) * 60000;
  sleepAt = Date.now() + ms;
  if (ms > 60000) sleepWarnTimer = setTimeout(function () { toast('Sleep timer: TV turns off in 1 minute', true); }, ms - 60000);
  sleepTimer = setTimeout(function () {
    sleepAt = 0; log('sleep timer expired');
    requestPowerOff('offTimer').catch(err => log('TV power-off:', err.message));
  }, ms);
  log('sleep timer set:', minutes, 'min');
  return sleepInfo();
}

/* ---------------------------------------------------------- input / idle */
let lastInput = performance.now(), idleRevision = 0, userActivity = 0;
/* lastPress: the last button press or change on screen, without the pointer (2.5.4). The paused-media screensaver
   waits from it: a Magic Remote held in the hand sends pointer motion all the time, and that kept a paused title from
   ever getting the screensaver (owner report of 2026-12-11). The general idle time still counts the pointer. */
let lastPress = performance.now(), pressRevision = 0;
/* The pointer (Scarlet, 2026-12-23). The Magic Remote reports where it points as absolute positions (EV_ABS); this listened for
   relative motion only, which is its wheel, so moving the pointer never held the screensaver back. A move counts once it went a
   little way: the tremble of a remote held in the hand does not (the owner's report of 2026-12-11). */
let lastPointer = -Infinity;
const POINTER_MOVE = 24;
function pointerMoved(spot, axis, value, now = performance.now()) {
  // From a new place twice a second, or the slow drift of a resting hand would add up to a move.
  if (now - spot.at > 500) { spot.x = spot.y = null; spot.at = now; }
  const key = axis === 0 ? 'x' : 'y';
  if (spot[key] === null) { spot[key] = value; return false; }
  if (Math.abs(value - spot[key]) < POINTER_MOVE) return false;
  spot.x = spot.y = null;
  return true;
}
function resetIdle(pointer = false) {
  lastInput = performance.now();
  if (!pointer) { lastPress = lastInput; pressRevision++; }
  idleRevision++;
  ssActive = false;
}
const opened = new Set();
const EVSIZE = (process.arch === 'arm64' || process.arch === 'x64') ? 24 : 16;
const TYPE_OFF = EVSIZE - 8; // type(u16) code(u16) value(s32) at the end of the struct

function onInputChunk(buf, spot) {
  let press = false, pointer = false, wake = false;
  for (let off = 0; off + EVSIZE <= buf.length; off += EVSIZE) {
    const type = buf.readUInt16LE(off + TYPE_OFF);
    if (type === 1 && buf.readInt32LE(off + TYPE_OFF + 4) === 1) {
      press = true;
      if (keyDismissesScreensaver(buf.readUInt16LE(off + TYPE_OFF + 2))) wake = true;
    }
    const code = buf.readUInt16LE(off + TYPE_OFF + 2);
    if (type === 2) pointer = true;  // EV_REL: the wheel, or a mouse
    else if (type === 3 && code < 2 && spot && pointerMoved(spot, code, buf.readInt32LE(off + TYPE_OFF + 4))) pointer = true;
  }
  if (press) noteActivity(wake);
  else if (pointer) noteActivity(false, true);
}
/* Only nodes with a device behind them (Scarlet, 2026-12-22). webOS keeps /dev/input/event0 to event31, 19 of them empty on
   the C4. Opening an empty one makes the kernel look for a driver: every scan took 273 ms and started 77 processes, and any
   screen in motion lost a frame. sysfs lists the devices that exist, and a remote that reconnects appears there too. */
function inputNodes() {
  let names;
  try { names = fs.readdirSync('/sys/class/input'); } catch (e) {
    try { names = fs.readdirSync('/dev/input'); } catch (err) { return []; }
  }
  return names.filter(function (n) { return /^event\d+$/.test(n); });
}
function scanInputs() {
  inputNodes().forEach(function (n) {
    const p = '/dev/input/' + n;
    if (opened.has(p)) return;
    opened.add(p);
    let pending = Buffer.alloc(0);
    const spot = { x: null, y: null, at: 0 };
    const s = fs.createReadStream(p, { highWaterMark: EVSIZE * 64 });
    s.on('data', function (d) {
      pending = pending.length ? Buffer.concat([pending, d]) : d;
      const whole = pending.length - (pending.length % EVSIZE);
      onInputChunk(pending.slice(0, whole), spot);
      pending = pending.slice(whole);
    });
    const drop = function () { opened.delete(p); };
    s.on('error', drop); s.on('close', drop);
  });
}
scanInputs();
setInterval(scanInputs, 10000); // Magic Remote reconnects create new devices

// The user did something: restart the idle timer
function noteActivity(key = true, pointer = false) {
  resetIdle(pointer);
  if (pointer) lastPointer = performance.now();
  // Pointer motion is not a choice of the viewer's: it does not count as activity for the guards that compare
  // userActivity (a screensaver that is starting, the power-on guard). A held remote moves all the time (2.5.4).
  if (pointer) return;
  userActivity++;
  if (key) failedSaverApp = '';
  // The overlay screensaver (fwApp CC_APP) lies over the app in front, so it is closed whatever is in front (2.5.4).
  if (key && fwApp && (fwApp === actualForeground || fwApp === CC_APP) && performance.now() - fwShownAt >= 350) {
    stopScreensaver().catch(err => log('screensaver dismiss:', err.message));
  }
}

// Activity signal #2: lginputhook logs every remote button press with its state (1 down, 0 up), in every app.
// Read as it grows: any press is activity, and a long BACK (412) opens the recent apps wherever you are.
const HOOK_LOG = '/tmp/lginput-hook-lginput2.log';
const BACK_CODE = 412;
let hookPos = -1, hookIno = 0, hookRest = '', backDown = false, backDownAt = 0, backTimer = 0;
// holdOpened: when this BACK hold opened Recently opened; holdLost: something took the screen away while BACK was still held
let holdOpened = 0, holdLost = false;
function openRecentsFromHold() {
  holdOpened = Date.now();
  openRecents(true);
}

// A second process owns the optional native transparent surface. Keep the
// current web overlay as the default, including when a native launch fails.
let nativePanel;
const PANEL_ID='com.aurora.scarlet.panel';
const PANEL_DIR = path.join(BASE, 'panel'), PANEL_FILE = PANEL_DIR + '/scarlet-panel';
/* Scarlet's panel is a process of this backend, not a webOS app: webOS ends every overlay app, also a hidden one, as soon as
   another app comes forward, and starting it again took 1.7 s. It gives up root first (scarlet/src/surface.rs); the groups are
   those webOS gives its own native apps: input, audio, video and the compositor's socket. */
let panelProcess = null;
function panelUser() {
  for (const id of [PANEL_ID, SCARLET]) try { const st = fs.statSync('/var/palm/jail/' + id); if (st.uid > 1000) return st.uid; } catch (_) {}
  return 65534;
}
function startPanel() {
  if (panelProcess) return Promise.resolve({ returnValue: true });
  const child = panelProcess = require('child_process').spawn(PANEL_FILE, [], { cwd: PANEL_DIR, stdio: 'ignore', env: {
    APPID: PANEL_ID, HOME: PANEL_DIR, LANG: 'C', PATH: '/usr/bin:/bin', XDG_RUNTIME_DIR: '/tmp/xdg', SDL_VIDEODRIVER: 'wayland',
    SDL_HINT_WEBOS_REGISTER_APP: 'false', LD_LIBRARY_PATH: '/mnt/bsppart/bsp/lib:/mnt/bsppart/bsp/usr/lib:/usr/lib',
    SCARLET_USER: panelUser() + ' 5000 15,19,29,44,505,509,511,777' } });
  const ended = why => { if (panelProcess !== child) return; panelProcess = null; log('native panel ended:', why); nativePanel?.gone(); };
  child.on('error', err => ended(err.message));
  child.on('exit', (code, signal) => ended(signal || 'code ' + code));
  return Promise.resolve({ returnValue: true });
}
function endPanel(why) {
  const child = panelProcess;
  if (!child) return Promise.resolve(false);
  panelProcess = null;
  log('closed the native panel (' + why + ')');
  child.kill('SIGKILL');
  nativePanel?.gone();
  return Promise.resolve(true);
}
/* Screen glass for the native panel. Over an input or a playing title only the video is taken: the panel is not in that
   picture, so it opens at once and the picture comes in under its glass (the C4 needs 0.18 s for it). Over an app's own pages
   the picture of its graphics comes first (0.04 s). GET /glass-shot.jpg waits for a capture that still runs. */
const overVideo = () => mediaIdle.isInput(actualForeground) || [PC_PLAYER, TV_PLAYER, PLAYER].includes(actualForeground) || performance.now() - playedAt < 8000;
async function panelGlass() {
  if (overVideo()) { captureGlass('VIDEO'); return true; }
  await captureGlass('GRAPHIC');
  return glassShotAt > 0;
}
let panelMisses = 0;
/* While Scarlet is Home its own panels open over inputs and apps, and Aurora's while Aurora is. After two misses in a row the
   web overlay opens until aurorad starts again: a safety net, so the remote's keys always answer. */
const nativePanelOn = () => settings.scarletHome === true && panelMisses < 2 && fs.existsSync(PANEL_FILE);
function panelService() {
  if (!nativePanel) {
    try {
      nativePanel = require('./scarlet-panel').create({
        launch:startPanel, close:(id, why)=>endPanel(why), foreground:()=>actualForeground, glass:screenGlassOn, shown:()=>{ panelMisses = 0; },
        capture:panelGlass, send,
        // What is known without asking the TV, so the panel's first picture is right.
        data:()=>({ settings:settingsResponse(), features:connections.cachedStatus(), pixel:pixelCleaning.status(), recent:{ recent:places.shown(recent) },
          ...(lastConn?.wifi?.state === 'connected' ? { status:connectionStatus(lastConn) } : {}) })
      });
    } catch (err) { log('native overlay unavailable:',err.message); }
  }
  return nativePanel;
}
async function routePanel(key) {
  if (!nativePanelOn()) return false;
  if (nativePanel?.toggle(key)) return true;
  if (!actualForeground || actualForeground === SCARLET || isLauncher(actualForeground) ||
      fwApp || overlayVisible || actualForeground === CC_APP || actualForeground === PANEL_ID) return false;
  if (!panelService()) return false;
  const pressed = performance.now();
  const outcome = await nativePanel.open(key);
  if (outcome !== true) panelMisses++;
  if (outcome === 'tvsettings') return false;      // no web page for these: LG's own open
  if (typeof outcome === 'string') {
    const params = outcome === 'quick' ? {controlCenter:true} : outcome === 'inputs' ? {inputs:true} :
      {recents:true,recent:places.shown(recent),returnTo:fgApp};
    log('native panel did not open:', key, panelMisses > 1 ? '- using the web overlay from now on' : '');
    await launch(CC_APP,params);
    return true;
  }
  log('native panel', key, outcome ? 'on screen after ' + Math.round(performance.now() - pressed) + 'ms' : 'did not open');
  return outcome;
}
async function openRecents(hold) {
  if (await scarletPress('recents') || await routePanel('recents')) return { returnValue: true };
  const params = { recents: true, recent: places.shown(recent), hold: !!hold, returnTo: fgApp };
  return launch(isLauncher(fgApp) ? fgApp : CC_APP, params);
}

/* BACK taken over (tv/keybinds.json binds 412): the hook keeps the remote's BACK from the TV, and Aurora decides.
 *  - a short press: one ordinary BACK is sent to whatever is on screen when the button is let go
 *    (com.webos.service.networkinput/sendSpecialKey: its own input device, which the hook does not see, so no loop)
 *  - held 450 ms: Recently opened, and the app on screen gets no BACK at all
 * webOS itself never sees a held BACK any more, so its own long-BACK action ("back to the last app" after ~1.5 s, built
 * into surface-manager with no setting) cannot happen. Checked on the TV on 2026-11-27: the sent BACK closed the fireworks
 * and went back to HDMI 3 within 0.5 s, with no line in the hook log. Removing 412 from keybinds.json gives BACK back to
 * webOS; backTaken() reads that file, so the two never disagree. If aurorad is not running, tvctl.sh sends the BACK. */
const KEYBINDS = '/home/root/.config/lginputhook/keybinds.json';
let kbStamp = '', kbTaken = false, kbScreensaver = new Set(), kbOverlay = new Set();
function readKeybinds() {
  try {
    const st = fs.statSync(KEYBINDS), stamp = st.mtimeMs + ':' + st.size;
    if (stamp !== kbStamp) {
      kbStamp = stamp;
      const bindings = JSON.parse(fs.readFileSync(KEYBINDS, 'utf8'));
      const b = bindings[BACK_CODE];
      kbTaken = !!(b && b.action && b.action !== 'passthrough');
      kbScreensaver = new Set(Object.keys(bindings).filter(code => bindings[code]?.action === 'exec' &&
        /(?:^|\/)tvctl\.sh\s+screensaver\s*$/.test(bindings[code].command || '')).map(Number));
      // buttons that open Aurora's overlay (Quick Settings, the input picker, Recently opened): its page ends the screensaver
      kbOverlay = new Set(Object.keys(bindings).filter(code => bindings[code]?.action === 'exec' &&
        /(?:^|\/)tvctl\.sh\s+(?:control-center|inputs|recents|tv-settings)\s*$/.test(bindings[code].command || '')).map(Number));
    }
  } catch (e) { kbStamp = ''; kbTaken = false; kbScreensaver.clear(); kbOverlay.clear(); }
}
function backTaken() {
  readKeybinds();
  return kbTaken;
}
function keyDismissesScreensaver(code) {
  if (code === BACK_CODE) return false;
  if (!fwApp) return true;
  readKeybinds();
  // The bound toggle performs the dismissal itself. Doing it here first would restart the saver.
  if (kbScreensaver.has(code)) return false;
  // Over an app the overlay shows the screensaver; a button that opens the overlay again (Quick Settings, inputs) ends it
  // there, and closing the overlay here as well could close what that button just opened.
  return !(fwApp === CC_APP && kbOverlay.has(code));
}
function sendBack() {
  return luna('luna://com.webos.service.networkinput/sendSpecialKey', { key: 'BACK' }, 2000).then(function (r) {
    if (r.returnValue === false) log('could not send BACK:', r.errorText);
    return r;
  });
}
function backPress() {
  if (backDown && Date.now() - backDownAt < 4000) return;     // a lost release must not block BACK for long
  backDown = true; backDownAt = Date.now(); holdOpened = 0; holdLost = false;
  clearTimeout(backTimer);
  backTimer = setTimeout(function () {
    backTimer = 0;
    if (!backDown) return;
    log('BACK held -> recent apps');
    openRecentsFromHold();
  }, cfg.recentsHoldMs);
}
function backRelease() {
  if (!backDown) return;
  backDown = false;
  const short = !!backTimer;
  clearTimeout(backTimer); backTimer = 0;
  if (short && backTaken()) {
    // Any screensaver: BACK only ends it (2.5.4). Over an app the overlay is not the app in front, and the BACK used to go
    // on to the app below (a paused PC film left the film behind the black overlay).
    if (fwApp) stopScreensaver().catch(err => log('screensaver dismiss:', err.message));
    else if (nativePanel?.back()) { /* consume Back before the underlying player */ }
    else if (actualForeground === PC_PLAYER && pcReturn?.arrived) returnFromPcTitle().catch(err => log('PC return:', err.message));
    else if (actualForeground === TV_PLAYER) tvPlayerBack().catch(err => log('TV player BACK:', err.message));
    else sendBack();
  }
  if (holdOpened && holdLost) {
    log('BACK released after something took the screen away -> recent apps again');
    openRecentsFromHold();
  }
  holdOpened = 0; holdLost = false;
}
function onHookLine(line) {
  const m = /state=(\d+) uinput_code=(\d+)/.exec(line);
  if (!m) return;
  const state = +m[1], code = +m[2];
  if (state === 1) noteActivity(keyDismissesScreensaver(code));
  if (code === BLUE_CODE) return blueKey(state);
  if (code !== BACK_CODE || !backTaken()) return;
  if (state === 1) backPress(); else if (state === 0) backRelease();
}
/* Blue button held 600 ms: Game Optimizer on / off. A short press stays the blue button (the hook passes it on as usual). */
const BLUE_CODE = 401;
let blueTimer = 0;
function blueKey(state) {
  clearTimeout(blueTimer); blueTimer = 0;
  if (state !== 1) return;
  const bindings = readJSON(KEYBINDS, {});
  if (settings.blueHold === false || !Object.keys(bindings).some(function (key) { return /aurora\/tvctl\.sh/.test(bindings[key].command || ''); })) return;
  blueTimer = setTimeout(function () { blueTimer = 0; log('blue held -> Game Optimizer'); toggleGame(); }, 600);
}
/* The remote's Guide button (tvctl.sh ui-light), and any other button put on it: the menus at 30 %, again 100 % (owner,
   2026-12-23). A launcher in front changes it itself, so it shows at once. */
function stepUiLight() {
  if (actualForeground === SCARLET && !overlayVisible) scarletPress('uiLight').then(took => { if (!took) nextUiLight(); }).catch(() => {});
  else if (isLauncher(fgApp) && !overlayVisible) launch(fgApp, { uiLight: true }).catch(() => {});
  else {
    const answer = nextUiLight();
    // Scarlet's player reads the new value; the picture stays as it is.
    if (fgApp === PLAYER && !overlayVisible) launch(PLAYER, { uiLight: true }).catch(() => {});
    return answer;
  }
  return { ok: true };
}
function nextUiLight() {
  const next = uiLight() < 100 ? 100 : 30;
  saveSettings({ uiLight: next });
  log('menus at', next + ' %');
  youtube?.update();
  nativePanel?.tell(settingsResponse());
  if (overlayVisible) launch(CC_APP, { readSettings: true }).catch(() => {});
  return { ok: true, uiLight: next };
}
// The log is watched (inotify: a press is seen at once, which a short BACK now waits for) and also read every 100 ms
let hookWatch = null;
function watchHook() {
  if (hookWatch) return;
  try {
    hookWatch = fs.watch(HOOK_LOG, { persistent: false }, function () { readHookLog(); });
    hookWatch.on('error', function () { unwatchHook(); });
  } catch (e) { hookWatch = null; }
}
function unwatchHook() { if (hookWatch) { try { hookWatch.close(); } catch (e) { /* closed */ } hookWatch = null; } }
function readHookLog() {
  let st;
  try { st = fs.statSync(HOOK_LOG); } catch (e) { hookPos = -1; unwatchHook(); return; }
  if (st.ino !== hookIno) {
    hookIno = st.ino; unwatchHook();
    if (hookPos >= 0) hookPos = 0;
    hookRest = '';
  }
  watchHook();
  if (hookPos < 0) { hookPos = st.size; hookRest = ''; return; }
  if (st.size < hookPos) { hookPos = 0; hookRest = ''; }
  if (st.size === hookPos) return;
  let fd;
  try {
    fd = fs.openSync(HOOK_LOG, 'r');
    const len = Math.min(st.size - hookPos, 256 * 1024), buf = Buffer.alloc(len);
    const bytes = fs.readSync(fd, buf, 0, len, hookPos);
    hookPos += bytes;
    const text = hookRest + buf.toString('utf8', 0, bytes), lines = text.split('\n');
    hookRest = lines.pop();
    lines.forEach(onHookLine);
  } catch (e) { /* retried on the next tick */ }
  finally { if (fd !== undefined) try { fs.closeSync(fd); } catch (e) { /* closed */ } }
}
setInterval(readHookLog, 100);

// Recently opened apps (for the launcher's app switcher). LG Input Hook comes in front only when Aurora restarts its
// service (init.d/aurora --inputhook); it is hidden from Aurora's app lists (main.js HELPER_APPS), so not a recent app.
const NOT_RECENT = ['org.webosbrew.inputhook', TV_PLAYER];
let recent = [...new Set((Array.isArray(state.recent) ? state.recent : []).filter(id => typeof id === 'string' && !NOT_RECENT.includes(id)).map(id => places.recentId(id)))];
function noteRecent(app) {
  const id = app ? places.recentId(app) : '';
  if (!id || recent[0] === id || isHome(id) || id === PLAYER || id === cfg.launcherId || NOT_RECENT.includes(id) ||
      /screensaver|com\.webos\.app\.home$/.test(id)) return;
  recent = [id].concat(recent.filter(function (x) { return x !== id; })).slice(0, 10);
  state.recent = recent; saveState();
}
/* Scarlet's own word on the page it was left on: its last question can be 9 s old. */
function scarletLeft(page) {
  places.onPage(page);
  if (!actualForeground || actualForeground === SCARLET) return;
  const overlay = actualForeground === CC_APP;
  // In the list below what came in front of it.
  if (places.menu(SCARLET) && !overlay) { noteRecent(SCARLET); noteRecent(actualForeground); }
  places.onFront(SCARLET, actualForeground, overlay);
}
function removeRecent(ids) {
  recent = recent.filter(id => !ids.includes(id));
  state.recent = recent; saveState();
}
async function stopRecentApp(id) {
  let result = await luna('luna://com.webos.applicationManager/closeByAppId', { id }, 5000);
  if (!result.returnValue) result = await luna('luna://com.palm.webappmanager/killApp', { appId: id }, 5000);
  return result;
}
async function closeAllRecent() {
  const previous = recent.slice();
  const [running, apps] = await Promise.all([
    luna('luna://com.webos.applicationManager/running', {}, 3000), listApps()
  ]);
  if (!Array.isArray(running.running) || !apps.length) throw new Error('Could not read the running apps');
  const launchable = new Set(apps.map(app => app.id));
  const toStop = [...new Set(running.running.map(app => app.id))].filter(id =>
    !isHome(id) && id !== HOME_ID && id !== CC_APP && !INPUT_ID.test(id) &&
    (launchable.has(id) || places.shown(previous).some(entry => entry.startsWith('menu:') && places.apps(entry).includes(id))));
  if (!isHome(fgApp)) {
    const home = await launchHome();
    if (!home.returnValue) throw new Error('Could not switch away from the current input or app');
  }
  const results = await Promise.all(toStop.map(id => stopRecentApp(id)));
  const failed = toStop.filter((id, index) => !results[index].returnValue);
  removeRecent(previous.filter(id => !failed.includes(id)));
  return { ok: !failed.length, failed: failed.length, recent: places.shown(recent) };
}

// The overlay has its own foreground identity. Keep the underlying app for Back and Recents.
const FOREGROUND_URI = 'luna://com.webos.applicationManager/getForegroundAppInfo';
const POWER_URI = 'luna://com.webos.service.tvpower/power/getPowerState';
let fgApp = '', actualForeground = '', foregroundSeenAt = -Infinity, foregroundRevision = 0;
const subscriptions = new Set();
let exiting = false;
process.once('SIGTERM', () => {
  exiting = true;
  subscriptions.forEach(sub => sub.kill());
  // Let the OS end the process. Node's shutdown can wait on blocking /dev/input reads.
  process.kill(process.pid, 'SIGTERM');
});
// One subscription that ends when the function returned here is called (a Bluetooth search).
function listen(uri, params, onMsg, onEnd) {
  const p = cp.spawn('luna-send', ['-i', uri, JSON.stringify(params || {})], { stdio: ['ignore', 'pipe', 'ignore'] });
  subscriptions.add(p);
  let buf = '';
  p.stdout.on('data', d => {
    buf = (buf + d).slice(-65536);
    for (let i; (i = buf.indexOf('\n')) >= 0; buf = buf.slice(i + 1)) {
      const j = buf.indexOf('{');
      if (j >= 0 && j < i) try { onMsg(JSON.parse(buf.slice(j, i))); } catch (_) { /* a line cut in two */ }
    }
  });
  p.on('error', err => log('listening:', uri, err.message));
  p.on('close', () => { subscriptions.delete(p); if (!exiting) onEnd?.(); });
  return () => p.kill();
}
function subscribe(uri, params, onMsg, onStart) {
  const start = function () {
    if (onStart) onStart();
    const p = cp.spawn('luna-send', ['-i', uri, JSON.stringify(Object.assign({ subscribe: true }, params || {}))],
      { stdio: ['ignore', 'pipe', 'ignore'] });
    subscriptions.add(p);
    let buf = '';
    p.stdout.on('data', function (d) {
      buf += d;
      let i;
      while ((i = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, i); buf = buf.slice(i + 1);
        const j = line.indexOf('{');
        if (j >= 0) { try { onMsg(JSON.parse(line.slice(j))); } catch (e) {} }
      }
    });
    p.on('error', function (err) { log('subscription:', uri, err.message); });
    p.on('close', function () {
      subscriptions.delete(p);
      if (!exiting) setTimeout(start, 3000);
    });
  };
  start();
}
/* After Aurora opened at power-on, webOS can still bring the last input up a moment later. Without a key press in
   between, Aurora comes back in front (twice at most, within six seconds). */
let powerGuard = null;
function updateForeground(m) {
  if (m.returnValue === false || typeof m.appId !== 'string') return;
  foregroundSeenAt = performance.now();
  nativePanel?.change(m.appId);
  if (m.appId === PANEL_ID || m.appId === actualForeground) return;
  const previousWindow = actualForeground;
  actualForeground = m.appId;
  // Every change of the app in front, for the crash audit (a black screen, a jump to Home): what came in front, when.
  log('front:', (previousWindow || '-') + ' -> ' + (actualForeground || '-'));
  // LG Sports is blocked: a tile, a notification or a deep link that opens it is closed at once and webOS shows the app below.
  if (cfg.blockLgSports !== false && LG_SPORTS.includes(actualForeground) && (!services || services.held('sportsalarm'))) closeApp(actualForeground, 'LG Sports is blocked').catch(() => {});
  siteTripForeground(previousWindow, actualForeground);
  // Scarlet's submenu that was left: Recently opened (when the viewer wants it there), and where Home goes back to.
  if (previousWindow === SCARLET && places.menu(SCARLET) && actualForeground !== CC_APP) noteRecent(SCARLET);
  places.onFront(previousWindow, actualForeground, actualForeground === CC_APP);
  if (previousWindow === PC_PLAYER && actualForeground === SCARLET) tidyPcPlayer();
  // Once the TV has settled on Home's own picture.
  if (actualForeground === SCARLET && (!previousWindow || mediaIdle.isInput(previousWindow))) setTimeout(() => {
    if (actualForeground === SCARLET && !state.momentPictureOff) steadyPicture?.();
  }, 2500);
  if (actualForeground === TV_PLAYER) tvGuard.start();
  if (actualForeground === YOUTUBE) youtube?.start(); else if (actualForeground !== CC_APP) youtube?.stop();
  /* 2.5.3: the PC player quits by itself when a film Aurora started ends (native/pc-return.patch). webOS then shows
     the card below it, usually Aurora; if it shows anything else (an input, LG's own screen), Aurora's PC submenu
     is opened, as the BACK path does. Only for a film Aurora started (pcReturn arrived), and only when the player has
     really quit: a player the viewer sent to the background (the Input button, Home) is left alone. */
  /* 2.5.4: the player can take several seconds to quit after it left the screen (C4, 2026-12-11: HDMI 2 came in front 8 s
     after Stop, the player still listed as running 0.7 s later, and the viewer was left on HDMI 2). It is asked again
     every 0.5 s for 5 s; a key pressed meanwhile (the viewer chose what is on screen) or a player still running then
     (sent to the background) leaves the screen alone. */
  if (previousWindow === PC_PLAYER && pcReturn?.arrived && actualForeground && actualForeground !== CC_APP &&
      !isLauncher(actualForeground) && actualForeground !== SCARLET) {
    const shown = actualForeground, activity = userActivity, origin = pcReturn.origin;
    let tries = 0;
    const check = async () => {
      if (actualForeground !== shown || userActivity !== activity) return;
      if ((await runningApps()).includes(PC_PLAYER)) { if (++tries < 10) setTimeout(check, 500); return; }
      if (actualForeground !== shown || userActivity !== activity) return;
      pcReturn = null;
      log('PC player quit after its film:', shown, 'in front -> the PC page');
      resumePcCatalog(origin).catch(err => log('PC return:', err.message));
    };
    setTimeout(check, 700);
  }
  watchEmptyFront(previousWindow);
  if (pcReturn && actualForeground && actualForeground !== CC_APP) {
    if (actualForeground === PC_PLAYER && performance.now() <= pcReturn.expires) pcReturn.arrived = true;
    else if (actualForeground !== PC_PLAYER || !pcReturn.arrived) pcReturn = null;
  }
  foregroundRevision++;
  resetIdle();
  if (actualForeground === CC_APP) return;
  const prev = fgApp;
  fgApp = actualForeground;
  if (prev === TV_PLAYER && fgApp !== TV_PLAYER) keepHostedPosition();
  prepareOnInput();
  if (fgApp && fgApp !== failedSaverApp) failedSaverApp = '';
  // Another app (or nothing) in front while the overlay shows the screensaver over an app: the overlay is closed too,
  // or it would stay black over what came (2.5.4). The overlay itself leaving only clears the state.
  if (fwApp === CC_APP && previousWindow !== CC_APP && fgApp !== prev) stopScreensaver().catch(err => log('screensaver dismiss:', err.message));
  else if (fwApp && (previousWindow === CC_APP || fgApp !== prev)) clearFireworks();
  // during a BACK hold that opened Recently opened: note it if something else takes the screen (logged, to see what webOS does)
  if (backDown && holdOpened) {
    log('during the BACK hold:', prev || '?', '->', fgApp, '(' + (Date.now() - holdOpened) + ' ms after opening recent apps)');
    if (!isLauncher(fgApp)) holdLost = true;
  }
  if (fgApp === cfg.nativeScreensaverId && cfg.screensaver === 'aurora' && !cfg.lgScreensaver) {
    log('closing LG screensaver over', prev || '?');
    luna('luna://com.webos.applicationManager/closeByAppId', { id: cfg.nativeScreensaverId });
    return;
  }
  if (fgApp !== prev) noteRecent(fgApp);
  if (powerGuard && performance.now() < powerGuard.until && userActivity === powerGuard.activity &&
      mediaIdle.isInput(fgApp) && powerGuard.tries-- > 0) {
    log('an input took the screen right after power-on (' + fgApp + '): Aurora again');
    launchHome().catch(err => log('Home startup:', err.message));
  }
}
subscribe(FOREGROUND_URI, {}, updateForeground);
// An overlay can be visible while the foreground API still reports HDMI.
subscribe('luna://com.webos.applicationManager/getAppLifeStatus', {}, function (m) {
  if (m.appId !== CC_APP || typeof m.status !== 'string') return;
  overlayIdle = /^(background|preloaded)$/i.test(m.status);
  if (overlayIdle || /^(stop|clos|killed)/i.test(m.status)) {
    overlayVisible = false; overlayStamp = 0; openingPicture = null;
  }
  if (!preparingOverlay && /^foreground$/i.test(m.status)) overlayVisible = true;
  if (/^(stop|clos|killed)/i.test(m.status)) preparingOverlay = false;
  if (preparingOverlay && /^foreground$/i.test(m.status)) {
    preparingOverlay = false;
    prepareDisabled = true;
    closeApp(CC_APP, 'unexpected foreground during hidden preparation');
  }
});
/* Nothing in front (2.5.4). When the app in front quits and webOS puts nothing in its place, the TV shows a black screen.
   On the C4 (2026-12-11) the PC player quit after Stop on a film Aurora had started (native/pc-return.patch) and the screen
   stayed black (no app in front, 25 s until another input was chosen): the 2.5.3 return waited for an app to come in
   front. Now, after 1.2 s with nothing in front while the TV is on, Aurora opens: its PC submenu after a film from there,
   Home otherwise. A TV turning off is left alone (the power state is read again first). */
let emptyFrontTimer = 0, emptyFrontTurn = 0;
function watchEmptyFront(previousWindow) {
  const turn = ++emptyFrontTurn;             // what came in front since ends this look, also between its questions
  clearTimeout(emptyFrontTimer);
  if (actualForeground || !previousWindow || tvPower !== 'Active') return;
  const pcOrigin = pcReturn?.origin;
  const fromPcFilm = previousWindow === PC_PLAYER && !!pcReturn?.arrived;
  const fromTvPlayer = previousWindow === TV_PLAYER;
  const since = performance.now();
  const look = async () => {
    if (turn !== emptyFrontTurn || actualForeground || tvPower !== 'Active' || poweringOff) return;
    // A PC player that ended by itself: nobody else opens anything, and Scarlet comes at once instead of after a second of black.
    // One that still runs was left: what the viewer opened may be on its way, and has as long as after any other app.
    if (fromPcFilm && performance.now() - since < 1150) {
      const running = await runningApps();
      if (turn !== emptyFrontTurn) return;
      if (!running.length || running.includes(PC_PLAYER)) { emptyFrontTimer = setTimeout(look, 150); return; }
    }
    const [power, front] = await Promise.all([luna(POWER_URI, {}, 3000), readForeground().catch(() => null)]);
    if (turn !== emptyFrontTurn || front !== '' || !power || power.state !== 'Active' || power.processing || tvPower !== 'Active') return;
    log('nothing in front after ' + previousWindow + ' -> Aurora' + (fromPcFilm ? '\'s PC page' : fromTvPlayer ? '\'s episodes' : ''));
    if (fromPcFilm) pcReturn = null;
    // The TV catalog stays open under the player: back to its episode list, not Home (2.6.3).
    // Never loop if the native window itself has just exited.
    const result = fromPcFilm ? await resumePcCatalog(pcOrigin) :
      fromTvPlayer && fromScarletPlayer() || previousWindow === PLAYER ? await launch(SCARLET, {}) :
      !fromTvPlayer && previousWindow !== SCARLET ? await launchHome() :
      await launch(launcherId(), fromTvPlayer ? { returnToCatalog: true } : { home: true });
    if (result.returnValue !== true) log('Aurora did not open over the empty screen:', result.errorText || '?');
  };
  emptyFrontTimer = setTimeout(look, fromPcFilm ? 40 : 1200);
}
/* For the SSH reachability task (2.5.2, open): every change of the TV's connection (Wi-Fi state, address, channel,
   internet) is logged, so a time when SSH did not answer can be matched with what the TV's network did. The C4's Wi-Fi
   was on channel 60 (5300 MHz, a DFS channel the router must leave when it detects radar) on 2026-12-09. */
let networkState = '', networkAddress = '', lastConn = null;   // lastConn: the latest answer, for /status (2.6.5)
subscribe('luna://com.webos.service.connectionmanager/getStatus', {}, function (m) {
  if (!m || m.returnValue === false || !m.wifi) return;
  lastConn = m;
  const wifi = m.wifi, wired = m.wired || {};
  networkAddress = (wired.state === 'connected' && wired.ipAddress) || (wifi.state === 'connected' && wifi.ipAddress) || '';
  const state = 'wifi ' + (wifi.state || '?') + (wifi.ipAddress ? ' ' + wifi.ipAddress : '') +
    (wifi.connectedChannel ? ' ch ' + wifi.connectedChannel : '') + ', wired ' + (wired.state || '?') +
    ', internet ' + (m.isInternetConnectionAvailable === true ? 'yes' : m.isInternetConnectionAvailable === false ? 'no' : '?');
  if (state !== networkState) { networkState = state; log('network:', state); }
});
async function readForeground() {
  const revision = foregroundRevision;
  const result = await luna(FOREGROUND_URI, {}, 3000);
  if (result.returnValue !== true || typeof result.appId !== 'string') return null;
  if (foregroundRevision === revision) updateForeground(result);
  return actualForeground;
}

/* LG's own screensaver (general/screenSaverEnabled, a clock after 3 minutes) is switched off: it used to come up over
 * Aurora's fireworks. "lgScreensaver": true in config.json gives it back (to the value it had before). Checked again every
 * 30 minutes in case the TV turns it back on. */
async function lgScreensaver() {
  const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'general', keys: ['screenSaverEnabled'] });
  const cur = r && r.settings && r.settings.screenSaverEnabled;
  if (!cur) return;
  let want = 'off';
  if (cfg.lgScreensaver) { if (!state.lgScreensaverWas) return; want = state.lgScreensaverWas; }
  if (cur === want) return;
  if (want === 'off' && !state.lgScreensaverWas) { state.lgScreensaverWas = cur; saveState(); }
  const w = await luna('luna://com.webos.settingsservice/setSystemSettings', { category: 'general', settings: { screenSaverEnabled: want } });
  log('LG screensaver', cur, '->', want, w.returnValue === false ? 'refused: ' + w.errorText : '');
  if (want !== 'off' && w.returnValue !== false) { delete state.lgScreensaverWas; saveState(); }
}
setTimeout(function () { lgScreensaver().catch(function () {}); }, 8000);
setInterval(function () { lgScreensaver().catch(function () {}); }, 30 * 60000);

let idleBusy = false;
const confirmEmptyMedia = mediaIdle.emptyConfirmation(), stuckLoaded = mediaIdle.loadedConfirmation();
function idleDue(app) {
  return canAutoScreensave(app) && app !== failedSaverApp && !ssActive && !ssStarting && !fwApp && !panelRequest && !isPictureOff(tvPower) &&
    idleSecs() > 0 && performance.now() - lastInput >= idleSecs() * 1000;
}
/* Paused media (2.5.2): 15 s after a pause (the pause is a key press, so it restarts the idle time), the screensaver
   covers the paused title in any app, the TV submenu's player and the PC player included, also when the general idle
   time is longer (60 s on the C4). The TV's media report is asked at most every 4 s while waiting, and seeing playback
   restarts the wait. pausedIdleSeconds in settings.json or config.json changes the 15 s; 0 turns it off. */
function pausedSecs() {
  const s = settings.pausedIdleSeconds ?? cfg.pausedIdleSeconds;
  return typeof s === 'number' && s >= 0 && s <= 7200 ? s : 15;
}
// 0 (2.5.4: "Same as Screensaver starts after" in the launcher): a paused title waits the general idle time
function pausedWait() { return pausedSecs() || idleSecs(); }
let pausedCheckAt = -Infinity, playedAt = -Infinity;
/* When something stops playing, the countdown starts then (owner, 2026-12-23). The media report was only asked once the wait was
   over: a YouTube preview that ended a second before that got the screensaver at once. The TV now says when it changes, and a
   check that finds the end late starts the wait from there. */
let mediaRuns = false;
function noteMedia(media) {
  if (mediaIdle.mediaActive(media)) { mediaRuns = true; playedAt = performance.now(); return false; }
  if (!mediaRuns || !media || media.returnValue === false || !Array.isArray(media.foregroundAppInfo)) return false;
  mediaRuns = false; playedAt = performance.now();
  resetIdle();
  return true;
}
/* Why the screensaver did not start although nobody pressed a key (2.5.3): once per app every 5 minutes, what the TV's
   media report and pipelines said. Owner report of 2026-12-10: no screensaver in Apple TV and YouTube while browsing or
   paused. The lines show whether an app keeps a preview or a paused pipeline busy. */
const noScreensaverLogged = new Map();
function mediaSummary(media, pipelines) {
  const fg = (media?.foregroundAppInfo || []).filter(Boolean).map(item =>
    (item.appId || '?') + ':' + (item.playState || item.playbackState || item.mediaState || (item.playing === true ? 'playing' : item.playing === false ? 'not playing' : '?')));
  const list = mediaIdle.pipelineList(pipelines) || [];
  const pl = list.filter(Boolean).map(item => (item.currentAppId || '?') + ':' + (item.type || '?') +
    (item.is_foreground ? ':front' : '') + ':' + (Array.isArray(item.resource) ? item.resource.length + 'res' : '?') +
    (item.playState || item.pipelineState || item.state ? ':' + (item.playState || item.pipelineState || item.state) : ''));
  return 'media [' + fg.join(', ') + '] pipelines [' + pl.join(', ') + ']';
}
function noScreensaver(app, why, media, pipelines) {
  const last = noScreensaverLogged.get(app) || -Infinity;
  if (performance.now() - last < 300000) return;
  noScreensaverLogged.set(app, performance.now());
  log('no screensaver in ' + app + ' (' + why + '):', mediaSummary(media, pipelines));
}
function pausedDue(app) {
  return canAutoScreensave(app) && app !== failedSaverApp && !ssActive && !ssStarting && !fwApp && !panelRequest && !isPictureOff(tvPower) &&
    idleSecs() > 0 && performance.now() - Math.max(lastPress, lastPointer) >= pausedWait() * 1000 &&
    (performance.now() - pausedCheckAt >= 4000 || idleDue(app));
}
// true when it acted (the screensaver started, or playback was seen and the wait restarted)
async function pausedScreensaver(expected) {
  pausedCheckAt = performance.now();
  const revision = pressRevision;     // pointer motion does not count here (see lastPress)
  const [power, media] = await Promise.all([luna(POWER_URI, {}, 3000), luna('luna://com.webos.media/getForegroundAppInfo', {}, 3000)]);
  if (pressRevision !== revision || actualForeground !== expected) return true;
  if (noteMedia(media)) return true;
  if (mediaIdle.mediaActive(media)) { playedAt = performance.now(); resetIdle(); return true; }
  // A menu, not a paused title: the viewer's own idle time counts, from the last press and from the last thing that played (the
  // next video of a list may take a while to load).
  const stuck = stuckLoaded(media, expected) && performance.now() - Math.max(playedAt, lastPress) >= idleSecs() * 1000;
  if (!power || power.returnValue !== true || power.state !== 'Active' || !(stuck || mediaIdle.mediaPaused(media, expected))) return false;
  if (await readForeground() !== expected || pressRevision !== revision || fwApp || ssStarting) return true;
  log((stuck ? 'nothing plays, ' : 'paused ') + pausedWait() + 's in ' + expected + ' -> screensaver');
  await startScreensaver(true);
  return true;
}
subscribe('luna://com.webos.media/getForegroundAppInfo', {}, noteMedia);
setInterval(async function () {
  if (idleBusy) return;
  idleBusy = true;
  try {
    if (performance.now() - foregroundSeenAt >= 10000) await readForeground();
    if (fwApp && !fwConfirmed && performance.now() - fwShownAt >= 5000) {
      if (fwGuard) failedSaverApp = fwGuard.previous;
      log('screensaver window did not confirm its launch; closing it');
      await stopScreensaver();
      return;
    }
    const expected = actualForeground;
    if (pausedDue(expected) && await pausedScreensaver(expected)) return;
    if (!idleDue(expected)) return;
    const revision = idleRevision;
    const stillIdle = () => idleRevision === revision && actualForeground === expected && idleDue(expected);
    const readMedia = () => Promise.all([
      luna(POWER_URI, {}, 3000),
      luna('luna://com.webos.media/getForegroundAppInfo', {}, 3000),
      luna('luna://com.webos.media/getActivePipelines', {}, 3000)
    ]).then(values => {
      // Start the idle interval after playback, rather than immediately covering a paused app.
      noteMedia(values[1]);
      if (!mediaIdle(values[1], values[2], expected)) { noScreensaver(expected, 'media reported busy', values[1], values[2]); resetIdle(); }
      return values;
    });
    if (await mediaIdle.readyToStart(expected, readForeground, readMedia, stillIdle, !isLauncher(expected),
      (media, pipelines, foreground) => confirmEmptyMedia(media, pipelines, foreground, revision),
      (why, media, pipelines) => {
        const list = mediaIdle.pipelineList(pipelines) || [];
        if (media?.foregroundAppInfo?.length || list.some(item => item?.currentAppId === expected)) noScreensaver(expected, why, media, pipelines);
      })) {
      log('idle ' + idleSecs() + 's in ' + expected + ' -> screensaver');
      await startScreensaver(true);
    }
  } catch (e) {
    log('idle error', e && e.message);
  } finally {
    idleBusy = false;
  }
}, 2000);

/* ---------------------------------------------------------- apps */
// LG's Content Store (where Netflix etc. come from) is titled just "Apps"; the Homebrew Channel is the store for homebrew apps
const STORE_IDS = ['com.webos.app.discovery', 'org.webosbrew.hbchannel'];
const TITLE_OVERRIDES = { 'com.webos.app.discovery': 'App Store' };
function removalMethod(app) {
  if (!app || app.removable !== true || app.systemApp || app.id === SCARLET || app.id === cfg.launcherId || app.id === HOME_ID ||
      app.id === CC_APP || app.id === TV_PLAYER || STORE_IDS.indexOf(app.id) >= 0) return '';
  if (app.folderPath === '/media/developer/apps/usr/palm/applications/' + app.id) return 'dev/remove';
  if (app.folderPath === '/media/cryptofs/apps/usr/palm/applications/' + app.id) return 'remove';
  return '';
}
let appsRead = null, appsCache = null, appsCachedAt = 0, appListRevision = 0;
function listApps() {
  if (appsCache && performance.now() - appsCachedAt < 2500) return Promise.resolve(appsCache);
  if (appsRead) return appsRead;
  const revision = appListRevision;
  const pending = readApps().then(apps => {
    if (revision === appListRevision) { appsCache = apps; appsCachedAt = performance.now(); }
    return apps;
  }).finally(() => { if (appsRead === pending) appsRead = null; });
  appsRead = pending;
  return pending;
}
async function readApps() {
  const r = await luna('luna://com.webos.applicationManager/listApps', {}, 8000);
  if (!Array.isArray(r.apps)) throw new Error('Could not read installed apps');
  return r.apps
    .filter(function (a) { return a.visible !== false && a.id !== TV_PLAYER && a.id !== SCARLET && a.id !== PLAYER && a.id !== cfg.launcherId && a.id !== HOME_ID && cfg.hiddenApps.indexOf(a.id) < 0; })
    .map(function (a) {
      let ic = a.extraLargeIcon || a.largeIcon || a.icon || '';
      if (ic && ic.charAt(0) !== '/' && a.folderPath) ic = path.join(a.folderPath, ic);
      return {
        id: a.id,
        title: TITLE_OVERRIDES[a.id] || a.title || a.id,
        store: STORE_IDS.indexOf(a.id) >= 0,
        removable: !!removalMethod(a),
        icon: ic ? '/icon?p=' + encodeURIComponent(ic) : '',
        color: a.iconColor || a.bgColor || '',
        system: !!a.systemApp
      };
    })
    .sort(function (a, b) { return a.title.localeCompare(b.title); });
}
/* Home launcher swap (Scarlet, 2026-12-21: "the ability to swap to Scarlet in launcher settings"). Scarlet is installed on
   demand from the kit install.sh keeps in kits/ (never as part of a deploy), then made Home and opened, because the viewer
   chose it from the launcher in front. Back to Aurora opens Aurora. One swap at a time. */
const SCARLET_KITS = path.join(BASE, 'kits');
let scarletSwap = null;
async function scarletInstalled() {
  const r = await luna('luna://com.webos.applicationManager/getAppInfo', { id: SCARLET }, 4000);
  return !!(r && r.returnValue !== false && r.appInfo && r.appInfo.id === SCARLET);
}
function scarletKit() {
  let names = [];
  try { names = fs.readdirSync(SCARLET_KITS); } catch (e) { return null; }
  const kit = names.filter(n => /^com\.aurora\.scarlet_[\d.]+_arm\.ipk$/.test(n)).sort().pop();
  return kit ? path.join(SCARLET_KITS, kit) : null;
}
const SCARLET_MARK = path.join(SCARLET_KITS, 'installed.json');
// The kit is read once; it only changes with a deploy.
let kitKnown = { id: '', digest: '' };
function kitDigest(file) {
  try {
    const st = fs.statSync(file), id = file + '|' + st.size + '|' + st.mtimeMs;
    if (kitKnown.id !== id) kitKnown = { id, digest: require('crypto').createHash('sha256').update(fs.readFileSync(file)).digest('hex') };
    return kitKnown.digest;
  } catch (e) { return ''; }
}
/* The same recipe as install.sh: a copy in /tmp and a subscribed install that is read until "installed" or an error. */
function installScarlet() {
  const kit = scarletKit();
  if (!kit) return Promise.resolve({ ok: false, error: 'The Scarlet package is not on this TV. Deploy Aurora with the native kit first.' });
  const tmp = '/tmp/aurora-scarlet.ipk';
  try { fs.copyFileSync(kit, tmp); } catch (e) { return Promise.resolve({ ok: false, error: 'Could not prepare the Scarlet package' }); }
  log('installing Scarlet from', path.basename(kit));
  return new Promise(resolve => {
    let out = '', done = false;
    const child = require('child_process').spawn('luna-send', ['-i', 'luna://com.webos.appInstallService/dev/install',
      JSON.stringify({ id: SCARLET, ipkUrl: tmp, subscribe: true })], { stdio: ['ignore', 'pipe', 'ignore'] });
    const finish = result => {
      if (done) return;
      done = true; clearTimeout(timer);
      try { child.kill(); } catch (e) { /* gone */ }
      fs.unlink(tmp, () => {});
      if (result.ok) { appListRevision++; appsCache = null; appsRead = null; writeJSON(SCARLET_MARK, { sha256: kitDigest(kit) }); }
      log('Scarlet install:', result.ok ? 'installed' : result.error);
      resolve(result);
    };
    const timer = setTimeout(() => finish({ ok: false, error: 'Scarlet did not finish installing' }), 150000);
    child.stdout.on('data', chunk => {
      out = (out + chunk).slice(-8192);
      if (/"installed"/.test(out)) finish({ ok: true, installed: true });
      else { const m = out.match(/"errorText"\s*:\s*"([^"]{1,160})"/) || (/failed/.test(out) ? [0, 'The TV refused the Scarlet package'] : null); if (m) finish({ ok: false, error: m[1] }); }
    });
    child.on('error', () => finish({ ok: false, error: 'Could not start the installer' }));
    child.on('close', () => finish({ ok: false, error: 'The installer stopped before Scarlet was installed' }));
  });
}
function swapHome(on) {
  if (scarletSwap) return scarletSwap;
  scarletSwap = (async () => {
    let installed = false;
    // A kit that changed since the last install replaces the installed Scarlet (never while Scarlet is in front).
    const kit = on ? scarletKit() : null;
    const newer = !!kit && readJSON(SCARLET_MARK, {}).sha256 !== kitDigest(kit), stale = newer && actualForeground !== SCARLET;
    const present = on && await scarletInstalled();
    // Scarlet is new here, also where Aurora was: scarletd does what belongs to a first install (scarletd/src/first.rs) once Scarlet runs.
    const first = on && !present && !readJSON(SCARLET_MARK, {}).sha256 && !fs.existsSync('/media/developer/apps/usr/palm/applications/' + SCARLET + '/appinfo.json');
    if (on && (stale || !present)) {
      // An older copy still running in the background would come forward instead of the new one.
      if (present) await closeApp(SCARLET, 'a newer Scarlet is being installed').catch(() => {});
      const r = await installScarlet();
      if (!r.ok) return r;
      installed = true;
      if (first) writeJSON(path.join(SCARLET_KITS, 'first.json'), { at: Date.now(), tries: 0 });
    }
    if (!on) scarletTrial = null;
    saveSettings({ scarletHome: !!on });
    log('Home launcher:', on ? 'Scarlet' : 'Aurora');
    let opened;
    if (on) {
      // Opened here and not through launchHome, which would answer with Aurora when the TV refuses Scarlet.
      opened = await launch(SCARLET, {}, 5000).catch(() => null);
      if (!opened || opened.returnValue !== true) {
        saveSettings({ scarletHome: false });
        log('Scarlet could not be opened: Aurora stays Home');
        return { ok: false, error: 'Scarlet could not be opened', scarletHome: false, installed, settings: settingsResponse() };
      }
      watchScarletStart(true);
      handOver();
    } else opened = await launchHome().catch(() => null);
    // Back on Aurora: Scarlet's GL process and textures are released once Aurora is in front.
    if (!on) setTimeout(() => { if (actualForeground !== SCARLET) closeApp(SCARLET, 'Aurora is Home again').catch(() => {}); }, 3000);
    const note = newer && !installed ? 'A newer Scarlet is on the TV and was not installed, because Scarlet is on the screen. Open an input or another app and do this again.' : undefined;
    return { ok: true, scarletHome: !!on, installed, note, opened: !!(opened && opened.returnValue !== false), settings: settingsResponse() };
  })().finally(() => { scarletSwap = null; });
  return scarletSwap;
}
/* Scarlet is Home: its own service (scarletd, 64-bit) takes over. This one ends, and the supervisor in init.d/aurora starts the other.
   After the answer to the launcher, and not when scarletd could not stay up since the TV started. */
function handOver() {
  if (!fs.existsSync(path.join(BASE, 'scarletd')) || fs.existsSync('/tmp/scarletd-failed')) return;
  setTimeout(() => {
    if (settings.scarletHome !== true) return;
    log('Scarlet is Home: scarletd takes over');
    process.kill(process.pid, 'SIGTERM');
  }, 3000);
}
const removingApps = new Set();
async function uninstallApp(id) {
  if (removingApps.has(id)) return [409, { error: 'Uninstall already in progress' }];
  removingApps.add(id);
  try {
    const installed = await luna('luna://com.webos.applicationManager/listApps', {}, 4000);
    if (!installed.returnValue || !Array.isArray(installed.apps)) return [502, { error: 'Could not read installed apps' }];
    const method = removalMethod(installed.apps.find(function (app) { return app.id === id; }));
    if (!method) return [403, { error: 'This app cannot be uninstalled' }];
    const reply = await luna('luna://com.webos.appInstallService/' + method, { id: id }, 10000);
    if (!reply.returnValue) return [502, { error: 'The TV rejected the uninstall' }];
    const deadline = Date.now() + 22000;
    do {
      await new Promise(function (resolve) { setTimeout(resolve, 600); });
      const current = await luna('luna://com.webos.applicationManager/listApps', {}, 3000);
      if (!current.returnValue || !Array.isArray(current.apps) || current.apps.some(function (app) { return app.id === id; })) continue;
      appListRevision++; nativePanel?.refresh(); appsCache = null; appsRead = null;
      const dock = readJSON(DOCK_FILE, null);
      if (Array.isArray(dock)) writeJSON(DOCK_FILE, dock.filter(function (item) { return item !== id; }));
      if (Array.isArray(settings.ccApps)) saveSettings({ ccApps: settings.ccApps.filter(function (item) { return item !== id; }) });
      const plexMode = { 'com.aurora.play': 'aurora-play', 'com.beb.plxnative': 'plxnative' }[id];
      if (plexMode && settings.plexPlayer === plexMode) saveSettings({ plexPlayer: 'auto' });
      recent = recent.filter(function (item) { return item !== id; }); state.recent = recent; saveState();
      log('uninstalled app', id);
      return [200, { ok: true }];
    } while (Date.now() < deadline);
    return [504, { error: 'The TV has not confirmed the uninstall' }];
  } finally {
    removingApps.delete(id);
  }
}

const PREFERRED = ['YouTube', 'Nuvio', 'Stremio', 'CSWeb', 'Jellyfin', 'Netflix', 'Prime Video',
  'ZEE5', 'JioHotstar', 'Glasshouse', 'SysDVR', 'App Store', 'Homebrew'];
async function getDock() {
  const saved = readJSON(DOCK_FILE, null);
  if (Array.isArray(saved)) return saved;
  const apps = await listApps();
  const dock = [];
  PREFERRED.forEach(function (t) {
    const a = apps.find(function (x) { return x.title.toLowerCase().indexOf(t.toLowerCase()) === 0; });
    if (a && dock.indexOf(a.id) < 0) dock.push(a.id);
  });
  if (!dock.length) apps.filter(function (a) { return !a.system; }).slice(0, 12)
    .forEach(function (a) { dock.push(a.id); });
  return dock;
}

/* ---------------------------------------------------------- hdmi inputs */
const INPUTS_FILE = path.join(BASE, 'inputs.json');       // per-input choices made in the launcher
const LOGO_DIR = path.join(BASE, 'logos');                // optional <kind>.png supplied by the owner
const HDMI_PORTS = [1, 2, 3, 4];
const INPUT_KINDS = ['auto', 'ps5', 'switch', 'switch2', 'xbox', 'appletv', 'pc', 'streamer', 'tv', 'hdmi'];
// The same as in scarletd/src/apps.rs.
const INPUT_LOGOS = ['auto', 'playstation', 'switch', 'switch2', 'xbox', 'windows', 'windows4', 'appletv', 'pc', 'desk', 'streamer', 'earlier', 'hdmi'];
const INPUT_SYMBOLS = ['auto', 'playstation', 'ps5', 'switch', 'switch2', 'xbox', 'windows', 'appletv', 'pc', 'tower', 'desk', 'stream', 'streamer', 'hdmi'];
const INPUT_ID = /^com\.webos\.app\.hdmi[1-4]$/;

// "auto": what is plugged in, out of everything the TV and the device say; empty when nothing tells. The list of scarletd/src/apps.rs.
function deviceNames(d) {
  return [d].concat(Array.isArray(d.subList) ? d.subList : []).flatMap(x => ['label', 'spdProductDescription', 'spdSourceDeviceInfo', 'spdVendorName', 'osdName', 'brandName'].map(k => x[k]))
    .filter(v => typeof v === 'string' && v).join(' | ');
}
function guessKind(names) {
  if (/switch ?2\b/i.test(names)) return 'switch2';
  if (/nintendo|(^|\| )switch( oled| lite)?( \||$)/i.test(names)) return 'switch';
  if (/\bps ?[345]\b|playstation|\bscei\b/i.test(names)) return 'ps5';
  if (/xbox/i.test(names)) return 'xbox';
  if (/apple ?tv/i.test(names)) return 'appletv';
  if (/stream|chromecast|google ?tv|fire ?tv|firestick|shield|\broku\b|mi ?box/i.test(names)) return 'streamer';
  if (/\b(pc|computer|desktop|laptop|windows|nvidia|geforce|radeon|amd|intel)\b/i.test(names)) return 'pc';
  if (/\bconsole\b/i.test(names)) return 'console';
  return '';
}
function logoURLs() {
  const out = {};
  ['ps5', 'pc', 'streamer'].forEach(function (k) {
    const file = path.join(LOGO_DIR, k + '.png');
    if (fs.existsSync(file)) out[k] = '/icon?p=' + encodeURIComponent(file);
  });
  return out;
}
function hdmiState(device) {
  const plugged = typeof device.hdmiPlugIn === 'boolean' ? device.hdmiPlugIn : device.connected;
  if (plugged === false) return 'unplugged';
  if (device.hdmiSignalExist === true) return 'on';
  const cec = (Array.isArray(device.subList) ? device.subList : []).find(item => item.id === 'SIMPLINK' && item.cecPower);
  const power = cec ? String(cec.cecPower).toLowerCase() : '';
  if (power === 'on') return 'on';
  if (power === 'off' || power === 'standby') return 'off';
  if (device.activate === true) return 'idle'; // A live port can lose video when a PC blanks its display.
  if (device.hdmiSignalExist === false) return 'no-signal';
  return 'unknown';
}
// The Input button starts a read while the picker opens, so the picker's own request finds a fresh answer.
let inputStatus = null, inputStatusRead = null;
function readInputStatus(maxAge) {
  if (inputStatus && performance.now() - inputStatus.at <= maxAge) return Promise.resolve(inputStatus.devices);
  if (!inputStatusRead) {
    inputStatusRead = luna('luna://com.webos.service.eim/getAllInputStatus', {}, 3000).then(function (r) {
      const devices = (r && r.devices) || [];
      if (r && r.returnValue !== false) inputStatus = { at: performance.now(), devices: devices };
      return devices;
    }).finally(function () { inputStatusRead = null; });
  }
  return inputStatusRead;
}
async function listInputs() {
  const saved = readObject(INPUTS_FILE);
  // Distinguish unplugged, active video, CEC power and an active port with a blank picture.
  const devices = await readInputStatus(800);
  return {
    logos: logoURLs(),
    // The input on screen, also while a panel lies over it.
    current: INPUT_ID.test(fgApp) ? fgApp : '',
    inputs: HDMI_PORTS.map(function (port) {
      const id = 'com.webos.app.hdmi' + port;
      const dev = devices.find(function (x) { return x.appId === id; }) || {};
      const mine = saved[id] || {};
      const label = typeof dev.label === 'string' ? dev.label : '';
      let icon = typeof dev.icon === 'string' ? dev.icon : '';
      if (icon.charAt(0) === '/') icon = '/icon?p=' + encodeURIComponent(icon);
      else if (!/^https?:\/\//.test(icon)) icon = '';
      const kind = INPUT_KINDS.indexOf(mine.kind) >= 0 ? mine.kind : 'auto';
      return {
        id: id, port: port, label: label, tvIcon: icon,
        connected: typeof dev.connected === 'boolean' ? dev.connected : null,
        signalActive: typeof dev.hdmiSignalExist === 'boolean' ? dev.hdmiSignalExist : null,
        deviceState: hdmiState(dev),
        kind: kind, shown: kind === 'auto' ? guessKind(deviceNames(dev)) || 'hdmi' : kind, hidden: !!mine.hidden,
        logo: INPUT_LOGOS.includes(mine.logo) ? mine.logo : 'auto', symbol: INPUT_SYMBOLS.includes(mine.symbol) ? mine.symbol : 'auto', tab: mine.tab !== false
      };
    })
  };
}
function saveInput(change) {
  const saved = readObject(INPUTS_FILE);
  const cur = Object.assign({}, saved[change.id]);
  if (INPUT_KINDS.indexOf(change.kind) >= 0) cur.kind = change.kind;
  if (INPUT_LOGOS.includes(change.logo)) cur.logo = change.logo;
  if (INPUT_SYMBOLS.includes(change.symbol)) cur.symbol = change.symbol;
  if (typeof change.hidden === 'boolean') cur.hidden = change.hidden;
  if (typeof change.tab === 'boolean') cur.tab = change.tab;
  saved[change.id] = cur;
  writeJSON(INPUTS_FILE, saved);
}

/* ---------------------------------------------------------- bing wallpaper */
// A packaged local image is available before the daemon or network answers a cold page load.
/* The wallpaper stays a 4K file (the gallery keeps only 4K pictures), but the launcher's page is 1920x1080: Home is
   served a 1920x1080 copy made with the preview (wallpaper.py), a quarter of the decoding work and memory. ?full=1
   gives the 4K file. A picture without its copy yet is served in 4K. */
function screenCopy(file) {
  return /\.uhd\.jpg$/.test(file || '') ? file.replace(/\.uhd\.jpg$/, '.screen.jpg') : '';
}
async function publishWallpaper(meta) {
  const dirs = [path.join(BASE, 'home-app'), '/media/developer/apps/usr/palm/applications/com.aurora.launcher'];
  const startupDir = path.join(BASE, 'startup-wallpaper');
  if (!meta) {
    for (const name of ['current.jpg', 'current.json']) {
      try { await fs.promises.unlink(path.join(startupDir, name)); } catch (err) { if (err.code !== 'ENOENT') throw err; }
    }
    for (const dir of dirs) {
      for (const name of ['wallpaper-local.jpg', 'wallpaper-local.css', 'wallpaper-splash.png']) {
        try { fs.unlinkSync(path.join(dir, name)); } catch (err) { if (err.code !== 'ENOENT') log('wallpaper preview:', err.message); }
      }
    }
    return;
  }
  if (!/^\d{8}(?:-[a-z0-9-]{1,96})?$/.test(meta.date) || !fs.existsSync(meta.file)) return;
  await fs.promises.mkdir(startupDir, { recursive: true });
  const selectedImage = path.join(startupDir, 'current.jpg');
  const stat = await fs.promises.stat(meta.file);
  const selected = { id: meta.date, size: stat.size, mtime: stat.mtimeMs };
  const previous = readJSON(path.join(startupDir, 'current.json'), null);
  if (JSON.stringify(previous) !== JSON.stringify(selected) || !fs.existsSync(selectedImage)) {
    await fs.promises.copyFile(meta.file, selectedImage + '.tmp');
    await fs.promises.rename(selectedImage + '.tmp', selectedImage);
    writeJSON(path.join(startupDir, 'current.json'), selected);
  }
  const previewFile = path.join(WP_DIR, meta.date + '.preview.jpg');
  const splashFile = path.join(WP_DIR, meta.date + '.splash.png');
  const screenFile = screenCopy(meta.file);
  let preview;
  try {
    if (!fs.existsSync(previewFile) || !fs.existsSync(splashFile) || (screenFile && !fs.existsSync(screenFile))) {
      await new Promise((resolve, reject) => cp.execFile('python3',
        [path.join(BASE, 'wallpaper.py'), meta.file, previewFile, splashFile].concat(screenFile ? [screenFile] : []),
        { timeout: 30000 }, err => err ? reject(err) : resolve()));
    }
    preview = await fs.promises.readFile(previewFile);
  } catch (err) { log('wallpaper preview:', err.message); }
  const hasSplash = fs.existsSync(splashFile);
  const background = preview ? 'url("data:image/jpeg;base64,' + preview.toString('base64') + '")' :
    'url("wallpaper-local.jpg?d=' + meta.date + '")';
  const stylesheet = ':root{--wallpaper-day:' + meta.date + '}#bg{background:' + background + ' center/cover}\n';
  await Promise.all(dirs.map(async function (dir) {
    if (!fs.existsSync(path.join(dir, 'index.html'))) return;
    try {
      const image = path.join(dir, 'wallpaper-local.jpg'), css = path.join(dir, 'wallpaper-local.css');
      const splash = path.join(dir, 'wallpaper-splash.png');
      const currentStylesheet = await fs.promises.readFile(css, 'utf8').catch(err => {
        if (err.code !== 'ENOENT') throw err;
        return '';
      });
      if (currentStylesheet === stylesheet && fs.existsSync(image) && (!hasSplash || fs.existsSync(splash))) return;
      await fs.promises.copyFile(selectedImage, image + '.tmp');
      await fs.promises.rename(image + '.tmp', image);
      if (hasSplash) {
        await fs.promises.copyFile(splashFile, splash + '.tmp');
        await fs.promises.rename(splash + '.tmp', splash);
      }
      await fs.promises.writeFile(css + '.tmp', stylesheet);
      await fs.promises.rename(css + '.tmp', css);
    } catch (err) { log('local wallpaper:', err.message); }
  }));
}
const wallpapers = require('./wallpapers')({ dir: WP_DIR, market: cfg.bingMarket, publish: publishWallpaper, log,
  mylookWallpaper: mylookTheme?.wallpaper });
wallpapers.start();

/* ---------------------------------------------------------- movie / show info */
function get(url, asBuffer, redirects, headers) {
  return new Promise(function (resolve, reject) {
    const lib = url.indexOf('http://') === 0 ? http : https;     // http only for a local test server
    const req = lib.get(url, { headers: Object.assign({ 'User-Agent': 'Mozilla/5.0 (Web0S; SmartTV)' }, headers || {}), timeout: 20000 }, function (res) {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && (redirects || 0) < 5) {
        res.resume();
        return resolve(get(new URL(res.headers.location, url).toString(), asBuffer, (redirects || 0) + 1));
      }
      if (res.statusCode !== 200) { res.resume(); return reject(new Error('HTTP ' + res.statusCode)); }
      const chunks = [];
      res.on('data', function (chunk) { chunks.push(chunk); });
      res.on('end', function () {
        const body = Buffer.concat(chunks);
        resolve(asBuffer ? body : body.toString('utf8'));
      });
    });
    req.on('timeout', function () { req.destroy(new Error('timeout')); });
    req.on('error', reject);
  });
}
const media = require('./media')({ base: BASE, get: get, region: cfg.tmdbRegion, apiBase: process.env.AURORA_TMDB_API });
// Remote buttons and bug reports (2.5.3): tv/remote.js, tv/report.js
let remoteButtons = null, reports = null;
try { remoteButtons = require('./remote')({ base: BASE, log, settings, saveSettings }); }
catch (e) { log('remote buttons unavailable:', e.message); }
try {
  reports = require('./report')({ base: BASE, log, version: readJSON(path.join(BASE, 'release.json'), { version: '?' }).version,
    foreground: () => actualForeground, memory: () => ({ available: memAvailableMB(), swapFree: swapFreeMB() }),
    names: () => [lastConn?.wifi?.ssid, state.wifiJoined, plex?._state().server?.name] });
  // a kernel fault before this start (the TV restarted itself) becomes a report, once the network is up
  setTimeout(() => { reports.checkFault().catch(e => log('report:', e.message)); }, 90000);
} catch (e) { log('reports unavailable:', e.message); }
const updater = require('./updater')({ base: BASE, version: readJSON(path.join(BASE, 'release.json'), { version: '2.1.1' }).version,
  startWorker: () => {
    const output = fs.openSync(path.join(BASE, 'update.log'), 'a', 0o600);
    try {
      const child = cp.spawn(process.execPath, [path.join(BASE, 'updater-worker.js')], {
        detached: true, stdio: ['ignore', output, output] });
      child.unref(); return child.pid;
    } finally { fs.closeSync(output); }
  }
});

/* ---------------------------------------------------------- privacy: ad & telemetry blocker, privacy switches, background services
 * Ported from Glasshouse (MIT), see THIRD_PARTY_NOTICES.md. A failure here must never stop the launcher backend. */
let services = null, privacy = null;
try {
  services = require('./services')({ base: BASE, log: log, defaultHeld: cfg.blockLgSports === false ? [] : ['sportsalarm', 'sportsalert'] });
  // LG ads and tips are held off by default (blockLgPromotions: false leaves them to LG).
  privacy = require('./privacy')({ base: BASE, log: log, luna: luna, services: services,
    defaultHolds: cfg.blockLgPromotions === false ? [] : ['screenSaverAd', 'homePromotion', 'contentRecommendation', 'livePromotion', 'aiNudge', 'aiSettingsNudge'] });
  services.start();
  privacy.start();
} catch (e) { log('privacy module failed to start:', e && e.message); }
// Ends the programs that run from these files (AirPlay's and Chromecast's receivers, once their feature is off).
function endPrograms(files) {
  for (const pid of fs.readdirSync('/proc').filter(name => /^\d+$/.test(name))) {
    let program = '';
    try { program = fs.readFileSync('/proc/' + pid + '/cmdline', 'utf8').split('\0')[0]; } catch (_) { continue; }
    if (files.includes(program)) try { process.kill(+pid, 'SIGTERM'); log('ended', path.basename(program)); } catch (_) { /* gone */ }
  }
}
const connections = require('./connectivity')({
  base: BASE, log,
  p2p: args => new Promise(resolve => {
    cp.execFile('/usr/sbin/wpa_cli', ['-i', 'p2p0', ...args], { timeout: 1500 },
      (err, stdout) => resolve(err ? null : stdout.trim()));
  }),
  optional: (services?.catalog || []).map(item => item.unit).filter(Boolean),
  receivers: require('./connectivity').RECEIVERS,
  mount: (args, off) => new Promise((resolve, reject) => cp.execFile(off ? '/usr/bin/umount' : '/usr/bin/mount', args, { timeout: 3000 }, err => err ? reject(err) : resolve())),
  end: endPrograms,
  again: fn => setTimeout(fn, 10000),
  // LG's bus starts a receiver when it is asked something.
  wake: id => Promise.all((id === 'airplay' ? ['airplay.service/getStatus'] : id === 'chromecast' ? ['com.webos.service.chromecast.provisioning/getStatus', 'com.webos.chromecast.cell/getStatus'] : [])
    .map(uri => luna('luna://' + uri, {}, 3000).catch(() => {}))),
  run: args => new Promise(resolve => {
    const command = args[0], timeout = /^(daemon-reload|list-unit-files)$/.test(command) ? 12000 : 4500;
    cp.execFile('systemctl', args, { timeout }, (err, stdout, stderr) => {
      if (err) log('Feature controls:', command, String(stderr || err.message).trim().split('\n')[0]);
      resolve(err ? null : stdout.trim());
    });
  })
});
connections.start();
// On a new TV, once it has settled: the TV's own settings of the Dynamic Default.
// Its picture belongs to Home, not to the input that may be in front: it waits for Home.
if (firstLook?.waiting() && tvSettings) {
  const settle = () => {
    if (actualForeground !== SCARLET && actualForeground !== cfg.launcherId) return void setTimeout(settle, 30000).unref();
    firstLook.tv(tvSettings.write).catch(err => log('Dynamic Default:', err.message));
  };
  setTimeout(settle, 60000).unref();
}
bluetooth?.open(btOpen(), uptimeS() < 120);

/* ---------------------------------------------------------- Plex library (tv/plex.js) */
let plex = null;
const plexRouteFile = path.join(BASE, 'plex-lan-route');
const checkPlexRoute = require('./plex-route')(() => {
  try { return fs.readFileSync(plexRouteFile, 'utf8'); } catch (err) { if (err.code === 'ENOENT') return ''; throw err; }
}, args => new Promise(resolve => {
  cp.execFile('ip', args, { timeout: 2500 }, (err, stdout) => resolve(err ? null : stdout));
}), log, () => plex && plex._state().server && plex._state().server.lan, (host, device) => new Promise(resolve => {
  cp.execFile('/usr/bin/arping', ['-f', '-c', '2', '-w', '2', '-I', device, host], { timeout: 4000 }, err => resolve(!err));
}));
if (fs.existsSync(plexRouteFile)) {
  checkPlexRoute();
  setInterval(checkPlexRoute, 30000);
}
try { plex = require('./plex')({ base: BASE, log: log, checkRoute: checkPlexRoute }); }
catch (e) { log('plex module failed to start:', e && e.message); }

/* ---------------------------------------------------------- Aurora in LG Home's place (tv/home.js) */
let home = null, liveTvBlocked = false, liveTvCheck = null;
function enforceLiveTv() {
  if (liveTvCheck || !home) return;
  liveTvCheck = home.blockLiveTv(liveTvDisabled).then(result => {
    if (liveTvBlocked !== !!result.blocked) log('Live TV', result.blocked ? 'blocked by SAM' : 'released');
    liveTvBlocked = !!result.blocked;
    if (!result.ok && !result.deferred) log('Live TV SAM policy could not be applied');
    if (!liveTvDisabled || liveTvBlocked) {
      return require('./broadcast')({ base: BASE }).apply(liveTvBlocked).then(blocked => {
        if (blocked) log('Live TV: legacy DVB starts blocked');
      });
    }
  }).catch(err => log('Live TV:', err.message)).finally(() => { liveTvCheck = null; });
}
try {
  home = require('./home')({ stageDir: path.join(BASE, 'home-app'), log: log, luna: luna, run: function (cmd, args) {
    return new Promise(function (resolve) { cp.execFile(cmd, args, { timeout: 8000 }, function (err, out) { resolve({ err: err, stdout: String(out || '') }); }); });
  } });
  if (independentHome) {
    home.blockStock().then(function (r) {
      stockHomeBlocked = !!r.ok;
      log('LG Home:', JSON.stringify(r));
    }).catch(function (e) { log('could not block LG Home:', e.message); });
  } else if (cfg.homeTakeover) {
    setTimeout(function () {
      home.take().then(function (r) {
        homeTaken = !!r.ok;
        log('home takeover:', JSON.stringify(r));
      }).catch(function (e) { log('home takeover failed:', e && e.message); });
    }, 1500);
  } else {
    home.release().then(function (r) { if (r.wasTaken) log('home takeover off: LG Home is back', JSON.stringify(r)); }).catch(function () {});
  }
  if (independentHome || (cfg.homeTakeover && !cfg.launchLauncherOnBoot)) home.preferRecentInput(liveTvDisabled).then(function (r) {
    if (r.changed || !r.ok) log('boot screen:', JSON.stringify(r));
  }).catch(function (e) { log('could not set boot screen:', e.message); });
} catch (e) { log('home module failed to start:', e && e.message); }
setTimeout(enforceLiveTv, 2000);
setInterval(function () {
  if (liveTvDisabled && !liveTvBlocked && tvPower === 'Active') enforceLiveTv();
}, 30000);

/* ---------------------------------------------------------- commands */
async function connectionPage(id) {
  if (connections.cachedStatus()?.[id]?.enabled !== true) return { id };
  if (id === 'airplay') {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'network', keys: ['deviceName'] }, 3000);
    return { id, name: String(r.settings?.deviceName || '').slice(0, 60) };
  }
  if (id === 'chromecast') {
    const text = await fetch('http://127.0.0.1:8008/setup/eureka_info?params=name', { signal: AbortSignal.timeout(2500) }).then(r => r.json()).catch(() => ({}));
    return { id, name: String(text.name || '').slice(0, 60) };
  }
  if (id === 'miracast') {
    const r = await luna('luna://com.webos.service.miracast/getConnectedDeviceInfo', {}, 3000);
    return { id, connected: r.returnValue === true ? String(r.deviceName || r.deviceInfo?.deviceName || r.device?.name || '').slice(0, 60) : '' };
  }
  if (id === 'discovery') return { id, devices: await require('./connectivity').nearby({ own: [networkAddress, '127.0.0.1'] }) };
  return { id };
}
const COMMANDS = {
  'bright-up': function () { return queueBright(async function () { return setBacklight(await getBacklight() + cfg.brightnessStep); }); },
  'bright-down': function () { return queueBright(async function () { return setBacklight(await getBacklight() - cfg.brightnessStep); }); },
  'bright-zero': function () {
    return queueBright(async function () {
      const cur = await getBacklight();
      if (cur === 0 && brightBeforeZero !== null) { const v = brightBeforeZero; brightBeforeZero = null; return setBacklight(v); }
      brightBeforeZero = cur;
      return setBacklight(0);
    });
  },
  // Disney+ button
  'screen-off': screenOff,
  // LG Channels button: Eco, pressed again Cinema
  'eco': toggleEco,
  'game': toggleGame,
  'soundbar': toggleSoundbar,
  'dashboard': async function () {
    if ((await getGameOptimizer()).value === 'on') {
      // Inject the native Settings key without running Aurora's physical-button hook again.
      const r = await luna('luna://com.webos.service.networkinput/sendSpecialKey', { key: 'MENU' }, 2000);
      if (r.returnValue) return r;
    }
    return launch('com.webos.app.gameoptimizer');
  },
  // Movies button: start the fireworks, or close them if they are on screen
  'screensaver': toggleScreensaver,
  'screensaver-start': startScreensaver,
  'launcher': openHome,
  'recents': function () { return openRecents(false); },
  'inputs': async function () {
    if (await scarletPress('inputs') || await routePanel('inputs')) return { returnValue: true };
    if (!overlayVisible || isLauncher(fgApp)) readInputStatus(0).catch(function () {});
    if (isLauncher(fgApp)) return launch(launcherId(), { inputs: true });
    if (screenGlassOn() && !overlayVisible && !await prepareGlass('inputs')) return { returnValue: true };
    return launch(CC_APP, { inputs: true });
  },
  // Settings button (139): Aurora's control center from anywhere (over HDMI or an app too); BACK goes back there
  // Over another app or input: the overlay app com.aurora.cc (only the control center, the app below stays on screen and
  // keeps playing). In Aurora itself: Aurora's own control center. Pressing again closes it. If the overlay cannot open,
  // the launcher shows it instead, and BACK goes back to the app.
  'control-center': async function () {
    if (await scarletPress('quick') || await routePanel('quick')) return { returnValue: true };
    if (isLauncher(fgApp)) return launch(launcherId(), { controlCenter: true });
    // The overlay can leave HDMI as the foreground app even during a second press.
    // Closing must reach webOS immediately. Opening waits for the screen picture (about 0.25 s on the C4) when Screen glass
    // is on (2.6.5), so the picture is the screen without the drawer on it.
    let snapshot;
    if (screenGlassOn() && !overlayVisible && fgApp !== CC_APP && actualForeground !== CC_APP) {
      // Overlap picture service reads with capture. Only the opening request can use this result, once.
      snapshot = { at: performance.now(), result: getPicture().catch(() => null) };
      snapshot.result.then(value => { snapshot.ready = value; });
      if (!await prepareGlass('control-center')) return { returnValue: true };
    }
    const opening = launch(CC_APP, { controlCenter: true });
    if (snapshot) snapshot.stamp = overlayStamp;
    openingPicture = snapshot;
    const r = await opening;
    if (r.returnValue !== false) return r;
    log('control center overlay did not open:', r.errorText, '- using the launcher');
    return launch(launcherId(), { controlCenter: true, returnTo: fgApp === cfg.nativeScreensaverId ? '' : fgApp });
  },
  // The ••• button right of 0: the TV's settings in Scarlet's own look, over whatever is on screen; LG's app without Scarlet.
  'tv-settings': async function () {
    if (settings.nativeTvSettings === false) return launch('com.palm.app.settings');
    if (await scarletPress('tvsettings') || await routePanel('tvsettings')) return { returnValue: true };
    return launch('com.palm.app.settings');
  },
  // The launcher reports key presses, in case no other activity signal sees them
  'activity': function () { noteActivity(); return { ok: true }; },
  'media-active': function () {
    if (catalogInFront()) noteActivity(false);
    return { ok: true };
  },
  'ui-light': function () { return stepUiLight(); },
  // The hook's command for BACK (tvctl.sh back): only says aurorad is alive; the press and release come from the hook log
  'back': function () { return { ok: true, taken: backTaken() }; },
  'wallpaper-next': function () { return wallpapers.pick({ direction: 1 }); }
};
// The coloured buttons in the players (tv/player-keys.js). Without the file tvctl.sh sends the button itself.
try {
  const send = key => luna('luna://com.webos.service.networkinput/sendSpecialKey', { key }, 2000);
  const press = require('./player-keys')({ log, front: () => actualForeground, send, scarlet: scarletPress });
  for (const name of ['bar', 'subs', 'list', 'settings']) COMMANDS['player-' + name] = () => press(name);
} catch (err) { log('player keys:', err.message); }

/* Glass for the input picker over other apps and HDMI. The
   screen is captured just before it opens (480x270 JPEG) and the overlay blurs that picture into
   its glass, as the launcher does with the wallpaper. The picture stays in /tmp and is served only to the local pages,
   for a few seconds. A protected app can capture as black; the overlay then keeps its graphite glass. */
const GLASS_SHOT = '/tmp/aurora-glass-shot.jpg';
// Screen glass (2.6.5, Launcher settings → Appearance): Off, or how much of the blurred screen shows through Quick Settings and
// the input picker over other apps and HDMI (30 % is the picker's look before 2.6.5). Off: no capture at all.
const screenGlassOn = () => !['midnight', 'black'].includes(settings.overallTheme === 'mylook' ? mylookTheme?.appearance?.overallTheme : settings.overallTheme) && (settings.screenGlass || '30') !== '0';
let glassShotAt = 0, overlayStamp = 0, overlayVisible = false, openingPicture;
async function drawerPicture(stamp) {
  const entry = openingPicture;
  if (entry && entry.stamp === stamp) {
    openingPicture = null;
    if (performance.now() - entry.at < 1400) return await entry.result || getPicture();
  }
  return getPicture();
}
// A capture takes about 0.25 s on the C4 whatever its size (2026-12-17). The overlay opens once it is done: run at the
// same time, the capture took the GPU away from the overlay's first frames (Quick Settings fell to 25-30 fps). With
// Screen glass off nothing is captured and Quick Settings opens at once. /glass-shot.jpg waits for a capture still running.
let glassCapture = null;
// Two presses during the same capture cancel out. Switching buttons keeps only the last request.
let pendingGlass;
async function prepareGlass(button) {
  if (pendingGlass?.button === button) {
    pendingGlass = null;
    return false;
  }
  const request = pendingGlass = { button };
  await captureGlass();
  if (pendingGlass !== request) return false;
  pendingGlass = null;
  return true;
}
function captureGlass(method = 'DISPLAY') {
  if (glassCapture) return glassCapture;
  glassShotAt = 0;
  const started = performance.now();
  const run = glassCapture = luna('luna://com.webos.service.capture/executeOneShot',
    { path: GLASS_SHOT, method, width: 480, height: 270, format: 'JPEG' }, 900).then(r => {
    if (r && r.returnValue === true && glassCapture === run) glassShotAt = Date.now();
    log('glass capture', method, Math.round(performance.now() - started) + 'ms', r && r.returnValue === true ? 'ok' : 'failed');
  }, () => {}).finally(() => { if (glassCapture === run) glassCapture = null; });
  return run;
}

/* ---------------------------------------------------------- http */
const ICON_ROOTS = ['/usr/palm/', '/media/cryptofs/', '/media/developer/', '/mnt/otycabi/', '/mnt/otncabi/', '/media/system/',
  path.join(BASE, 'logos') + '/'];
const MIME = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.webp': 'image/webp', '.svg': 'image/svg+xml' };

function sendHeaders(res, code, type, noStore) {
  res.writeHead(code, {
    'Content-Type': type || 'application/json',
    'Access-Control-Allow-Origin': '*',
    'Access-Control-Allow-Headers': 'Content-Type',
    'Cache-Control': !noStore && type && type.indexOf('image') === 0 ? 'max-age=86400' : 'no-store'
  });
}
function send(res, code, body, type) {
  if (res.destroyed || res.writableEnded) return;
  sendHeaders(res, code, type);
  res.end(typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body));
}
// The daemon runs as root: refuse requests made by ordinary web pages (the launcher is a local app, tvctl.sh sends no Origin)
function fromWebsite(req) {
  const h = req.headers, origin = h.origin || '', local = /^https?:\/\/(127\.0\.0\.1|localhost)(:\d+)?$/;
  if (/^https?:/i.test(origin)) return !local.test(origin);
  return h['sec-fetch-site'] === 'cross-site' && /^https?:/i.test(h.referer || '');
}
/* Scarlet draws its pages itself: its requests come from this TV and carry none of the headers every web page sends with a POST.
   They count while Scarlet or its panel is what the viewer sees. */
const fromScarlet = req => !!req && !req.headers.origin && !req.headers.referer && !Object.keys(req.headers).some(h => h.startsWith('sec-fetch-')) &&
  (actualForeground === SCARLET || !!nativePanel?.active());
function authorizedApp(body, req) {
  if (body && fromScarlet(req)) return true;
  const given = body && body.localKey;
  if (typeof given !== 'string' || !/^[a-f0-9]{64}$/.test(given)) return false;
  try {
    const key = fs.readFileSync(path.join(BASE, 'app-local-key'), 'utf8').trim();
    return /^[a-f0-9]{64}$/.test(key) && crypto.timingSafeEqual(Buffer.from(given, 'hex'), Buffer.from(key, 'hex'));
  } catch (_) { return false; }
}
let tvIndex;
function searchCache() {
  if(tvIndex===undefined){
    try { tvIndex=require('./catalog-list').titleIndex(BASE); }
    catch (_) { tvIndex=null; log('TV search cache unavailable'); }
  }
  return tvIndex;
}
function readBody(req) {
  return new Promise(function (resolve) {
    let length = 0;
    const chunks = [];
    req.on('data', function (chunk) {
      length += chunk.length;
      if (length > 1e6) { resolve(null); req.destroy(); }
      else chunks.push(chunk);
    });
    req.on('end', function () {
      try { resolve(JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}')); }
      catch (e) { resolve(null); }
    });
    req.on('aborted', () => resolve(null));
    req.on('error', () => resolve(null));
  });
}
function sendFile(res, file) {
  const stream = fs.createReadStream(file);
  res.once('close', () => stream.destroy());
  stream.once('open', () => {
    if (res.destroyed) return stream.destroy();
    sendHeaders(res, 200, MIME[path.extname(file).toLowerCase()] || 'application/octet-stream', file === GLASS_SHOT);
    stream.pipe(res);
  });
  stream.once('error', () => {
    if (res.headersSent) res.destroy();
    else send(res, 404, { error: 'not found' });
  });
}

function connectionStatus(w, radio) {
  const wifi = w && w.wifi ? { on: w.wifi.state === 'connected', ssid: (w.wifi.ssid || '') } : { on: false, ssid: '' };
  wifi.enabled = wifi.on || !(radio && radio.returnValue !== false && radio.status === 'serviceDisabled');
  const wired = !!(w && w.wired && w.wired.state === 'connected');
  return { wifi, wired, screensaverSeconds: idleSecs(), sleep: sleepInfo(),
    weather: validWeather(settings.weather) || cfg.weather };
}

const server = http.createServer(async function (req, res) {
  // The stream relay answers the player page's media requests (a website origin, with its own per-start token).
  if (streamRelay && String(req.url).startsWith('/relay/')) {
    try { if (streamRelay.handle(req, res, new URL(req.url, 'http://localhost'), log)) return; } catch (err) { return send(res, 400, { error: 'bad request' }); }
  }
  if (fromWebsite(req)) return send(res, 403, { error: 'forbidden' });
  if (req.method === 'OPTIONS') return send(res, 204, '');
  try {
    const u = new URL(req.url, 'http://localhost');
    if (u.pathname === '/catalog-index/tv') {
      if(!searchCache())return send(res,503,{error:'Search cache unavailable'});
      if (req.method === 'GET') return send(res,200,{items:await tvIndex.read()});
      if (req.method !== 'POST') return send(res,405,{error:'Unsupported method'});
      const seed=await readBody(req);
      if (!Array.isArray(seed) || seed.length>100) return send(res,400,{error:'Invalid title batch'});
      await tvIndex.remember(seed,true);
      return send(res,200,{ok:true});
    }
    if (u.pathname === '/catalog-list/tv' || u.pathname === '/catalog-list/anime') {
      const kind=u.pathname.split('/').pop();
      if(req.method!=='POST' && req.method!=='GET')return send(res,405,{error:'Unsupported method'});
      try{
        const body=req.method==='POST'?await readBody(req):undefined;
        const state=require('./catalog-list').update(BASE,kind,body,settings.scarletHome===true);
        if(u.searchParams.get('changes')==='1'){
          const {revision,ready,edits}=state;
          return send(res,200,{revision,ready,edits,shelvesReady:Array.isArray(state.recent)});
        }
        return send(res,200,state);
      }catch(err){return send(res,409,{error:err.message})}
    }
    // Home gets one consistent app list and dock. The overlay only needs the apps.
    if (u.pathname === '/apps') {
      if (u.searchParams.get('home') === '1') {
        const [apps, dock] = await Promise.all([listApps(), getDock()]);
        return send(res, 200, { apps, dock });
      }
      return send(res, 200, { apps: await listApps() });
    }
    if (u.pathname === '/apps/uninstall' && req.method === 'POST') {
      const body = await readBody(req);
      if (!authorizedApp(body, req)) return send(res, 403, { error: 'Launcher authorization required' });
      if (typeof body.id !== 'string' || !/^[\w.-]{1,180}$/.test(body.id)) return send(res, 400, { error: 'Invalid app ID' });
      const result = await uninstallApp(body.id);
      return send(res, result[0], result[1]);
    }
    if (u.pathname === '/dock' && req.method === 'GET') return send(res, 200, { dock: await getDock() });
    if (u.pathname === '/dock' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || !Array.isArray(b.dock)) return send(res, 400, { error: 'expected {dock:[ids]}' });
      writeJSON(DOCK_FILE, b.dock.filter(function (x) { return typeof x === 'string'; }));
      return send(res, 200, { ok: true });
    }
    if (req.method === 'POST' && (u.pathname === '/catalog/tv' || u.pathname === '/catalog/anime')) {
      const query = await readBody(req);
      if (!query || typeof query.kind !== 'string') return send(res, 400, { error: 'Missing catalog request' });
      try {
        if(query.kind==='wheel'&&u.pathname==='/catalog/anime'){
          const result=await require('./anime-wheel').wheel(query,catalogInFront);
          return send(res,200,{result});
        }
        const result = await require('./catalog-worker').read(u.pathname.slice(9), query);
        if (u.pathname === '/catalog/tv' && ['home','shows','movies','provider','anime'].includes(query.kind)) searchCache()?.page(result).catch(()=>{});
        // Progressive streams for Aurora's own player go through the relay (see tv/stream-relay.js).
        if (query.kind === 'play' && streamRelay && Array.isArray(result?.sources)) {
          if (Array.isArray(result.tracks) && streamRelay.captionAddress) {
            for (const t of result.tracks) t.caption = streamRelay.captionAddress(t.url);
          }
          for (const s of result.sources) if (/^https:\/\//.test(s.url) && (s.kind === 'mp4' || (!s.kind && !/\.(m3u8|mpd)(\?|#|$)/i.test(s.url)))) s.relay = streamRelay.address(cfg.port, s.url);
        }
        return send(res, 200, { result });
      } catch (err) { return send(res, 200, { error: err.message }); }
    }
    // The hosted TV player's last episode and position, for the TV catalog's episode list and Continue watching (2.6.3).
    if (u.pathname === '/tvplayer/last' && req.method === 'GET') {
      const fresh = tvPlayback && Date.now() - tvPlayback.at < 12 * 3600e3 ? tvPlayback : null;
      return send(res, 200, { last: fresh });
    }
    if (u.pathname === '/launch' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || !b.id) return send(res, 400, { error: 'expected {id}' });
      noteActivity();
      if (b.id === TV_PLAYER) {
        const title = b.params?.path;
        if (typeof title !== 'string' || !/^\/(?:movie\/[1-9]\d{0,9}|tv\/[1-9]\d{0,9}\?s=\d{1,4}&e=[1-9]\d{0,5})$/.test(title))
          return send(res, 400, { error: 'Invalid title' });
        const from = await readForeground();
        if (!isLauncher(from) && from !== PLAYER && from !== SCARLET) return send(res, 409, { error: 'Catalog is no longer active' });
        // A suspended hosted page cannot process fresh local launch parameters.
        // Close just that window on a new selection. Keep its webOS storage intact.
        if ((await runningApps()).includes(TV_PLAYER)) {
          tvGuard.stop();
          await closeApp(TV_PLAYER, 'new TV title');
          await new Promise(resolve => setTimeout(resolve, 500));
          if (await readForeground() !== from) return send(res, 409, { error: 'Catalog is no longer active' });
        }
        tvOrigin = isLauncher(from) ? from : SCARLET;
        noteTvPlayback({ path: title, time: 0 });
        return send(res, 200, await launch(TV_PLAYER, { path: title }));
      }
      if (typeof b.id === 'string' && b.id.startsWith('menu:')) return send(res, 200, await openScarletPage(b.id.slice(5)));
      if (b.id === PLAYER) {
        const p = b.params || {};
        if (!['tv', 'anime'].includes(p.catalog)) return send(res, 400, { error: 'Invalid title' });
        places.onPlay(p.catalog);
      }
      // Scarlet's web player ends by itself too (an episode that is not available): never over what the viewer opened meanwhile.
      if (b.id === SCARLET && b.leaving === true && leftFor(await readForeground() ?? actualForeground)) return send(res, 200, { returnValue: false, errorText: 'The player is no longer in front' });
      if (b.id === PC_PLAYER) {
        keepPcPlayer();
        if (b.returnToPc === true) return send(res, 200, await launchPcTitle(b.params));
        pcReturn = null;
      }
      if (b.id === BROWSER && /^https:\/\/watched\.cx\//.test(b.params?.target || '')) return send(res, 200, await openSiteTrip(b.params));
      // LG's AirPlay page opens through its service only.
      if (b.id === 'airplay') return send(res, 200, await luna('luna://airplay.service/showAirplayPage', {}, 5000));
      return send(res, 200, await launch(b.id, b.params));
    }
    if (u.pathname === '/icon') {
      const p = path.normalize(u.searchParams.get('p') || '');
      if (!ICON_ROOTS.some(function (r) { return p.indexOf(r) === 0; }) || !MIME[path.extname(p).toLowerCase()])
        return send(res, 403, { error: 'forbidden' });
      // This service is root: a link with a picture's name in an app's folder must not hand out plex.json or any other file.
      const real = await fs.promises.realpath(p).catch(() => '');
      if (!MIME[path.extname(real).toLowerCase()]) return send(res, 404, { error: 'not found' });
      return sendFile(res, real);
    }
    if (u.pathname === '/wallpaper' && req.method === 'POST') {
      const body = await readBody(req) || {};
      if (!body.id && body.random !== true && !body.next && ![-1, 1].includes(body.direction))
        return send(res, 400, { error: 'Expected wallpaper id, direction, or random' });
      const result = await wallpapers.pick(body);
      return send(res, result.ok ? 200 : 404, result);
    }
    if (u.pathname === '/wallpaper') return send(res, 200, wallpapers.current());
    if (u.pathname === '/wallpapers' && req.method === 'POST')
      return send(res, 200, await wallpapers.edit(await readBody(req) || {}));
    if (u.pathname === '/wallpapers') return send(res, 200, wallpapers.snapshot());
    if (u.pathname === '/update') {
      if (req.method === 'GET') return send(res, 200, updater.status());
      if (req.method !== 'POST') return send(res, 405, { error: 'Method not allowed' });
      const body = await readBody(req);
      if (!authorizedApp(body, req)) return send(res, 403, { error: 'Launcher authorization required' });
      try {
        if (body.action === 'check') return send(res, 200, await updater.check());
        // The releases are Aurora's: one of them would replace the service Scarlet needs. Scarlet comes from the PC.
        if (settings.scarletHome === true) return send(res, 409, { error: 'Scarlet is updated from the PC' });
        if (body.action === 'install') return send(res, 202, updater.start());
        return send(res, 400, { error: 'Unknown update action' });
      } catch (error) { return send(res, 502, { error: error.message }); }
    }
    if (u.pathname === '/picture' && req.method === 'GET') return send(res, 200, await drawerPicture(Number(u.searchParams.get('open'))));
    if (u.pathname === '/picture' && req.method === 'POST') {
      openingPicture = null;
      const b = await readBody(req) || {};
      // Chosen for another app or input than the one there now (scarletd/src/picture.rs): nothing is written.
      const gone = () => typeof b.front === 'string' && !!actualForeground && b.front !== actualForeground;
      if (gone()) return send(res, 409, { error: 'The picture changed meanwhile' });
      if (typeof b.pictureMode === 'string' && /^[a-zA-Z0-9]+$/.test(b.pictureMode)) {
        const changed = await setPictureMode(b.pictureMode, true);
        if (changed && changed.returnValue === false) return send(res, 409, { error: 'Picture mode is unavailable for this picture' });
      }
      if (typeof b.backlight === 'number') await queueBright(function () { return gone() ? null : setBacklight(b.backlight); });
      const picture = await getPicture();
      if (typeof b.presetId === 'string' && /^[a-zA-Z0-9_-]{1,64}$/.test(b.presetId) && picture.pictureMode === baseMode(b.pictureMode || '')) {
        chosenPreset = { id: b.presetId, mode: picture.pictureMode, range: picture.range };
        picture.presetId = b.presetId;
      }
      return send(res, 200, picture);
    }
    if (u.pathname === '/drawer' && req.method === 'GET') {
      // Send only data already available. Slow or unavailable services use their independent routes.
      const stamp = Number(u.searchParams.get('open'));
      const data = { settings: settingsResponse(), features: connections.cachedStatus() };
      if (lastConn?.wifi?.state === 'connected') data.status = connectionStatus(lastConn);
      if (u.searchParams.has('pixel')) data.pixel = pixelCleaning.status();
      if (openingPicture?.ready && openingPicture.stamp === stamp && performance.now() - openingPicture.at < 1400) {
        data.picture = openingPicture.ready;
        openingPicture = null;
      }
      return send(res, 200, data);
    }
    if (u.pathname === '/status') {
      // 2.6.5: the connection from the running subscription, and the radio only when Wi-Fi is not connected: opening
      // Quick Settings starts no luna-send processes for this in the usual case.
      const w = lastConn || await luna('luna://com.webos.service.connectionmanager/getStatus', {}, 3000);
      const radio = w && w.wifi && w.wifi.state === 'connected' ? null : await luna('luna://com.webos.service.wifi/getstatus', {}, 3000);
      return send(res, 200, connectionStatus(w, radio));
    }
    if (u.pathname === '/pixel-cleaning') {
      if (req.method === 'GET') return send(res, 200, pixelCleaning.status());
      if (req.method === 'POST') {
        const body = await readBody(req);
        if (!authorizedApp(body, req)) return send(res, 403, { error: 'Launcher authorization required' });
        if ((body.start === true) === (body.schedule === true))
          return send(res, 400, { error: 'Choose either now or later' });
        if (tvPower && tvPower !== 'Active') return send(res, 409, { error: 'The panel is not active' });
        const result = await (body.schedule === true ? pixelCleaning.schedule() : pixelCleaning.start());
        return send(res, result.ok ? 200 : 502, result);
      }
    }
    if (u.pathname === '/sleep' && req.method === 'POST') {
      const b = await readBody(req);
      if (b?.powerOff === true) {
        const r = await requestPowerOff('remoteKey');
        if (r.returnValue) setSleep(0);
        return send(res, r.returnValue ? 200 : 502, { ok: !!r.returnValue, ...sleepInfo() });
      }
      if (!b || typeof b.minutes !== 'number') return send(res, 400, { error: 'expected {minutes}' });
      return send(res, 200, setSleep(b.minutes));
    }
    if (u.pathname === '/sleep') return send(res, 200, sleepInfo());
    // The TV's own settings, drawn by the launchers (tv/tv-settings.js).
    if (u.pathname === '/tv-settings') {
      if (!tvSettings) return send(res, 503, { error: 'TV settings unavailable' });
      // The picture mode between two inputs is changed here as well (steady-picture.js): it counts, or Undo would not be offered for it.
      if (req.method === 'GET') {
        const page = await tvSettings.read(u.searchParams.get('page') || '');
        return send(res, 200, state.momentPictureWas ? { ...page, changed: (page.changed || 0) + 1 } : page);
      }
      if (req.method === 'POST') {
        const b = await readBody(req) || {};
        try {
          if (b.undo !== true && typeof b.at?.front === 'string' && !!actualForeground && b.at.front !== actualForeground) return send(res, 409, { error: 'The picture changed meanwhile' });
          if (b.undo !== true) return send(res, 200, await tvSettings.write(b.id, b.value));
          const moment = !!state.momentPictureWas && await steadyPicture?.restore(state.momentPictureWas) === true;
          if (moment) { delete state.momentPictureWas; state.momentPictureOff = true; saveState(); }
          const r = await tvSettings.undo();
          return send(res, 200, moment ? { ...r, done: r.done + 1 } : r);
        }
        catch (err) { return send(res, 409, { error: err.message }); }
      }
    }
    // Bluetooth devices (tv/bluetooth.js): the list, a search, and one device connected or disconnected.
    if (u.pathname === '/bluetooth') {
      if (!bluetooth) return send(res, 503, { error: 'Bluetooth unavailable' });
      const b = req.method === 'POST' ? await readBody(req) || {} : {};
      try {
        return send(res, 200, b.address ? await bluetooth.toggle(String(b.address)) : typeof b.search === 'boolean' ? await bluetooth.search(b.search) : await bluetooth.status());
      } catch (err) { return send(res, 409, { error: err.message }); }
    }
    if (u.pathname === '/connection-features') {
      if (req.method === 'GET') return send(res, 200, await connections.status());
      if (req.method === 'POST') {
        const b = await readBody(req);
        if (!b || !connections.supports(b.id) || typeof b.enabled !== 'boolean')
          return send(res, 400, { error: 'Expected a feature and an enabled value' });
        return send(res, 200, await connections.set(b.id, b.enabled));
      }
    }
    // What a phone or PC has to look for, what is connected, and what is on the network.
    if (u.pathname === '/connections') return send(res, 200, await connectionPage(u.searchParams.get('id')));
    if (u.pathname === '/inputs' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || !INPUT_ID.test(b.id || '')) return send(res, 400, { error: 'expected {id, kind?, hidden?}' });
      saveInput(b);
      return send(res, 200, await listInputs());
    }
    if (u.pathname === '/inputs') return send(res, 200, await listInputs());
    if (u.pathname === '/settings' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || typeof b !== 'object') return send(res, 400, { error: 'expected an object' });
      if (b.overallTheme === 'mylook' || 'mylookSource' in b) {
        if (!mylookTheme) return send(res, 404, { error: 'The Default theme is not saved on this TV' });
        if ('mylookSource' in b && !['aurora', 'glass', 'midnight'].includes(b.mylookSource))
          return send(res, 400, { error: 'Choose Aurora or Liquid Glass as the source' });
        // Scarlet's "Restore the default look" names everything it changes: nothing else saved with the theme comes back then.
        const saved = b.snapshot !== false, id = mylookTheme.wallpaper.id;
        if (saved && wallpapers.current().id !== id && !(await wallpapers.pick({ id })).ok)
          return send(res, 404, { error: "The Default theme's wallpaper is missing" });
        if (b.mylookSource && b.mylookSource !== mylookTheme.appearance.overallTheme) {
          const appearance = { ...mylookTheme.appearance, overallTheme: b.mylookSource };
          writeJSON(MYLOOK_FILE, { ...mylookTheme, appearance });
          mylookTheme.appearance = appearance;
        }
        // What was sent along with the theme counts too: Scarlet puts changes that follow each other quickly into one request.
        saveSettings({ ...(saved && mylookTheme.appearance), ...b, overallTheme: 'mylook' });
      } else if (b.overallTheme === 'dynamic' && firstLook) {
        // Choosing it brings its layouts and themes back, also after they were changed.
        saveSettings({ ...firstLook.look(settings), ...b });
      } else {
        saveSettings(b);
      }
      return send(res, 200, settingsResponse());
    }
    if (u.pathname === '/settings') {
      // This reply does not wait for app enumeration, inputs, network status or Plex.
      if (u.searchParams.get('home') === '1') {
        const [, mediaStatus] = await media('/media/status', {});
        return send(res, 200, { settings: settingsResponse(), recent: places.shown(recent), mediaStatus,
          weather: validWeather(settings.weather) || cfg.weather, wallpaper: wallpapers.current() });
      }
      return send(res, 200, settingsResponse());
    }
    // Recently opened: the × above an app stops it and takes it off the list (an HDMI input is only taken off the list)
    if (u.pathname === '/recent/close' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || typeof b.id !== 'string' || !/^(?:menu:)?[\w.-]+$/.test(b.id)) return send(res, 400, { error: 'expected {id}' });
      // Aurora's list names the player app, the entry is the submenu.
      if (b.id !== SCARLET) b.id = places.recentId(b.id);
      removeRecent(places.names(b.id));
      if (b.id.startsWith('menu:')) {
        const running = await runningApps();
        await Promise.all(places.apps(b.id).filter(id => running.includes(id) && id !== actualForeground).map(id => stopRecentApp(id)));
        return send(res, 200, { ok: true, stopped: true, recent: places.shown(recent) });
      }
      let r = { returnValue: true, skipped: true };
      if (!isLauncher(b.id) && b.id !== cfg.launcherId && b.id !== HOME_ID && !INPUT_ID.test(b.id)) {
        r = await stopRecentApp(b.id);
      }
      log('recent: closed', b.id, r.skipped ? '(list only)' : r.returnValue ? '' : 'could not stop it: ' + r.errorText);
      return send(res, 200, { ok: true, stopped: !r.skipped && !!r.returnValue, recent: places.shown(recent) });
    }
    if (u.pathname === '/recent/close-all' && req.method === 'POST')
      return send(res, 200, await closeAllRecent());
    if (u.pathname === '/recent') return send(res, 200, { recent: places.shown(recent) });
    if (u.pathname === '/volume' && req.method === 'POST') {
      const b = await readBody(req) || {};
      if (typeof b.volume !== 'number') return send(res, 400, { error: 'expected {volume}' });
      return send(res, 200, await setVolume(b.volume));
    }
    if (u.pathname === '/volume') return send(res, 200, await getVolume());
    if (u.pathname === '/wifi') return send(res, 200, { networks: await listNetworks() });
    if (u.pathname === '/wifi/state') return send(res, 200, Object.assign(await wifiState(), { switching: !!wifiBusy }));
    if (u.pathname === '/wifi/power' && req.method === 'POST') {
      const b = await readBody(req) || {};
      if (!authorizedApp(b, req)) return send(res, 403, { error: 'Launcher authorization required' });
      if (typeof b.on !== 'boolean') return send(res, 400, { error: 'expected {on}' });
      if (wifiBusy) return send(res, 409, { error: 'Wi-Fi is already switching' });
      if (!b.on) wifiMark(false);
      try { wifiBusy = setWifi(b.on); return send(res, 200, await wifiBusy); }
      finally { wifiBusy = null; }
    }
    if (u.pathname.indexOf('/media/') === 0) {
      const out = await media(u.pathname, Object.fromEntries(u.searchParams));
      return send(res, out[0], out[1]);
    }
    if (u.pathname === '/glass-shot.jpg') {
      if (!screenGlassOn()) return send(res, 404, { error: 'Screen glass off' });
      if (overlayStamp && Number(u.searchParams.get('t')) === overlayStamp) overlayVisible = true;
      if (glassCapture) await Promise.race([glassCapture, new Promise(r => setTimeout(r, 1200))]);   // still encoding (2.6.5)
      return glassShotAt && Date.now() - glassShotAt < 8000 ? sendFile(res, GLASS_SHOT) : send(res, 404, { error: 'no picture' });
    }
    if (u.pathname === '/wallpaper.jpg') {
      const file = wallpapers.file(u.searchParams.get('id'));
      if (!file) return send(res, 404, { error: 'Wallpaper not found' });
      const screen = u.searchParams.get('full') === '1' ? '' : screenCopy(file);
      return sendFile(res, screen && fs.existsSync(screen) ? screen : file);
    }
    // The app window reports when its own fireworks open and close.
    if (u.pathname === '/screensaver' && req.method === 'POST') {
      const b = await readBody(req) || {};
      const app = b.native && fwApp === SCARLET ? SCARLET : b.overlay ? CC_APP : (isLauncher(fgApp) ? fgApp : launcherId());
      if (b.showing && !fwApp && !b.overlay && actualForeground === app && /^local-[\da-z-]+$/.test(b.token || '')) {
        fwApp = app; fwToken = b.token; fwShownAt = performance.now();
      }
      const matches = app === fwApp && fwToken && b.token === fwToken;
      let accepted = false;
      if (matches) {
        const onOrigin = (app !== SCARLET || (actualForeground === SCARLET && !overlayVisible)) && (!fwGuard || (userActivity === fwGuard.activity && fgApp === fwGuard.previous &&
          (actualForeground === fwGuard.previous || actualForeground === fwApp)));
        accepted = !!b.showing && onOrigin;
        if (accepted) fwConfirmed = true;
        else { clearFireworks(); resetIdle(); }
      }
      return send(res, 200, { ok: true, showing: !!fwApp, accepted });
    }
    // "Restart the TV" in launcher settings: a full restart (everything closes, the TV starts again); nothing is deleted.
    // Answered first, then the restart 1.5 s later (LG's tvpower reboot; the system's reboot if that is refused).
    /* "Turn off the TV" in launcher settings (next to Restart, 2.5.3): every app that is open is closed first (the browser,
       the PC player, LG's preloaded apps, the apps in Recently opened), so nothing is left running in standby, then the TV
       turns off. Answered first, the work follows 1.5 s later. */
    if (u.pathname === '/power-off' && req.method === 'POST') {
      log('turn off requested from the launcher');
      setTimeout(async function () {
        try {
          // the apps a viewer opens (the app list) and the heavy ones LG preloads; not Aurora, the inputs or LG's system parts
          const [running, apps] = await Promise.all([runningApps(), listApps()]);
          const closable = new Set(apps.map(app => app.id).concat(HEAVY_BACKGROUND));
          for (const id of running.filter(id => closable.has(id) && !isLauncher(id) && id !== HOME_ID && id !== CC_APP &&
            !INPUT_ID.test(id))) await closeApp(id, 'turning the TV off');
          removeRecent(recent.slice());
        } catch (e) { log('turn off: closing apps:', e.message); }
        const r = await requestPowerOff('remoteKey');
        if (!r.returnValue) return log('turn off refused:', r.errorText || '?');
        setSleep(0);   // a timer that goes on would turn the TV off once more after it is on again
      }, 1500);
      return send(res, 200, { ok: true });
    }
    if (u.pathname === '/reboot' && req.method === 'POST') {
      log('restart requested from the launcher');
      setTimeout(async function () {
        const r = await luna('luna://com.webos.service.tvpower/power/reboot', { reason: 'remoteKey' }, 8000);
        if (r.returnValue === false) { log('tvpower reboot refused:', r.errorText, '- using reboot'); cp.execFile('/usr/sbin/reboot', [], function () {}); }
      }, 1500);
      return send(res, 200, { ok: true });
    }
    // The launcher's own report for the crash audit: each start of its page (a fresh start after the TV or WebAppMgr
    // ended it shows here) and script errors, with the memory the TV had left at that moment.
    if (u.pathname === '/launcher-event' && req.method === 'POST') {
      const b = await readBody(req) || {};
      const clean = value => String(value == null ? '' : value).replace(/[\r\n\t]+/g, ' ').slice(0, 300);
      if (launcherEvents++ < 200) log('launcher', clean(b.event), clean(b.detail), '| MemAvailable', memAvailableMB() + ' MB' +
        (b.event === 'start' ? ' | up ' + uptimeS() + ' s' : ''));
      return send(res, 200, { ok: true });
    }
    // Launcher settings > Remote buttons (2.5.3, tv/remote.js): Aurora's button preset, all or one button at a time.
    if (u.pathname === '/remote' && req.method === 'GET') {
      if (!remoteButtons) return send(res, 503, { error: 'Remote buttons are unavailable' });
      return send(res, 200, remoteButtons.status());
    }
    if (u.pathname === '/remote' && req.method === 'POST') {
      const b = await readBody(req) || {};
      if (!remoteButtons) return send(res, 503, { error: 'Remote buttons are unavailable' });
      try {
        if (typeof b.all === 'boolean') return send(res, 200, remoteButtons.setAll(b.all));
        if (typeof b.code === 'string' && typeof b.on === 'boolean') return send(res, 200, remoteButtons.setOne(b.code, b.on));
        // one button to one action (2.5.4: the remote picture in Launcher settings > Remote buttons)
        if (typeof b.code === 'string' && typeof b.action === 'string') return send(res, 200, remoteButtons.map(b.code, b.action));
      } catch (e) { return send(res, 409, { error: e.message }); }
      return send(res, 400, { error: 'expected {all}, {code, on} or {code, action}' });
    }
    // Launcher settings > System > Send a report to GitHub (2.5.3, tv/report.js).
    if (u.pathname === '/report' && req.method === 'GET') return send(res, 200, reports ? reports.status() : { available: false });
    if (u.pathname === '/report' && req.method === 'POST') {
      const b = await readBody(req) || {};
      if (!reports) return send(res, 503, { error: 'Reports are unavailable' });
      try { return send(res, 200, await reports.send({ note: typeof b.note === 'string' ? b.note : '', kind: b.kind })); }
      catch (e) { log('report:', e.message); return send(res, 502, { error: e.message }); }
    }
    if (u.pathname.startsWith('/scarlet/caption/') && req.method==='GET' && !req.headers.origin && streamRelay?.caption) {
      return streamRelay.caption(u.pathname,res);
    }
    if (u.pathname === '/scarlet/panel/close' && req.method === 'POST' && !req.headers.origin) {
      return send(res,200,{retired:!!nativePanel?.retire(u.searchParams.get('session'))});
    }
    if (u.pathname === '/scarlet/panel' && req.method === 'GET' && !req.headers.origin) {
      if (!nativePanelOn() || !panelService()) return send(res,200,{key:'exit'});
      return nativePanel.poll(res,u.searchParams.get('session'),Number(u.searchParams.get('version')),u.searchParams.get('resident')==='1');
    }
    if (u.pathname === '/scarlet/home' && req.method === 'GET') {
      const kit = scarletKit(), installed = await scarletInstalled();
      // latest: the installed Scarlet is the one this Aurora came with; otherwise the next switch installs that one first.
      return send(res, 200, { scarletHome: settings.scarletHome === true, installed, kit: kit ? path.basename(kit) : '',
        latest: installed && !!kit && readJSON(SCARLET_MARK, {}).sha256 === kitDigest(kit) });
    }
    if (u.pathname === '/scarlet/home' && req.method === 'POST') {
      const b = await readBody(req);
      if (!b || typeof b.on !== 'boolean') return send(res, 400, { error: 'expected { on: true | false }' });
      const r = await swapHome(b.on);
      return send(res, r.ok ? 200 : 409, r);
    }
    // Scarlet went out of sight, and says which of its pages that was.
    if (u.pathname === '/scarlet/left' && req.method === 'GET' && !req.headers.origin) {
      scarletLeft(u.searchParams.get('page') || '');
      return send(res, 200, { ok: true });
    }
    if (u.pathname === '/scarlet/playing' && req.method === 'GET' && !req.headers.origin) {
      return send(res, 200, { active: scarletPlayback() });
    }
    if (u.pathname === '/scarlet/keys' && req.method === 'GET' && !req.headers.origin) {
      return waitForScarlet(res, u.searchParams.get('home') === '1', u.searchParams.get('saver'), u.searchParams.get('recents') === '1', u.searchParams.get('start') === '1', u.searchParams.get('page'));
    }
    if (u.pathname === '/home') return send(res, 200, {
      scarlet: true, primaryHomeId: primaryHomeId(),
      taken: homeTaken, enabled: independentHome || !!cfg.homeTakeover, launcherId: launcherId(),
      stockBlocked: stockHomeBlocked, liveTvBlocked
    });
    // Plex posters, fetched once (through the server, or the poster site) and kept on the TV
    if (u.pathname === '/plex/img') {
      if (!plex) return send(res, 503, { error: 'plex module not running' });
      let file;
      try { file = await plex.image(Object.fromEntries(u.searchParams)); }
      catch (e) { return send(res, e.status && e.status < 500 ? e.status : 502, { error: String(e.message) }); }
      return sendFile(res, file);
    }
    if (u.pathname.indexOf('/plex/') === 0) {
      if (!plex) return send(res, 503, { error: 'plex module not running' });
      const b = req.method === 'POST' ? (await readBody(req) || {}) : null;
      if ((u.pathname === '/plex/play' || u.pathname === '/plex/subtitle') && !authorizedApp(b)) {
        return send(res, 403, { error: 'Launcher authorization required' });
      }
      const out = await plex.handle(u.pathname.slice(6), Object.fromEntries(u.searchParams), b);
      return send(res, out[0], out[1]);
    }
    if (u.pathname === '/privacy' && req.method === 'GET') {
      if (!privacy) return send(res, 503, { error: 'privacy module not running' });
      return send(res, 200, await privacy.status());
    }
    if (u.pathname === '/privacy' && req.method === 'POST') {
      if (!privacy) return send(res, 503, { error: 'privacy module not running' });
      const b = await readBody(req);
      if (!b) return send(res, 400, { error: 'expected JSON' });
      log('privacy', b.action || '?');
      return send(res, 200, await privacy.act(b));
    }
    // the weather place chosen in the launcher's settings wins over config.json
    if (u.pathname === '/config') return send(res, 200, { weather: validWeather(settings.weather) || cfg.weather, idleSeconds: idleSecs() });
    const m = u.pathname.match(/^\/cmd\/([a-z-]+)$/);
    if (m) {
      const fn = COMMANDS[m[1]];
      if (!fn) return send(res, 404, { error: 'unknown command', commands: Object.keys(COMMANDS) });
      const quiet = ['activity', 'back', 'media-active'].includes(m[1]);   // a report, not a button's action (media-active: every 3 s)
      if (!quiet) log('cmd', m[1]);
      // Every remote button closes the fireworks, including those the hook keeps for itself (it delivers them only to us).
      // The button that just opened them is ignored for a moment, and the screensaver buttons decide for themselves.
      // Not BACK: the BACK sent on its release closes them in the launcher itself.
      if (fwApp && !quiet && m[1].indexOf('screensaver') !== 0 && m[1] !== 'recents' &&
          m[1] !== 'launcher' && performance.now() - fwShownAt > 800) {
        await stopScreensaver();
      }
      const result = (await fn()) || { ok: true };
      return send(res, m[1] === 'launcher' && result.returnValue !== true ? 503 : 200, result);
    }
    send(res, 404, { error: 'not found' });
  } catch (e) {
    log('http error', e && e.stack);
    send(res, 500, { error: String(e && e.message) });
  }
});
server.listen(cfg.port, '127.0.0.1', function () { log('listening on 127.0.0.1:' + cfg.port, 'evsize=' + EVSIZE); });

{
  const ensureSsh = require('./ssh')({ fs, log, run: (command, args) => new Promise((resolve, reject) => {
    cp.execFile(command, args, { timeout: 5000 }, error => error ? reject(error) : resolve());
  }) });
  const checkSsh = () => {
    if (tvPower === 'Active' || isPictureOff(tvPower) || /^screen saver$/i.test(tvPower)) return ensureSsh();
  };
  setInterval(checkSsh, 15000);
  // LAN presence (2.5.5, tv/ssh.js): every 15 s the TV pings its router and the computers that came over SSH, and announces its address.
  const lanTick = require('./ssh').lanPresence({ fs, log, peersFile: path.join(BASE, 'lan-peers.json'),
    // A film over Wi-Fi waits; an input does not need the network.
    playing: () => !mediaIdle.isInput(actualForeground) && (mediaRuns || performance.now() - playedAt < 8000),
    rejoin: async (how, iface) => {
      if (wifiBusy) return;                    // the viewer is switching it
      if (how === 'reattach') return new Promise((resolve, reject) => cp.execFile('/usr/sbin/wpa_cli', ['-i', iface, 'reattach'], { timeout: 4000 },
        (err, out) => err || !/^OK/m.test(String(out)) ? reject(err || new Error(String(out).trim())) : resolve()));
      return wifiRepair(wifiOffOn);
    }, run: (command, args) => new Promise((resolve, reject) => {
    cp.execFile(command, args, { timeout: 4000 }, error => error ? reject(error) : resolve());
  }) });
  if (state.wifiRejoin) {
    log('Wi-Fi was off for a new connection when the service ended');
    wifiRepair(wifiBackOn);
  }
  setInterval(() => {
    if (tvPower !== 'Active' && !isPictureOff(tvPower) && !/^screen saver$/i.test(tvPower)) return;
    checkWifiMark();
    lanTick(networkAddress).catch(err => log('LAN check:', err.message));
  }, 15000);
  const bootMarker = '/tmp/aurora-opened-on-boot';
  // Scarlet writes it with its first picture (scarlet/src/first.rs). /tmp is empty after every start of the TV.
  const scarletFirst = '/tmp/scarlet-first';
  const returningFromStandby = /^(active standby|standby|suspend(?:ed)?|power off)$/i;
  let wakeTimer, foregroundBeforeOff = '';
  let coldPending = process.argv.includes('--boot');
  async function openOnPower(reason, retries) {
    const retry = () => {
      if (retries > 0 && tvPower === 'Active') wakeTimer = setTimeout(() => {
        openOnPower(reason, retries - 1).catch(err => log('Home startup:', err.message));
      }, 900);
    };
    if (reason === 'boot' && fs.existsSync(bootMarker)) return;
    if (cfg.homeTakeover && !independentHome && !homeTaken && auroraThere()) return retry();
    const [power, foreground] = await Promise.all([luna(POWER_URI, {}, 3000), readForeground()]);
    if (tvPower !== 'Active') return;
    if (power.state !== 'Active' || foreground === null) return retry();
    if (isHome(foreground)) {
      // The TV opened it (first-app.js), not launchHome: a Scarlet that hangs is found all the same.
      if (reason === 'boot' && foreground === SCARLET && scarletSeen < 0) watchScarletStart();
      return;
    }
    // Home was the first picture, about 15 s before this service: what is in front now was chosen there.
    // Not when Scarlet has ended since: then nobody chose it.
    if (reason === 'boot' && fs.existsSync(scarletFirst)) {
      const running = await runningApps();
      // With an app in front the list is never empty: the busy TV did not answer.
      if (foreground && !running.length) return retry();
      if (running.includes(SCARLET)) {
        if (foreground) return;
        if (retries > 0) return retry();
      }
    }
    // Always start on Aurora (Launcher settings > System > Start on Aurora, on by default): see home.opensOnPower.
    if (!require('./home').opensOnPower({ foreground, beforeOff: foregroundBeforeOff, isLauncher,
      isInput: mediaIdle.isInput, startOnLauncher: settings.startOnLauncher })) return;
    if (reason === 'boot' && fs.existsSync(bootMarker)) return;
    const result = await launchHome();
    if (result.returnValue === true) {
      if (reason === 'boot') fs.closeSync(fs.openSync(bootMarker, 'a'));
      powerGuard = { until: performance.now() + 6000, activity: userActivity, tries: 2 };
      log('Aurora opened on ' + reason + ' over ' + (foreground || 'an empty screen') + ' | up ' + uptimeS() + ' s');
      confirmFront(userActivity, 4);
    } else retry();
  }
  /* At a cold start webOS can accept the launch and still keep the last input in front: on the C4 (2026-12-08) the log
     read "Aurora opened on boot over com.webos.app.hdmi3" and HDMI 3 stayed, so the foreground never changed and the
     power guard above had nothing to answer. Look again shortly after and open Aurora once more, unless a key was
     pressed in between (the viewer chose what is on screen). */
  function confirmFront(activity, left) {
    setTimeout(async () => {
      if (tvPower !== 'Active' || userActivity !== activity) return;
      const foreground = await readForeground().catch(() => null);
      if (foreground === null || isHome(foreground) || userActivity !== activity) return;
      if (!require('./home').opensOnPower({ foreground, beforeOff: foregroundBeforeOff, isLauncher,
        isInput: mediaIdle.isInput, startOnLauncher: settings.startOnLauncher })) return;
      log('Aurora is not in front after power-on (' + foreground + '): opening it again');
      const again = await launchHome().catch(err => ({ errorText: err.message }));
      if (again.returnValue === true) powerGuard = { until: performance.now() + 6000, activity, tries: 2 };
      if (left > 1) confirmFront(activity, left - 1);
    }, 2000);
  }
  /* Cold start (2.5.0). webOS puts the last input on screen about 13 s after a cold start, but Homebrew, and with it this
     daemon, only starts about 50 s in: on the C4 Aurora came to the front 62 s after power-on. The activity manager is
     up at about 38 s and restores persisted activities, so aurorad keeps one that launches Aurora at the next cold start:
     it fires while the boot is not finished (boot-done is set at about 67 s on the C4; a wake from standby keeps it set,
     so the activity does not fire then). A fired activity is gone; it is armed again once the TV has finished starting
     and every time the TV goes to standby. Activities are found by id (state.json): each luna-send is another creator.
     With Scarlet as Home (2026-12-23) webOS itself opens it as its first app, more than 20 s earlier (first-app.js). The
     activity is then not armed: it would bring Home back over what the viewer has opened by that time. */
  let arming = null;
  const firstApp = require('./first-app').create({ luna, log, kept: {
    get: () => typeof state.startInputWas === 'string' ? state.startInputWas : '',
    set: was => { if (was === (state.startInputWas || '')) return; if (was) state.startInputWas = was; else delete state.startInputWas; saveState(); } } });
  function armBootLaunch() {
    if (arming) return arming;
    arming = (async () => {
      const status = await luna('luna://com.webos.bootManager/getBootStatus', {}, 3000);
      // Created during a boot it would fire at once.
      if (!status || !status.signals || status.signals['boot-done'] !== true) return;
      if (Number.isSafeInteger(state.bootActivity)) {
        await luna('luna://com.webos.service.activitymanager/cancel', { activityId: state.bootActivity }, 3000);
        delete state.bootActivity; saveState();
      }
      /* 2.5.5: older boot activities that were never cancelled (one id is remembered; each luna-send is another creator,
         so "replace" did not catch them, and a cancel that timed out during a busy start still forgot the id) all fired
         at the cold start of 2026-12-12: five launches of Aurora at 36.5 s; six were found.
         Every activity with this name is cancelled before the new one is made. */
      const listed = await luna('luna://com.webos.service.activitymanager/list',
        { details: true, subscribers: false, current: false, internal: false }, 4000);
      const old = (Array.isArray(listed?.activities) ? listed.activities : [])
        .filter(a => a && a.name === 'com.aurora.launcher.boot' && Number.isSafeInteger(a.activityId));
      for (const a of old) await luna('luna://com.webos.service.activitymanager/cancel', { activityId: a.activityId }, 3000);
      if (old.length) log('cold start launch: ' + old.length + ' earlier boot ' + (old.length === 1 ? 'activity' : 'activities') + ' removed');
      const start = !!cfg.launchLauncherOnBoot && settings.startOnLauncher !== false;
      const scarlet = start && primaryHomeId() === SCARLET;
      const first = await firstApp.sync(scarlet);
      if (!start || (scarlet && first.on)) return;
      const created = await luna('luna://com.webos.service.activitymanager/create', { activity: {
        name: 'com.aurora.launcher.boot', description: 'Open the selected launcher at a cold start',
        type: { foreground: true, persist: true },
        trigger: { method: 'luna://com.webos.bootManager/getBootStatus', params: { subscribe: true },
          where: { prop: ['signals', 'boot-done'], op: '=', val: false } },
        callback: { method: 'luna://com.webos.applicationManager/launch',
          params: { id: primaryHomeId(), params: { home: true, coldStart: true }, keepAlive: true } }
      }, start: true, replace: true }, 4000);
      if (created && created.returnValue === true && Number.isSafeInteger(created.activityId)) {
        state.bootActivity = created.activityId; saveState();
      } else log('cold start launch not armed:', created && created.errorText);
    })().catch(err => log('cold start launch:', err.message)).then(() => { arming = null; });
    return arming;
  }
  refreshBootActivity = () => { if (arming) arming.then(armBootLaunch); else armBootLaunch(); };
  setTimeout(armBootLaunch, coldPending ? 120000 : 5000);
  function updatePower(reply) {
    pixelCleaning.observe(reply);
    if (typeof reply.state !== 'string' || reply.state === tvPower) return;
    const before = tvPower;
    if (before === 'Active') {
      foregroundBeforeOff = actualForeground || '';
      if (fgApp === TV_PLAYER) keepHostedPosition();
    }
    tvPower = reply.state;
    prepareOnInput();
    // Kept across restarts (logs/aurorad.log, 2.5.4): SSH cannot answer while the TV is in standby (Quick Start+ suspends it).
    log('power:', (before || '-') + ' -> ' + tvPower + (reply.processing ? ' (' + reply.processing + ')' : ''));
    noteActivity(false);
    clearTimeout(wakeTimer);
    checkSsh();
    if (before === 'Active' && tvPower !== 'Active') armBootLaunch();
    // A panel left open must not lie over the picture after the next power-on.
    if (tvPower !== 'Active') { nativePanel?.stop(); return; }
    checkPlexRoute();
    wallpapers.checkDaily().catch(err => log('daily wallpaper:', err.message));
    if (!liveTvBlocked) enforceLiveTv();
    if (!cfg.launchLauncherOnBoot) return;
    const reason = coldPending ? 'boot' : returningFromStandby.test(before) ? 'wake' : '';
    coldPending = false;
    if (reason) wakeTimer = setTimeout(() => openOnPower(reason, 8).catch(err => log('Home startup:', err.message)), 200);
  }
  let powerHeard = false, powerAsked = 0, clocks = null, frontThen = '', activityThen = 0;
  // How long the TV slept since the last look: the time since power-on goes on in a suspend, the service's own does not.
  const slept = () => {
    let up;
    try { up = parseFloat(fs.readFileSync('/proc/uptime', 'utf8')); } catch (_) { return 0; }
    const now = [up, performance.now() / 1000], was = clocks || now;
    clocks = now;
    return now[0] - was[0] - (now[1] - was[1]);
  };
  subscribe(POWER_URI, {}, reply => {
    if (typeof reply.state === 'string') powerHeard = true;
    const was = tvPower;
    updatePower(reply);
    // A suspend that was told of is not found again by the next look: that would be a second wake, over what the viewer opened.
    if (tvPower !== was) slept();
  }, () => { powerHeard = false; });
  // Some firmware releases omit a subscription change during suspend. Each question is a new process, so every 30 s is enough while
  // the subscription answers. By the clock, not by uptime: after a suspend the first tick asks at once.
  setInterval(() => {
    // A suspend nobody told of: without this the wake after it would go unnoticed. The app in front before it is the one of the last
    // look: a button of the remote can have opened another since the wake.
    if (slept() > 20 && tvPower === 'Active') {
      // Something else in front since a button was pressed: the viewer chose it, an input too. That is no wake for Home (returningFromStandby).
      const chosen = !!actualForeground && actualForeground !== frontThen && userActivity !== activityThen;
      updatePower({ state: chosen ? 'Suspend, in use again' : 'Suspend' });
      foregroundBeforeOff = frontThen;
      powerAsked = 0;      // asked now, also after a short sleep
    }
    frontThen = actualForeground; activityThen = userActivity;
    if (powerHeard && Math.abs(Date.now() - powerAsked) < 29000) return;
    powerAsked = Date.now();
    luna(POWER_URI, {}, 3000).then(updatePower);
  }, 5000);
}
