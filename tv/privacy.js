'use strict';
/*
 * Aurora privacy: ad & telemetry blocker, privacy switches, LG ad / diagnostics settings.
 *
 * Ported to Node 20 from Glasshouse (https://github.com/rorygallagher2024/glasshouse),
 * lib/privacy.js, lib/apphosts.js and lib/lgsettings.js. MIT License, Copyright (c) 2026 Rory Gallagher.
 * The host names, the firmware findings behind them and the consent logic are theirs; see THIRD_PARTY_NOTICES.md.
 *
 * What is NOT ported: Glasshouse's "Everything" tier. It blocks LG's platform servers, one of which is where
 * the TV gets its clock, and needs a clock-sync grace period to be safe. Only "Ads & telemetry" is here.
 *
 * Used two ways:
 *   const privacy = require('./privacy')({ luna, log, services })   // inside aurorad
 *   node privacy.js boot | table | status | lockdown                  // on the TV, as root
 */

/* ------------------------------------------------------------------ names (Glasshouse lib/privacy.js) */

// LG's ad servers, LG Ad Solutions / Alphonso (ACR), and LG remote-diagnostics upload servers.
const ADS = [
  'ad.lgappstv.com', 'ad.lgsmartad.com', 'info.lgsmartad.net', 'lgad.cjpowercast.com', 'ibis.lgappstv.com',
  'ibs.lgappstv.com', 'lgsmartad.com', 'rdx.lgtvcommon.com', 'aic.lgtvcommon.com', 'smartad.lge.com',
  'smartclip.com', 'smartclip-services.com', 'yumenetworks.com',
  // Alphonso is LG Ad Solutions' screen recognition (ACR) service.
  'alphonso.tv', 'lgads.tv', 'ad-inserter.alphonso.tv', 'config-overlay-ads.alphonso.tv', 'prov-lg.alphonso.tv',
  'prov.alphonso.tv', 'eulacheck.alphonso.tv', 'bl-server.alphonso.tv', 'clockskew.alphonso.tv', 'acrdb.alphonso.tv',
  'ads.alphonso.tv', 'api.alphonso.tv', 'tvads.alphonso.tv', 'sync.alphonso.tv', 'tr.alphonso.tv', 'tn.alphonso.tv',
  'insights.alphonso.tv', 'bwlkup.alphonso.tv',
  // Seen on port 4433 from a factory-reset TV (Glasshouse docs/ACR.md).
  'eu-acr86.alphonso.tv',
  // Additional ad and APM endpoints from Life's Good Without Spying's lists.
  'ruc.cdpbeacon.lgtvcommon.com', 'eic-rum.elsa.lgecloudapm.com', 'lgecloudapm.com', 'tracking.lgtvsdp.com',
  // LG's remote diagnostics: where screen captures and logs go once LG support starts a session.
  'rone-aic.lge.com', 'rone-eic.lge.com', 'rone-kic.lge.com', 'rone-saic.lge.com', 'rone-tv-aic.lge.com',
  'rone-tv-cic.lge.com', 'rone-tv-eic.lge.com', 'rone-tv-kic.lge.com', 'rone-tv-saic.lge.com'
];

// The firmware builds these names with a regional or country prefix (gb.info.lgsmartad.com), and a hosts file
// only matches whole names, so each is listed with the prefixes.
const REGIONAL = [
  'ad.lgsmartad.com', 'info.lgsmartad.com', 'ads.lgtvcommon.com', 'videoads.lgtvcommon.com', 'rdx2.lgtvsdp.com',
  'rdx2.nextlgsdp.com', 'elastic.lgwebostv.com', 'ibs.lgappstv.com', 'ibsstat.lgappstv.com', 'cdpbeacon.lgtvcommon.com',
  'cdpbeacon2.lgtvcommon.com', 'wau.lgtvcommon.com',
  // adlogservice posts app and channel use with the TV's MAC address here.
  'api.adts.lgtvcommon.com'
];
// ACR endpoints Aurora v1 already blocked that Glasshouse's list does not name.
const EXTRA_ACR = ['acr.alphonso.tv', 'tkacrs.alphonso.tv'];
const REGION_PREFIXES = ['aic', 'eic', 'kic', 'eu', 'eu7', 'af', 'as', 'la', 'me', 'na'];
// Until the TV has reported its country: the countries LG is seen using.
const FALLBACK_COUNTRIES = ['us', 'gb', 'au', 'br', 'ca', 'de', 'fr'];

// LG Channels (free streaming channels) and its partners Pluto / Xumo. In Glasshouse these sit in the "Everything" tier,
// because blocking them breaks LG Channels; here that is the point, and only when chosen (adblock-extras.json).
const LG_CHANNELS = ['lgchhomeapp.lgtvcommon.com', 'cdpsvc.lgtvcommon.com', 'app-lgwebos.pluto.tv', 'sp.pluto.tv', 'tags.tiqcdn.com',
  'lg-channelplus-eu-beacons.xumo.com', 'lg-channelplus-eu-mds.xumo.com', 'bss.lgechannel.com', 'lgechannel.com'];
const LG_CHANNELS_REGIONAL = ['lgchhomeapp.lgtvcommon.com', 'cdpsvc.lgtvcommon.com'];

// LG built-in extras that can be removed with LG's own block list (applicationManager/blockSystemApp, the call LG uses
// to drop apps by country). Reversible with releaseBlockSystemApp. Setup (First Use), Settings, inputs and Home are never offered.
const REMOVABLE = [
  { id: 'com.webos.app.sportsalarm', group: 'sports', title: 'Sports alerts' },
  { id: 'com.webos.app.sportsteamsettings', group: 'sports', title: 'Sports (team alerts settings)' },
  { id: 'com.webos.app.helpandtips', group: 'welcome', title: 'Tips' },
  { id: 'com.webos.app.learning', group: 'welcome', title: 'Learning' },
  { id: 'com.webos.app.remotecontrolguide', group: 'welcome', title: 'Learn Remote Control' },
  { id: 'com.webos.app.aipromotion', group: 'welcome', title: 'AI Promotion' },
  { id: 'com.webos.app.store-demo', group: 'demo', title: 'Store Demo' },
  { id: 'com.webos.app.sync-demo', group: 'demo', title: 'Sync Demo' },
  { id: 'com.webos.app.lgchannels', group: 'channels', title: 'LG Channels' }
];
const NEVER_REMOVE = /^(com\.webos\.app\.(home|livetv|hdmi\d|inputcommon|firstuse.*|oobe|browser|webapphost|screensaver|settings)|com\.palm\.app\.(settings|firstuse)|org\.webosbrew\..*|com\.aurora\..*)$/;

const BEGIN = '# BEGIN aurora-block (ad & telemetry hosts; names from Glasshouse, MIT)';
const END = '# END aurora-block';
const LEGACY_HEADER = /^#\s*aurora-block\b/;   // v1 appended its block, with this header, at the end of the file

function withPrefixes(names, prefixes, sep) {
  sep = sep || '.';
  const out = [];
  names.forEach(function (n) {
    [n].concat(prefixes.map(function (p) { return p + sep + n; })).forEach(function (h) { if (out.indexOf(h) < 0) out.push(h); });
  });
  return out;
}
function countryPrefixes(country) { return /^[a-z]{2}$/.test(country || '') ? [country] : FALLBACK_COUNTRIES; }
// The TV sets its clock from LG's nextlgsdp.com / tv.wiselg.com servers (Glasshouse: systemTimeSource "sdp"). Glasshouse blocks names
// under them only after the clock is valid; this port has no clock wait, so it never blocks them, whatever list they come from.
function isClockName(n) { return /(^|\.)(nextlgsdp\.com|tv\.wiselg\.com)$/.test(n); }
function adsList(country) {
  const list = ADS.slice();
  EXTRA_ACR.forEach(function (h) { if (list.indexOf(h) < 0) list.push(h); });
  withPrefixes(REGIONAL, REGION_PREFIXES.concat(countryPrefixes(country))).forEach(function (h) { if (list.indexOf(h) < 0) list.push(h); });
  return list.filter(function (h) { return !isClockName(h); });
}

/* ------------------------------------------------------------------ hosts file helpers (pure) */

const SINK = { '0.0.0.0': 1, '127.0.0.1': 1, '::': 1, '::1': 1 };
const NOT_NAMES = { localhost: 1, 'localhost.localdomain': 1, local: 1, broadcasthost: 1, '0.0.0.0': 1 };
const CUSTOM_MAX = 10000;

// The names in a hosts file or a plain list of names. A line that points a name at a real address is a redirect,
// not a block: counted, not taken. A name needs a dot, and a line with no address holds exactly one name.
function parseCustom(text) {
  const names = [], seen = {};
  let skipped = 0;
  String(text || '').split(/\r?\n/).forEach(function (raw) {
    const line = raw.replace(/#.*$/, '').trim();
    if (!line || names.length >= CUSTOM_MAX) return;
    const parts = line.split(/\s+/);
    let candidates;
    if (/^[0-9a-f:.]+$/i.test(parts[0]) && (parts[0].indexOf(':') >= 0 || /^\d+\.\d+\.\d+\.\d+$/.test(parts[0]))) {
      if (!SINK[parts[0]]) { skipped++; return; }
      candidates = parts.slice(1);
    } else if (parts.length === 1) candidates = parts;
    else { skipped++; return; }
    candidates.forEach(function (n) {
      n = n.toLowerCase();
      if (NOT_NAMES[n] || n.indexOf('.') < 0 || n.length > 253 || !/^[a-z0-9]([a-z0-9._-]*[a-z0-9])?$/.test(n)) return;
      if (!seen[n]) { seen[n] = 1; names.push(n); }
    });
  });
  return { names: names, skipped: skipped };
}

// Whether the hosts text carries our block (this version's or v1's)
function managed(text) { return String(text || '').indexOf(BEGIN) >= 0 || /^#\s*aurora-block\b/m.test(String(text || '')); }

// Everything in a hosts file that is not our block: localhost lines, the Homebrew Channel's update blocks, other tools' lines.
function foreignLines(text) {
  const out = [];
  let inOurs = false, legacy = false;
  String(text || '').split('\n').forEach(function (raw) {
    const line = raw.trim();
    if (legacy) return;
    if (line === BEGIN) { inOurs = true; return; }
    if (line === END) { inOurs = false; return; }
    if (inOurs) return;
    if (LEGACY_HEADER.test(line)) { legacy = true; return; }
    if (line) out.push(line);
  });
  return out;
}

// Both families for every name: a sinkhole with no AAAA record leaves the resolver to ask DNS, and the connection goes out on IPv6.
function buildTable(names, foreign) {
  const lines = [];
  const hasLocalhost = foreign.some(function (l) { return l.charAt(0) !== '#' && /\blocalhost\b/.test(l); });
  if (!hasLocalhost) lines.push('127.0.0.1\tlocalhost.localdomain\tlocalhost', '::1\tlocalhost ip6-localhost ip6-loopback');
  foreign.forEach(function (l) { lines.push(l); });
  if (names.length) {
    lines.push('', BEGIN);
    names.forEach(function (h) { lines.push('0.0.0.0\t' + h); lines.push('::\t' + h); });
    lines.push(END);
  }
  lines.push('');
  return lines.join('\n');
}

/* ------------------------------------------------------------------ consent flags (Glasshouse lib/privacy.js) */

// [label, detail, group]
const CONSENT = {
  acrAllowed: ['Screen content recognition', 'Lets LG identify what is on your screen to profile your viewing', 'watching'],
  acrGdprAllowed: ['Screen recognition (GDPR consent)', 'The EU consent record for screen content recognition', 'watching'],
  acrOnAllowed: ['Screen recognition (master consent)', 'Master consent that screen recognition rests on', 'watching'],
  acrAdAllowed: ['Ads based on what you watch', 'Uses recognised screen content to target advertising', 'advertising'],
  customAdAllowed: ['Personalised advertising', 'Tailors the ads shown on your TV to you', 'advertising'],
  customadsAllowed: ['Personalised advertising (secondary flag)', 'A second personalised-advertising consent record', 'advertising'],
  cookiesAllowed: ['Advertising cookies', 'Stores cookies used for ad tracking', 'advertising'],
  marketingOnAllowed: ['Marketing messages', 'Lets LG show marketing pop-ups and notifications', 'advertising'],
  shoppingOnAllowed: ['Shopping on live TV', 'Read by the service that places ads and offers over live TV', 'advertising'],
  thirdPartySharingAllowed: ['Sharing your data with other companies', 'Passes your usage data to third parties', 'analytics'],
  additionalDataAllowed: ['Additional usage data', 'Extra analytics beyond what the TV needs to work', 'analytics'],
  remoteDiagAllowed: ['Remote diagnostics upload', 'Lets LG collect and upload diagnostic reports from your TV', 'analytics'],
  voiceAllowed: ['Voice recordings', 'Allows voice data to be collected and processed', 'watching'],
  voice2Allowed: ['Voice recordings (secondary flag)', 'A second voice-data consent record', 'watching']
};
// Acceptance records, not collection choices: never written.
const CONSENT_LOCKED = { generalTermsAllowed: 1, networkAllowed: 1, firstUseAllowed: 1, allAllowed: 1 };
// chpAllowed lets LG Channels change the channel list; the TV re-accepts it at every start-up.
const CONSENT_HIDDEN = { chpAllowed: 1 };
// Voice runs features people use: left alone by "lock everything down".
const CONSENT_KEEP = { voiceAllowed: 1, voice2Allowed: 1 };
// Flags LG leaves unnamed, known by the agreement they map to.
const CONSENT_BY_DOCUMENT = {
  S_DPA: ['Sharing viewing data with data partners', 'Lets LG and Alphonso pass viewing and device information to other companies', 'analytics'],
  S_TAK: ['Who.Where.What? (TheTake)', 'Content discovery that identifies people, places and products on screen', 'watching'],
  S_MKT: ['Marketing messages', 'Lets LG show marketing pop-ups and notifications', 'advertising']
};
const GROUP_NAMES = { advertising: 'Advertising', watching: 'What the TV watches and hears', analytics: 'Analytics and sharing' };

// groups: { flagKey: [agreement ids] } from the TV's eulaInfoNetwork.json
function groupsFromEula(json) {
  const out = {};
  const list = (json && json.eulaMappingList && json.eulaMappingList.eulaInfo) || [];
  list.forEach(function (e) {
    if (e && e.settingKey) out[e.settingKey] = (e.mandatory || e.generalSelectAll || []).slice().sort();
  });
  return out;
}
function consentSettable(key, groups) {
  if (CONSENT_LOCKED[key] || CONSENT_HIDDEN[key]) return false;
  return !!CONSENT[key] || !!(groups && groups[key]);
}
function consentInfo(key, groups) {
  if (CONSENT[key]) return CONSENT[key];
  const docs = (groups && groups[key]) || [];
  for (let i = 0; i < docs.length; i++) if (CONSENT_BY_DOCUMENT[docs[i]]) return CONSENT_BY_DOCUMENT[docs[i]];
  return null;
}
// The flag rows worth showing: named flags always, unnamed ones only while they are on
function consentRows(flags, groups) {
  const rows = [];
  Object.keys(flags || {}).forEach(function (key) {
    if (!/Allowed$/.test(key) || CONSENT_HIDDEN[key] || typeof flags[key] !== 'boolean') return;
    const info = consentInfo(key, groups);
    if (!info && !flags[key]) return;
    rows.push({ key: key, label: info ? info[0] : key, detail: info ? info[1] : 'No published description',
      group: info ? info[2] : 'unknown', enabled: flags[key], settable: consentSettable(key, groups), locked: !!CONSENT_LOCKED[key] });
  });
  const order = Object.keys(CONSENT);
  rows.sort(function (a, b) {
    const ra = order.indexOf(a.key), rb = order.indexOf(b.key);
    return (ra < 0 ? 99 : ra) - (rb < 0 ? 99 : rb) || (a.key < b.key ? -1 : 1);
  });
  return rows;
}

// A flag rests on agreements; switching it off withdraws them, and with them every other flag that rested on them.
function planConsent(key, on, flags, eln, groups) {
  const accepted = {};
  eln.eulaList.forEach(function (e) { if (e.accepted) accepted[e.id] = true; });
  const need = groups[key] || [];
  if (on) need.forEach(function (d) { accepted[d] = true; });
  else {
    const protectedDocs = {};
    Object.keys(groups).forEach(function (k) {
      if (!CONSENT_LOCKED[k] || !flags[k]) return;
      groups[k].forEach(function (d) { protectedDocs[d] = true; });
    });
    need.forEach(function (d) { if (!protectedDocs[d]) delete accepted[d]; });
  }
  const next = Object.assign({}, flags), changed = [];
  Object.keys(groups).forEach(function (k) {
    if (!Object.prototype.hasOwnProperty.call(next, k) || CONSENT_LOCKED[k]) return;
    const ok = groups[k].length > 0 && groups[k].every(function (d) { return accepted[d]; });
    if (next[k] && !ok) { next[k] = false; changed.push(k); }
  });
  if (next[key] !== on) { next[key] = on; if (changed.indexOf(key) < 0) changed.push(key); }
  const docs = JSON.parse(JSON.stringify(eln));
  docs.eulaList.forEach(function (e) { e.accepted = !!accepted[e.id]; });
  return { flags: next, docs: docs, changed: changed };
}

/* ------------------------------------------------------------------ LG's own ad / diagnostics settings (Glasshouse lib/lgsettings.js) */

// section 'promotions': 'on' = the ads show. section 'uploads': true = the TV may upload; hold = put back if the TV re-enables it.
const LG_ROWS = [
  { id: 'screenSaverAd', section: 'promotions', category: 'general', key: 'screenSaverAd', on: 'on', off: 'off',
    title: 'Screen saver ads', desc: 'Adverts some apps, such as LG Channels, show in the screen saver' },
  { id: 'homePromotion', section: 'promotions', category: 'general', key: 'homePromotion', on: 'on', off: 'off',
    title: 'Sponsored tiles on Home', desc: 'Adverts marked Sponsored on the LG Home screen' },
  { id: 'contentRecommendation', section: 'promotions', category: 'other', key: 'contentRecommendation', on: 'on', off: 'off',
    title: 'Recommendations on Home', desc: 'Rows of recommended programmes and films on the LG Home screen' },
  { id: 'livePromotion', section: 'promotions', category: 'option', key: 'livePromotion', on: 'on', off: 'off',
    title: 'Ads while watching', desc: 'Adverts and offers shown over what is on screen while Live Plus is on' },
  { id: 'aiNudge', section: 'promotions', category: 'general', key: 'aiNudge', on: 'on', off: 'off',
    title: 'Smart tips', desc: 'Suggestions for TV features that pop up while you watch' },
  { id: 'aiSettingsNudge', section: 'promotions', category: 'general', key: 'aiSettingsNudge', on: 'on', off: 'off',
    title: 'Smart tips in Settings', desc: 'Suggested settings shown in LG\'s Settings menu' },
  { id: 'dbgLogUpload', section: 'uploads', category: 'option', key: 'dbgLogUpload', on: true, off: false, hold: true,
    title: 'Debug log upload', desc: 'Lets the TV send debug logs to LG. Some TVs switch it back on at each start; an off here is kept' },
  { id: 'faultLogUpload', section: 'uploads', category: 'option', key: 'faultLogUpload', on: true, off: false, hold: true,
    title: 'Fault log upload', desc: 'Lets the TV send crash and fault reports to LG' }
];

/* ------------------------------------------------------------------ the module */

function defaultLuna(cp) {
  return function (uri, params, timeoutMs) {
    return new Promise(function (resolve) {
      cp.execFile('luna-send', ['-n', '1', '-w', String(timeoutMs || 5000), uri, JSON.stringify(params || {})],
        { timeout: (timeoutMs || 5000) + 2000, maxBuffer: 8 * 1024 * 1024 }, function (err, stdout) {
          const out = String(stdout || ''), i = out.indexOf('{');
          if (i < 0) return resolve({ returnValue: false, errorText: err ? String(err.message) : 'no output' });
          try { resolve(JSON.parse(out.slice(i))); } catch (e) { resolve({ returnValue: false, errorText: 'bad json' }); }
        });
    });
  };
}

function create(opts) {
  opts = opts || {};
  const fs = opts.fs || require('fs');
  const path = opts.path || require('path');
  const cp = opts.cp || require('child_process');
  const base = opts.base || process.env.AURORA_BASE || '/media/developer/aurora';
  const log = opts.log || function () { console.log.apply(console, ['[privacy]'].concat([].slice.call(arguments))); };
  const luna = opts.luna || defaultLuna(cp);
  const services = opts.services || null;
  const F = {
    mode: path.join(base, 'adblock.mode'), custom: path.join(base, 'hosts-custom.txt'),
    country: path.join(base, 'country'), holds: path.join(base, 'privacy-holds.json'),
    extras: path.join(base, 'adblock-extras.json'), removed: path.join(base, 'removed-apps.json'),
    blockedDir: opts.blockedDir || '/var/preferences/com.webos.applicationManager/blockedSystemAppList',
    blockSchema: opts.blockSchema || '/etc/palm/schemas/sam/applicationManager.blockSystemApp.schema',
    table: opts.tableFile || '/tmp/aurora-hosts', hosts: opts.hostsFile || '/etc/hosts',
    mountinfo: opts.mountinfo || '/proc/self/mountinfo', jails: opts.jailRoot || '/var/palm/jail',
    eulaInfo: '/var/palm/license/eulaInfoNetwork.json', acrBinary: opts.acrBinary || '/usr/sbin/acr2',
    // webOS keeps its on-demand services here, not in /usr/share/dbus-1
    busDir: opts.busDir || '/usr/share/luna-service2/services.d'
  };

  function read(file) { try { return fs.readFileSync(file, 'utf8'); } catch (e) { return null; } }
  function readJSON(file, fallback) { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch (e) { return fallback; } }
  function writeJSON(file, obj) { try { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, JSON.stringify(obj, null, 2)); } catch (e) { log('could not write', file, e.message); } }
  const run = opts.run || function (cmd, args, timeout) {
    return new Promise(function (resolve) {
      cp.execFile(cmd, args, { timeout: timeout || 4000 }, function (err, stdout) { resolve({ err: err, stdout: String(stdout || '') }); });
    });
  };

  /* ---------------- ad & telemetry blocker ---------------- */

  function adblockMode() { return (read(F.mode) || '').trim() === 'off' ? 'off' : 'ads'; }   // on unless switched off
  function country() { const c = (read(F.country) || '').trim().toLowerCase(); return /^[a-z]{2}$/.test(c) ? c : ''; }
  function customHosts() { return parseCustom(read(F.custom)); }
  function extras() { return readJSON(F.extras, {}); }
  function lgChannelsNames() {
    return LG_CHANNELS.concat(withPrefixes(LG_CHANNELS_REGIONAL, ['aic', 'eic', 'kic'].concat(countryPrefixes(country()))));
  }
  function blockNames(mode) {
    if (mode === 'off') return [];
    const own = adsList(country()), seen = {};
    own.forEach(function (n) { seen[n] = 1; });
    let more = customHosts().names;
    if (extras().lgChannels) more = lgChannelsNames().concat(more);
    return own.concat(more.filter(function (n) { if (seen[n] || isClockName(n)) return false; seen[n] = 1; return true; }));
  }
  async function setLgChannelsBlocked(on) {
    const x = extras(); x.lgChannels = !!on; writeJSON(F.extras, x);
    const r = await applyHosts();
    return Object.assign({}, r, { lgChannels: !!on });
  }

  /* ---------------- LG built-in extras, removed with LG's own block list ---------------- */
  function blockedNow() {
    const out = {};
    let files = [];
    try { files = fs.readdirSync(F.blockedDir); } catch (e) { return out; }
    files.forEach(function (f) {
      const j = readJSON(path.join(F.blockedDir, f), {});
      (j.blocked_system_applist || []).forEach(function (id) { out[id] = true; });
    });
    return out;
  }
  let forceBlock = null;
  function blockParams(id) {
    if (forceBlock === null) { try { forceBlock = fs.readFileSync(F.blockSchema, 'utf8').indexOf('"forceBlockSystemApp"') >= 0; } catch (e) { forceBlock = false; } }
    const p = { id: id };
    if (forceBlock) p.forceBlockSystemApp = false;
    return p;
  }
  async function installedSystemApps() {
    const r = await luna('luna://com.webos.applicationManager/listApps', {}, 8000);
    const out = {};
    (r.apps || []).forEach(function (a) { out[a.id] = a; });
    return out;
  }
  async function removableList() {
    const blocked = blockedNow(), apps = await installedSystemApps(), mine = readJSON(F.removed, {});
    return REMOVABLE.map(function (x) {
      return { id: x.id, group: x.group, title: x.title, present: !!apps[x.id] || !!blocked[x.id], removed: !!blocked[x.id], byAurora: !!mine[x.id] };
    });
  }
  async function setAppRemoved(id, removed) {
    if (!REMOVABLE.some(function (x) { return x.id === id; }) || NEVER_REMOVE.test(id)) return { ok: false, id: id, error: 'not removable from here' };
    const r = await luna('luna://com.webos.applicationManager/' + (removed ? 'blockSystemApp' : 'releaseBlockSystemApp'), blockParams(id), 8000);
    const ok = !!(r && r.returnValue) || (!removed && /not blocked|not exist/i.test(String(r && r.errorText)));
    if (ok) {
      const mine = readJSON(F.removed, {});
      if (removed) mine[id] = true; else delete mine[id];
      writeJSON(F.removed, mine);
      log(id, removed ? 'removed (blocked by sam)' : 'put back');
    }
    let error = ok ? undefined : (r && r.errorText) || 'the TV refused';
    if (error && /listLaunchPoint/i.test(error)) error = 'LG keeps a permanent Home tile for it, so its block list will not take it (Aurora hides it instead)';
    return { ok: ok, id: id, title: (REMOVABLE.filter(function (x) { return x.id === id; })[0] || {}).title || id, removed: removed, error: error };
  }
  // A group (sports, welcome, demo, channels): every app of it that this TV has
  async function removeGroup(group, removed) {
    const list = await removableList(), out = [];
    for (const x of list) {
      if (x.group !== group || !x.present || x.removed === removed) continue;
      out.push(await setAppRemoved(x.id, removed));
    }
    return out;
  }
  // LG may rewrite its own block list (it is per country, from LG's server): put ours back if it went missing
  async function reapplyRemoved() {
    const mine = readJSON(F.removed, {}), blocked = blockedNow();
    for (const id of Object.keys(mine)) if (!blocked[id]) { log(id, 'was unblocked by the TV, removing it again'); await setAppRemoved(id, true); }
  }
  // The table: what /etc/hosts holds now minus our block, plus our block for this mode
  function tableText(mode) { return buildTable(blockNames(mode), foreignLines(read(F.hosts))); }

  // The mount on top of /etc/hosts, from the mount table, or null
  function topHostsLayer() {
    const info = read(F.mountinfo);
    if (!info) return null;
    const layers = [], parents = {};
    info.split('\n').forEach(function (line) {
      const sides = line.split(' - '), parts = sides[0].split(' ');
      if (sides.length < 2 || parts[4] !== F.hosts) return;
      layers.push({ id: parts[0], root: parts[3], shared: parts.slice(6).some(function (f) { return /^shared:/.test(f); }) });
      parents[parts[1]] = true;
    });
    return layers.filter(function (l) { return !parents[l.id]; })[0] || null;
  }
  function ownLayer(layer) { return !!(layer && layer.root && /\/aurora-hosts$/.test(layer.root)); }

  // Where /etc/hosts is a mount shared with others, a mount on it reaches them too: make it a slave first, and again after binding.
  async function makeSlave() {
    const top = topHostsLayer();
    if (!top || !top.shared) return;
    const r = await run('/bin/mount', ['--make-slave', F.hosts], 3000);
    if (r.err) log('could not keep the table to /etc/hosts alone:', r.err.message);
  }
  async function mountTable() {
    await makeSlave();
    const r = await run('/bin/mount', ['--bind', F.table, F.hosts], 3000);
    if (r.err) return false;
    await makeSlave();
    return true;
  }

  let applying = Promise.resolve();
  // Writes the table and mounts it over /etc/hosts. In place, not renamed over: app sandboxes bind-mount this file.
  function applyHosts(mode) {
    applying = applying.then(function () { return doApply(mode || adblockMode()); }, function () { return doApply(mode || adblockMode()); });
    return applying;
  }
  async function doApply(mode) {
    const text = tableText(mode);
    try { fs.writeFileSync(F.table, text, 'utf8'); } catch (e) { return { ok: false, error: 'could not write the table: ' + e.message }; }
    if (!ownLayer(topHostsLayer())) {
      if (!(await mountTable())) return { ok: false, error: 'could not mount the table over /etc/hosts' };
    }
    const jails = syncJails(text, mode !== 'off');
    return { ok: true, mode: mode, names: blockNames(mode).length, jails: jails.updated };
  }
  async function setAdBlock(mode) {
    if (mode !== 'ads' && mode !== 'off') return { ok: false, error: 'mode must be ads or off' };
    try { fs.mkdirSync(base, { recursive: true }); fs.writeFileSync(F.mode, mode + '\n'); } catch (e) { return { ok: false, error: e.message }; }
    return applyHosts(mode);
  }

  /* ---- app sandboxes: LG copies /etc/hosts into each app's jail, so a jail made before our table holds LG's original (Glasshouse lib/apphosts.js) */
  const SAFE_ID = /^[A-Za-z0-9][A-Za-z0-9._-]*$/;
  function replaceFile(file, text, mode) {
    const tmp = file + '.aurora-' + process.pid + '-' + Date.now();
    let fd = null, made = false;
    try {
      fd = fs.openSync(tmp, 'wx', 0o600); made = true;
      fs.writeSync(fd, Buffer.from(text, 'utf8'), 0, Buffer.byteLength(text), null);
      fs.fchmodSync(fd, mode); fs.closeSync(fd); fd = null;
      fs.renameSync(tmp, file); made = false;
    } finally {
      if (fd !== null) { try { fs.closeSync(fd); } catch (e) { /* closed */ } }
      if (made) { try { fs.unlinkSync(tmp); } catch (e) { /* renamed */ } }
    }
  }
  // Only skip previously compared copies. Recheck on replacement, edits, policy changes
  // or after five minutes even on filesystems with coarse timestamp resolution.
  let jailText, jailActive, jailChecks = new Map();
  function syncJails(text, active) {
    let ids = [], updated = 0, failed = 0;
    try { ids = fs.readdirSync(F.jails); } catch (e) { return { updated: 0, failed: 0 }; }
    if (text !== jailText || active !== jailActive) jailChecks.clear();
    jailText = text; jailActive = active;
    const now = Date.now(), next = new Map();
    ids.forEach(function (id) {
      if (!SAFE_ID.test(id)) return;
      const file = path.join(F.jails, id, 'etc', 'hosts');
      try {
        const st = fs.lstatSync(file);
        if (!st.isFile()) return;
        const stamp = [st.dev, st.ino, st.size, st.mtimeMs, st.ctimeMs];
        const key = stamp.every(Number.isFinite) ? stamp.join('/') : '';
        const last = jailChecks.get(id);
        if (key && last && key === last.key && now >= last.at && now - last.at < 300000) {
          next.set(id, last);
          return;
        }
        const cur = read(file);
        if (cur === null) return;
        if (cur === text || (!active && !managed(cur))) {
          if (key) next.set(id, { key: key, at: now });
          return;
        }
        replaceFile(file, text, st.mode & 0o777);
        updated++;
      } catch (e) { if (e.code !== 'ENOENT' && e.code !== 'ENOTDIR') failed++; }
    });
    jailChecks = next;
    return { updated: updated, failed: failed };
  }
  let jailTimer = null, jailWatch = null, jailQueued = null;
  function resyncJails() {
    const text = read(F.hosts);
    if (text && text.trim()) syncJails(text, managed(text));
  }
  function startJailSync() {
    if (jailTimer) return;
    jailTimer = setInterval(resyncJails, 30000);
    if (jailTimer.unref) jailTimer.unref();
    try {   // new or reset jails show up as changes under the jail root
      jailWatch = fs.watch(F.jails, function () {
        if (jailQueued) return;
        jailQueued = setTimeout(function () { jailQueued = null; resyncJails(); }, 150);
      });
      jailWatch.on('error', function () { jailWatch = null; });
    } catch (e) { jailWatch = null; }
  }
  function stopJailSync() {
    if (jailTimer) clearInterval(jailTimer); jailTimer = null;
    if (jailWatch) { try { jailWatch.close(); } catch (e) { /* gone */ } } jailWatch = null;
    if (jailQueued) clearTimeout(jailQueued); jailQueued = null;
  }

  function adblockInfo() {
    const mode = adblockMode(), text = read(F.hosts) || '';
    const c = customHosts();
    return { mode: mode, active: managed(text) && mode !== 'off', names: blockNames(mode).length,
      custom: c.names.length, customSkipped: c.skipped, country: country() || null };
  }

  // The TV's country picks which regional names are blocked; remembered so the boot-time table is right before the settings service answers.
  async function learnCountry() {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'option', keys: ['smartServiceCountryCode2'] });
    const cc = String((r && r.settings && r.settings.smartServiceCountryCode2) || '').toLowerCase();
    if (!/^[a-z]{2}$/.test(cc) || cc === country()) return;
    try { fs.mkdirSync(base, { recursive: true }); fs.writeFileSync(F.country, cc); } catch (e) { return; }
    log('country is', cc);
    if (adblockMode() !== 'off') await applyHosts();
  }

  /* ---------------- on-demand services: asking one starts it, so ask only while it runs ---------------- */
  let onDemand = null;
  function onDemandPrograms() {
    if (onDemand) return onDemand;
    onDemand = {};
    let files = [];
    try { files = fs.readdirSync(F.busDir); } catch (e) { /* none */ }
    files.forEach(function (f) {
      if (!/\.service$/.test(f)) return;
      const text = read(path.join(F.busDir, f)) || '';
      if (!/^Type\s*=\s*dynamic\s*$/m.test(text)) return;
      const exec = /^Exec\s*=\s*(\S+)/m.exec(text), names = /^Name\s*=\s*(.+)$/m.exec(text);
      if (!exec || !names) return;
      names[1].split(';').forEach(function (n) { n = n.trim(); if (n) onDemand[n] = exec[1]; });
    });
    return onDemand;
  }
  async function psCommands() {
    const r = await run('/bin/ps', ['-eo', 'args'], 4000), cmds = {};
    r.stdout.split('\n').forEach(function (line) { const c = line.trim().split(/\s+/)[0]; if (c) cmds[c] = true; });
    return cmds;
  }
  // true when a call to the service would start it
  function wouldStart(service, cmds) {
    const prog = onDemandPrograms()[service];
    if (!prog) return false;
    return !(cmds[prog] || cmds[prog.split('/').pop()]);
  }
  async function askIfRunning(service, cmds, uri) {
    if (wouldStart(service, cmds)) return null;
    return luna(uri, {});
  }

  /* ---------------- consent flags, ACR, ad tracking ---------------- */
  function loadGroups() { return groupsFromEula(readJSON(F.eulaInfo, {})); }
  async function readFlags() {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { keys: ['eulaStatus'] });
    const cur = r && r.settings && r.settings.eulaStatus;
    return cur && typeof cur === 'object' ? cur : null;
  }
  async function readEula() {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { keys: ['eulaInfoNetwork'] });
    const eln = r && r.settings && r.settings.eulaInfoNetwork;
    return eln && Array.isArray(eln.eulaList) ? eln : null;
  }
  async function setConsent(key, on) {
    const groups = loadGroups();
    if (!key || !consentSettable(key, groups)) return { ok: false, error: String(key) + ' is not changeable from here' };
    const cur = await readFlags();
    if (!cur) return { ok: false, error: 'could not read the consent flags' };
    if (!Object.prototype.hasOwnProperty.call(cur, key)) return { ok: false, error: 'no such consent flag: ' + key };
    const eln = await readEula();
    if (!eln) return { ok: false, error: 'could not read the agreement documents' };
    const plan = planConsent(key, !!on, cur, eln, groups);
    if (!plan.changed.length) return { ok: true, key: key, enabled: !!on, changed: false };
    const w = await luna('luna://com.webos.settingsservice/setSystemSettings', { settings: { eulaInfoNetwork: plan.docs, eulaStatus: plan.flags } });
    if (!(w && w.returnValue)) return { ok: false, error: (w && w.errorText) || 'the TV refused the change' };
    const now = await readFlags();
    if (!(now && now[key] === !!on)) return { ok: false, error: 'the TV accepted the change without applying it' };
    log('consent', key, '->', on, plan.changed.length > 1 ? '(with ' + (plan.changed.length - 1) + ' sharing the agreement)' : '');
    return { ok: true, key: key, enabled: !!on, changed: true, alsoChanged: plan.changed.length - 1 };
  }

  // The consent flags the ACR client reads, found by name in its binary (they differ by firmware).
  let acrKeys = null;
  function acrConsentKeys() {
    if (acrKeys) return acrKeys;
    let text = '';
    try { text = fs.readFileSync(F.acrBinary).toString('binary'); } catch (e) { /* unreadable */ }
    const found = ['acrAllowed', 'acrOnAllowed'].filter(function (k) { return text.indexOf(k) >= 0; });
    acrKeys = found.length ? found : ['acrAllowed'];
    return acrKeys;
  }
  async function readLivePlus() {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'option', keys: ['livePlus'] });
    const v = r && r.settings && r.settings.livePlus;
    return v === undefined || v === null ? null : String(v).toLowerCase() === 'on';
  }
  // ACR off: Live Plus, and whichever consent flags this firmware's ACR client names
  async function setAcr(on) {
    const steps = [];
    if ((await readLivePlus()) !== null) {
      const r = await luna('luna://com.webos.settingsservice/setSystemSettings', { category: 'option', settings: { livePlus: on ? 'on' : 'off' } });
      steps.push({ step: 'Live Plus', ok: !!(r && r.returnValue) });
    }
    const flags = await readFlags();
    for (const key of acrConsentKeys()) {
      if (!flags || !Object.prototype.hasOwnProperty.call(flags, key)) continue;
      const r = await setConsent(key, !!on);
      steps.push({ step: key, ok: r.ok, error: r.error });
    }
    // remembered: Live Plus is switched off again if the TV turns it back on (a firmware update, a setup screen)
    const holds = readJSON(F.holds, {});
    if (on) delete holds.acr; else holds.acr = true;
    writeJSON(F.holds, holds);
    return { ok: steps.length > 0 && steps.every(function (s) { return s.ok; }), steps: steps };
  }

  async function readLmt() {
    const r = await luna('luna://com.webos.settingsservice/getSystemSettings', { category: 'general', keys: ['lmt'] });
    const v = r && r.settings && r.settings.lmt;
    return v === undefined || v === null ? null : String(v).toLowerCase() === 'on';
  }
  async function setLimitTracking(on) {
    if ((await readLmt()) === null) return { ok: false, error: 'This TV has no Limit ad tracking setting' };
    const r = await luna('luna://com.webos.settingsservice/setSystemSettings', { category: 'general', settings: { lmt: on ? 'on' : 'off' } });
    if (!r || r.returnValue !== true) return { ok: false, error: 'the TV would not change it' };
    const now = await readLmt();
    return now === !!on ? { ok: true, limitTracking: now } : { ok: false, error: 'the setting did not take' };
  }
  async function resetAdId() {
    const cmds = await psCommands();
    if (wouldStart('com.webos.service.admanager', cmds)) return { ok: false, error: 'LG\'s advertising service is not running, and this would start it' };
    const r = await luna('luna://com.webos.service.admanager/resetIFA', {});
    return { ok: !!(r && r.returnValue !== false) };
  }

  /* ---------------- LG's ad and diagnostics settings ---------------- */
  async function readLgSettings() {
    const byCat = {}, out = [];
    // Whole categories (an absent key can fail a keyed call), asked together: one after another they took most of a second each.
    const cats = LG_ROWS.map(function (r) { return r.category; }).filter(function (c, i, a) { return a.indexOf(c) === i; });
    const answers = await Promise.all(cats.map(function (c) { return luna('luna://com.webos.settingsservice/getSystemSettings', { category: c }); }));
    cats.forEach(function (c, i) { const r = answers[i]; byCat[c] = r && r.returnValue !== false && r.settings ? r.settings : null; });
    for (const row of LG_ROWS) {
      const s = byCat[row.category];
      if (!s || !(row.key in s)) continue;   // the TV does not have this setting
      out.push({ id: row.id, section: row.section, title: row.title, desc: row.desc, on: String(s[row.key]) === String(row.on) });
    }
    return out;
  }
  async function setLgSetting(id, on) {
    const row = LG_ROWS.filter(function (r) { return r.id === id; })[0];
    if (!row) return { ok: false, error: 'unknown setting ' + id };
    const settings = {}; settings[row.key] = on ? row.on : row.off;
    const r = await luna('luna://com.webos.settingsservice/setSystemSettings', { category: row.category, settings: settings });
    if (!r || r.returnValue !== true) return { ok: false, error: 'the TV would not change it' };
    // Remember an "off": some TVs switch these back on at each start (uploads) or after updates (ads); they are put back
    const holds = readJSON(F.holds, {});
    if (on) delete holds[id]; else holds[id] = true;
    writeJSON(F.holds, holds);
    return { ok: true, id: id, on: !!on };
  }
  async function reapplyHolds() {
    const holds = readJSON(F.holds, {}), ids = Object.keys(holds);
    if (!ids.length) return;
    const now = await readLgSettings();
    for (const s of now) {
      if (holds[s.id] && s.on) { log('putting', s.id, 'back to off'); await setLgSetting(s.id, false); }
    }
    if (holds.acr && (await readLivePlus()) === true) { log('Live Plus came back on: switching it off'); await setAcr(false); }
  }

  /* ---------------- everything at once ---------------- */
  /* The questions are independent, so they are asked together (2026-12-21: one after another they took 3.3 to 5.4 s on a
     busy C4, and the screen gave up with "needs the backend"). Answers are the same as before. */
  async function status() {
    const groups = loadGroups();
    const cmdsP = psCommands();
    const acrP = cmdsP.then(function (cmds) { return askIfRunning('com.webos.service.acr', cmds, 'luna://com.webos.service.acr/getACRSolutionStatus'); });
    const parts = await Promise.all([cmdsP, readFlags(), readLivePlus(), acrP, readLmt(), readLgSettings(), removableList()]);
    const cmds = parts[0], flags = parts[1], acr = parts[3];
    const out = { adblock: adblockInfo(), consent: { available: !!flags, rows: consentRows(flags, groups), groups: GROUP_NAMES } };
    const acrRunning = !!(cmds['/usr/sbin/acr2'] || cmds.acr2);
    out.acr = { livePlus: parts[2], running: acrRunning, keys: acrConsentKeys() };
    out.acr.consentOn = acrConsentKeys().some(function (k) { return flags && flags[k] === true; });
    out.acr.active = !!(acr && acr.ACRSolutionStatus);
    out.acr.on = out.acr.livePlus === true || out.acr.consentOn || out.acr.active;
    out.limitTracking = parts[4];
    out.lgSettings = parts[5];
    out.services = services ? services.list() : [];
    out.removable = parts[6];
    out.lgChannelsBlocked = !!extras().lgChannels;
    return out;
  }

  // Switches off what tracks you, leaving voice, LG Channels and the Content Store alone. Each step is reported.
  async function lockdown() {
    const steps = [];
    const note = function (name, r) { steps.push({ step: name, ok: !!(r && r.ok), error: r && r.error }); };
    note('Ad & telemetry blocker', await setAdBlock('ads'));
    const acr = await setAcr(false); note('Screen recognition (ACR)', acr);
    const groups = loadGroups(), flags = await readFlags();
    for (const row of consentRows(flags, groups)) {
      if (!row.enabled || !row.settable || CONSENT_KEEP[row.key]) continue;
      note(row.label, await setConsent(row.key, false));
    }
    note('Limit ad tracking', await setLimitTracking(true));
    for (const s of await readLgSettings()) { if (s.on) note(s.title, await setLgSetting(s.id, false)); }
    if (services) for (const r of await services.applyRecommended()) note(r.title, r);
    return { ok: steps.every(function (s) { return s.ok; }), steps: steps };
  }

  async function act(b) {
    switch (b && b.action) {
      case 'adblock': return setAdBlock(b.mode);
      case 'acr': return setAcr(!!b.on);
      case 'consent': return setConsent(b.key, !!b.on);
      case 'limitAdTracking': return setLimitTracking(!!b.on);
      case 'resetAdId': return resetAdId();
      case 'lgSetting': return setLgSetting(b.id, !!b.on);
      case 'service': return services ? services.set(b.id, !!b.on) : { ok: false, error: 'no services module' };
      case 'servicesRecommended': {
        if (!services) return { ok: false, error: 'no services module' };
        const steps = await services.applyRecommended();
        return { ok: steps.every(function (s) { return s.ok; }), steps: steps };
      }
      case 'removeApp': return setAppRemoved(b.id, b.removed !== false);
      case 'removeGroup': {
        const steps = await removeGroup(String(b.group || ''), b.removed !== false);
        return { ok: steps.every(function (s) { return s.ok; }), steps: steps };
      }
      case 'lgChannels': return setLgChannelsBlocked(b.on !== false);
      case 'lockdown': return lockdown();
      default: return { ok: false, error: 'unknown action' };
    }
  }

  // aurorad: put the table back right away, keep app sandboxes in step, and keep the upload settings off
  /* LG ads and tips are held off by default (the owner, 2026-12-21: "block that as well"). Each id is seeded once, so
     showing one again later is respected; privacy-defaults.json remembers what was seeded. */
  function seedHolds() {
    const ids = (opts.defaultHolds || []).filter(function (id) { return LG_ROWS.some(function (r) { return r.id === id; }); });
    if (!ids.length) return [];
    const markFile = path.join(base, 'privacy-defaults.json'), done = readJSON(markFile, []);
    const seeded = Array.isArray(done) ? done : [];
    const todo = ids.filter(function (id) { return seeded.indexOf(id) < 0; });
    if (!todo.length) return [];
    const holds = readJSON(F.holds, {});
    todo.forEach(function (id) { holds[id] = true; });
    writeJSON(F.holds, holds);
    writeJSON(markFile, seeded.concat(todo));
    log('held off by default:', todo.join(', '));
    return todo;
  }
  function start() {
    if (seedHolds().length) setTimeout(function () { reapplyHolds().catch(function () {}); }, 20000);
    applyHosts().then(function (r) { log('ad & telemetry blocker:', JSON.stringify(r)); });
    startJailSync();
    learnCountry().catch(function () {});
    // In the same order as the viewer's changes, never half way through one.
    const again = function () { acting = acting.then(reapplyHolds).then(reapplyRemoved).catch(function () {}); };
    setTimeout(again, 90000);
    const t = setInterval(again, 30 * 60000);
    if (t.unref) t.unref();
  }

  // One change at a time, in the order they arrive (a second lockdown waits for the first instead of repeating it at once).
  let acting = Promise.resolve();
  function actInOrder(b) { const next = acting.then(function () { return act(b); }); acting = next.catch(function () {}); return next; }
  return { start: start, seedHolds: seedHolds, stopJailSync: stopJailSync, status: status, act: actInOrder, lockdown: lockdown, applyHosts: applyHosts, setAdBlock: setAdBlock,
    adblockInfo: adblockInfo, tableText: tableText, setConsent: setConsent, setAcr: setAcr, setLimitTracking: setLimitTracking,
    setLgSetting: setLgSetting, readLgSettings: readLgSettings, resetAdId: resetAdId, syncJails: syncJails, learnCountry: learnCountry,
    setAppRemoved: setAppRemoved, removeGroup: removeGroup, removableList: removableList, setLgChannelsBlocked: setLgChannelsBlocked };
}

module.exports = create;
// Everything scarletd (Rust) needs as data; scarletd/tables.cjs writes it to scarletd/tables.json.
const TABLES = { ads: ADS, regional: REGIONAL, extraAcr: EXTRA_ACR, regionPrefixes: REGION_PREFIXES, fallbackCountries: FALLBACK_COUNTRIES,
  lgChannels: LG_CHANNELS, lgChannelsRegional: LG_CHANNELS_REGIONAL, removable: REMOVABLE, consent: CONSENT, consentLocked: Object.keys(CONSENT_LOCKED),
  consentHidden: Object.keys(CONSENT_HIDDEN), consentByDocument: CONSENT_BY_DOCUMENT, groupNames: GROUP_NAMES, lgRows: LG_ROWS, begin: BEGIN, end: END, consentKeep: Object.keys(CONSENT_KEEP) };
create.pure = { tables: TABLES, ADS: ADS, REGIONAL: REGIONAL, isClockName: isClockName, BEGIN: BEGIN, END: END, withPrefixes: withPrefixes, adsList: adsList, parseCustom: parseCustom,
  foreignLines: foreignLines, buildTable: buildTable, managed: managed, planConsent: planConsent, groupsFromEula: groupsFromEula,
  consentRows: consentRows, consentSettable: consentSettable, LG_ROWS: LG_ROWS, CONSENT: CONSENT, REMOVABLE: REMOVABLE, NEVER_REMOVE: NEVER_REMOVE,
  LG_CHANNELS: LG_CHANNELS };

/* ------------------------------------------------------------------ command line, on the TV as root */
if (require.main === module) {
  const cmd = process.argv[2] || 'status';
  let services = null;
  try { services = require('./services')({}); } catch (e) { /* the blocker works without it */ }
  const p = create({ services: services });
  (async function () {
    if (cmd === 'boot') {   // from the boot script: table and app sandboxes once, then exit
      const r = await p.applyHosts();
      console.log('ad & telemetry blocker:', JSON.stringify(r));
      process.exit(r.ok ? 0 : 1);
    } else if (cmd === 'table') {
      process.stdout.write(p.tableText(process.argv[3] === 'off' ? 'off' : 'ads'));
    } else if (cmd === 'block') {   // just our block, for the static fallback file
      const t = p.tableText('ads'), a = t.indexOf(create.pure.BEGIN), b = t.indexOf(create.pure.END);
      process.stdout.write(a >= 0 && b > a ? t.slice(a, b + create.pure.END.length) + '\n' : '');
    } else if (cmd === 'adblock') {
      console.log(JSON.stringify(await p.setAdBlock(process.argv[3])));
    } else if (cmd === 'lockdown') {
      console.log(JSON.stringify(await p.lockdown(), null, 2));
    } else {
      console.log(JSON.stringify(await p.status(), null, 2));
    }
    process.exit(0);
  })().catch(function (e) { console.error(e && e.stack || e); process.exit(1); });
}
