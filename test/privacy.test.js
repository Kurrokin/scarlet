'use strict';
// Tests for tv/privacy.js and tv/services.js, against an in-memory filesystem and a fake settings service.
// Run on the TV (or anywhere with Node):  node test/privacy.test.js
const assert = require('assert');
const createPrivacy = require('../tv/privacy');
const createServices = require('../tv/services');
const P = createPrivacy.pure;

const tests = [];
function test(name, fn) { tests.push([name, fn]); }

/* ---------------- an in-memory filesystem, just enough for the two modules ---------------- */
function memfs(initial) {
  const files = Object.assign({}, initial), links = {}, dirs = { '/': 1 };
  function err(code, p) { const e = new Error(code + ': ' + p); e.code = code; return e; }
  const kids = function (dir) {
    dir = dir.replace(/\/$/, '');
    const out = {};
    Object.keys(files).concat(Object.keys(links), Object.keys(dirs)).forEach(function (f) {
      if (f.indexOf(dir + '/') === 0 && f.length > dir.length + 1) out[f.slice(dir.length + 1).split('/')[0]] = 1;
    });
    return Object.keys(out);
  };
  return {
    files: files, links: links,
    readFileSync: function (p) { if (p in files) return files[p]; throw err('ENOENT', p); },
    writeFileSync: function (p, t) { files[p] = String(t); },
    existsSync: function (p) { return p in files || p in links || p in dirs || kids(p).length > 0; },
    mkdirSync: function (p) { dirs[p] = 1; },
    readdirSync: function (p) { const k = kids(p); if (!k.length && !(p in dirs)) throw err('ENOENT', p); return k; },
    lstatSync: function (p) { if (!(p in files) && !(p in links)) throw err('ENOENT', p); return { isFile: function () { return p in files; }, mode: 0o644 }; },
    readlinkSync: function (p) { if (p in links) return links[p]; throw err('EINVAL', p); },
    symlinkSync: function (target, p) { links[p] = target; },
    unlinkSync: function (p) { delete files[p]; delete links[p]; },
    openSync: function (p) { files[p] = ''; return p; },
    writeSync: function (fd, buf) { files[fd] += buf.s !== undefined ? buf.s : buf.toString(); return 1; },
    fchmodSync: function () {}, closeSync: function () {},
    renameSync: function (a, b) { files[b] = files[a]; delete files[a]; }
  };
}
const path = require('path').posix;

/* ---------------- pure functions ---------------- */
test('LG ads and tips are held off by default once, and showing one again is respected', async function () {
  const t = setup({ opts: { defaultHolds: ['homePromotion', 'aiSettingsNudge', 'notARow'] } });
  assert.deepStrictEqual(t.p.seedHolds(), ['homePromotion', 'aiSettingsNudge']);
  assert.deepStrictEqual(JSON.parse(t.fs.readFileSync('/data/privacy-holds.json', 'utf8')), { homePromotion: true, aiSettingsNudge: true });
  assert.deepStrictEqual(t.p.seedHolds(), [], 'seeded once');
  assert.deepStrictEqual((await t.p.setLgSetting('homePromotion', true)).ok, true);
  assert.deepStrictEqual(t.p.seedHolds(), [], 'a later "show" is not overruled');
  assert.deepStrictEqual(JSON.parse(t.fs.readFileSync('/data/privacy-holds.json', 'utf8')), { aiSettingsNudge: true });
});
test('status asks the TV its questions together and answers as before', async function () {
  const t = setup();
  let inFlight = 0, most = 0;
  const luna = t.tv.luna;
  const slow = setup({ opts: { luna: async function (uri, params) { inFlight++; most = Math.max(most, inFlight); await new Promise(r => setTimeout(r, 5)); try { return await luna(uri, params); } finally { inFlight--; } } } });
  const st = await slow.p.status();
  assert.ok(most >= 3, 'several LG questions in flight at once (' + most + ')');
  assert.strictEqual(st.lgSettings.find(r => r.id === 'homePromotion').on, true);
  assert.strictEqual(st.limitTracking, false);
  assert.ok(Array.isArray(st.removable));
});

test('block list: names, regional variants, no duplicates', function () {
  const l = P.adsList('');
  ['alphonso.tv', 'acr.alphonso.tv', 'tkacrs.alphonso.tv', 'prov-lg.alphonso.tv', 'lgsmartad.com', 'rone-tv-eic.lge.com',
    'us.info.lgsmartad.com', 'de.ad.lgsmartad.com', 'br.ad.lgsmartad.com', 'eu7.info.lgsmartad.com', 'aic.cdpbeacon.lgtvcommon.com'
  ].forEach(function (n) { assert.ok(l.indexOf(n) >= 0, 'missing ' + n); });
  assert.strictEqual(l.length, new Set(l).size);
  assert.ok(l.length > 150 && l.length < 600, 'unexpected size ' + l.length);
});
test('block list: the TV\'s country picks the country prefixes', function () {
  const gb = P.adsList('gb');
  assert.ok(gb.indexOf('gb.info.lgsmartad.com') >= 0);
  assert.ok(gb.indexOf('us.info.lgsmartad.com') < 0, 'other countries are not blocked once the country is known');
  assert.ok(gb.indexOf('eu.info.lgsmartad.com') >= 0, 'macro-regions always are');
});
test('block list: LG platform servers (store, account, clock source) are not in it', function () {
  const l = P.adsList('');
  ['nextlgsdp.com', 'us.nextlgsdp.com', 'gb.nextlgsdp.com', 'tv.wiselg.com', 'app.lgwebostv.com', 'lgthinq.com', 'ngfts.lge.com',
    'snu.lge.com', 'lgtvsdp.com', 'us.lgtvsdp.com', 'config.lgtvsdp.com'].forEach(function (n) {
    assert.ok(l.indexOf(n) < 0, n + ' must not be blocked');
  });
  // nothing under the domains the TV's clock comes from, not even a report-upload name that Glasshouse blocks after the clock is valid
  assert.ok(l.every(function (n) { return !/(^|\.)(nextlgsdp\.com|tv\.wiselg\.com)$/.test(n); }));
  assert.ok(l.indexOf('rdx2.lgtvsdp.com') >= 0, 'report hosts outside the clock domains are still blocked');
});
test('custom list: names under the clock domains are ignored', async function () {
  const s = setup({ files: { '/data/hosts-custom.txt': '0.0.0.0 us.nextlgsdp.com\n0.0.0.0 ok.example.com\n' } });
  await s.p.applyHosts('ads');
  const t = s.fs.files['/tmp/aurora-hosts'];
  assert.ok(t.indexOf('ok.example.com') >= 0 && t.indexOf('us.nextlgsdp.com') < 0);
});
test('parseCustom: hosts files, plain lists, redirects and prose', function () {
  const r = P.parseCustom('# comment\n0.0.0.0 ads.example.com tracker.example.net\n127.0.0.1 localhost\n10.0.0.5 redirected.example.com\n' +
    'plain.example.org\nthis is a sentence\n:: v6.example.com\nthe\n');
  assert.deepStrictEqual(r.names, ['ads.example.com', 'tracker.example.net', 'plain.example.org', 'v6.example.com']);
  assert.strictEqual(r.skipped, 2);   // the redirect and the sentence
});
test('foreignLines: keeps other tools\' lines, drops our block (this version\'s and v1\'s)', function () {
  const hbc = '# webosbrew startup script\n127.0.0.1\tlocalhost\n::1 localhost\n127.0.0.1 snu.lge.com\n';
  const now = hbc + '\n' + P.BEGIN + '\n0.0.0.0\tads.x\n::\tads.x\n' + P.END + '\n';
  assert.deepStrictEqual(P.foreignLines(now), P.foreignLines(hbc));
  assert.ok(P.foreignLines(hbc).indexOf('127.0.0.1 snu.lge.com') >= 0, 'the Homebrew Channel\'s update block must survive');
  const v1 = hbc + '# aurora-block : LG ACR\n# comment in v1\n0.0.0.0 alphonso.tv\n0.0.0.0 acr.alphonso.tv\n';
  assert.deepStrictEqual(P.foreignLines(v1), P.foreignLines(hbc));
});
test('buildTable: both address families, markers, localhost, and it reads back as itself', function () {
  const names = ['a.example.com', 'b.example.com'], foreign = ['127.0.0.1 snu.lge.com'];
  const t = P.buildTable(names, foreign);
  assert.ok(/127\.0\.0\.1\s+localhost/.test(t), 'adds localhost when missing');
  assert.ok(t.indexOf('0.0.0.0\ta.example.com') >= 0 && t.indexOf('::\ta.example.com') >= 0);
  assert.ok(t.indexOf(P.BEGIN) >= 0 && t.indexOf(P.END) > t.indexOf(P.BEGIN));
  assert.ok(P.managed(t));
  assert.deepStrictEqual(P.foreignLines(t).filter(function (l) { return !/localhost/.test(l); }), foreign);
  assert.strictEqual(P.buildTable([], foreign).indexOf(P.BEGIN), -1, 'no block when off');
  assert.ok(!P.managed(P.buildTable([], foreign)));
});
test('planConsent: withdrawing an agreement switches off every flag that rests on it', function () {
  const groups = { acrAllowed: ['S_ACR'], acrAdAllowed: ['S_ACR'], customAdAllowed: ['S_ADS'], generalTermsAllowed: ['S_TERMS'] };
  const eln = { eulaList: [{ id: 'S_ACR', accepted: true }, { id: 'S_ADS', accepted: true }, { id: 'S_TERMS', accepted: true }] };
  const flags = { acrAllowed: true, acrAdAllowed: true, customAdAllowed: true, generalTermsAllowed: true };
  const plan = P.planConsent('acrAllowed', false, flags, eln, groups);
  assert.strictEqual(plan.flags.acrAllowed, false);
  assert.strictEqual(plan.flags.acrAdAllowed, false, 'shares the agreement');
  assert.strictEqual(plan.flags.customAdAllowed, true, 'unrelated flag untouched');
  assert.strictEqual(plan.flags.generalTermsAllowed, true, 'locked terms untouched');
  assert.strictEqual(plan.docs.eulaList[0].accepted, false);
  assert.strictEqual(plan.docs.eulaList[2].accepted, true);
  assert.strictEqual(plan.changed.length, 2);
  assert.strictEqual(JSON.stringify(eln).indexOf('false'), -1, 'the input is not modified');
});
test('planConsent: an agreement a locked flag still needs is kept', function () {
  const groups = { acrAllowed: ['S_TERMS'], generalTermsAllowed: ['S_TERMS'] };
  const eln = { eulaList: [{ id: 'S_TERMS', accepted: true }] };
  const plan = P.planConsent('acrAllowed', false, { acrAllowed: true, generalTermsAllowed: true }, eln, groups);
  assert.strictEqual(plan.docs.eulaList[0].accepted, true);
  assert.strictEqual(plan.flags.generalTermsAllowed, true);
});
test('consentRows: hidden and locked flags are not changeable, unnamed ones show only while on', function () {
  const rows = P.consentRows({ acrAllowed: true, chpAllowed: true, generalTermsAllowed: true, additional3Allowed: false, additional4Allowed: true, notAFlag: 3 },
    { additional4Allowed: ['S_DPA'] });
  const by = {}; rows.forEach(function (r) { by[r.key] = r; });
  assert.ok(by.acrAllowed && by.acrAllowed.settable && by.acrAllowed.enabled);
  assert.ok(!by.chpAllowed, 'chpAllowed is hidden');
  assert.ok(by.generalTermsAllowed && !by.generalTermsAllowed.settable);
  assert.ok(!by.additional3Allowed, 'an unnamed flag that is off says nothing');
  assert.strictEqual(by.additional4Allowed.label, 'Sharing viewing data with data partners', 'named by its agreement');
});
test('LG settings table: every row has a category, key and both values', function () {
  P.LG_ROWS.forEach(function (r) { assert.ok(r.id && r.category && r.key && r.on !== undefined && r.off !== undefined && r.title, r.id); });
  assert.ok(P.LG_ROWS.filter(function (r) { return r.section === 'uploads'; }).every(function (r) { return r.hold; }), 'uploads are held off');
});

/* ---------------- the module, with a fake TV ---------------- */
function fakeTv(opts) {
  opts = opts || {};
  const calls = [], runs = [];
  const state = {
    eulaStatus: Object.assign({ acrAllowed: true, acrOnAllowed: true, customAdAllowed: true, generalTermsAllowed: true }, opts.flags || {}),
    livePlus: 'on', lmt: 'off', general: { screenSaverAd: 'on', homePromotion: 'on', aiNudge: 'off', aiSettingsNudge: 'on' }, option: { dbgLogUpload: true, faultLogUpload: true, livePlus: 'on' },
    other: { contentRecommendation: 'on' }
  };
  const eln = { eulaList: [{ id: 'S_ACR', accepted: true }, { id: 'S_ADS', accepted: true }, { id: 'S_TERMS', accepted: true }] };
  async function luna(uri, params) {
    calls.push([uri, params]);
    const m = uri.split('/').pop();
    if (m === 'getSystemSettings') {
      if (params.keys && params.keys[0] === 'eulaStatus') return { returnValue: true, settings: { eulaStatus: state.eulaStatus } };
      if (params.keys && params.keys[0] === 'eulaInfoNetwork') return { returnValue: true, settings: { eulaInfoNetwork: eln } };
      if (params.category === 'option' && params.keys) return { returnValue: true, settings: { livePlus: state.livePlus } };
      if (params.category === 'general' && params.keys) return { returnValue: true, settings: { lmt: state.lmt } };
      if (params.category === 'general') return { returnValue: true, settings: state.general };
      if (params.category === 'option') return { returnValue: true, settings: state.option };
      if (params.category === 'other') return { returnValue: true, settings: state.other };
    }
    if (m === 'setSystemSettings') {
      if (params.settings && params.settings.eulaStatus) { state.eulaStatus = params.settings.eulaStatus; return { returnValue: true }; }
      if (params.category === 'option' && 'livePlus' in params.settings) state.livePlus = params.settings.livePlus;
      else if (params.category === 'general' && 'lmt' in params.settings) state.lmt = params.settings.lmt;
      else if (state[params.category]) Object.assign(state[params.category], params.settings);
      return { returnValue: true };
    }
    if (m === 'getACRSolutionStatus') return { returnValue: true, ACRSolutionStatus: false };
    return { returnValue: false };
  }
  return { luna: luna, calls: calls, runs: runs, state: state, eln: eln };
}
const GROUPS_JSON = JSON.stringify({ eulaMappingList: { eulaInfo: [
  { settingKey: 'acrAllowed', mandatory: ['S_ACR'] }, { settingKey: 'acrOnAllowed', mandatory: ['S_ACR'] },
  { settingKey: 'customAdAllowed', mandatory: ['S_ADS'] }, { settingKey: 'generalTermsAllowed', mandatory: ['S_TERMS'] }] } });
function setup(extra) {
  const tv = fakeTv(extra);
  const fs = memfs(Object.assign({
    '/etc/hosts': '# webosbrew startup script\n127.0.0.1\tlocalhost\n127.0.0.1\tsnu.lge.com\n',
    '/proc/self/mountinfo': '', '/var/palm/license/eulaInfoNetwork.json': GROUPS_JSON, '/usr/sbin/acr2': 'xx acrAllowed yy acrOnAllowed zz'
  }, (extra && extra.files) || {}));
  fs.mkdirSync('/data'); fs.mkdirSync('/var/palm/jail');
  const runs = [];
  const p = createPrivacy(Object.assign({ fs: fs, path: path, base: '/data', luna: tv.luna, log: function () {}, hostsFile: '/etc/hosts', tableFile: '/tmp/aurora-hosts',
    mountinfo: '/proc/self/mountinfo', jailRoot: '/var/palm/jail', busDir: '/dbus',
    run: async function (cmd, args) { runs.push([cmd].concat(args)); return { err: null, stdout: (extra && extra.ps) || '' }; } }, (extra && extra.opts) || {}));
  return { p: p, fs: fs, tv: tv, runs: runs };
}

test('applyHosts: writes the table, mounts it once, keeps the Homebrew Channel lines', async function () {
  const s = setup();
  const r = await s.p.applyHosts('ads');
  assert.strictEqual(r.ok, true);
  const table = s.fs.files['/tmp/aurora-hosts'];
  assert.ok(table.indexOf('0.0.0.0\talphonso.tv') >= 0 && table.indexOf('127.0.0.1\tsnu.lge.com') >= 0);
  assert.strictEqual(s.runs.filter(function (x) { return x[0] === '/bin/mount' && x[1] === '--bind'; }).length, 1);
  assert.deepStrictEqual(s.runs.filter(function (x) { return x[1] === '--bind'; })[0], ['/bin/mount', '--bind', '/tmp/aurora-hosts', '/etc/hosts']);
});
test('applyHosts: already mounted from our table -> written in place, not mounted again', async function () {
  const s = setup({ files: { '/proc/self/mountinfo': '41 30 0:35 /aurora-hosts /etc/hosts rw - tmpfs tmpfs rw\n' } });
  await s.p.applyHosts('ads');
  assert.strictEqual(s.runs.filter(function (x) { return x[1] === '--bind'; }).length, 0);
  assert.ok(s.fs.files['/tmp/aurora-hosts'].indexOf(P.BEGIN) >= 0);
});
test('applyHosts: replaces the v1 block instead of stacking on it', async function () {
  const s = setup({ files: { '/etc/hosts': '127.0.0.1 localhost\n127.0.0.1 snu.lge.com\n# aurora-block : v1\n0.0.0.0 alphonso.tv\n0.0.0.0 old.example\n' } });
  await s.p.applyHosts('ads');
  const t = s.fs.files['/tmp/aurora-hosts'];
  assert.ok(t.indexOf('old.example') < 0 && t.indexOf('# aurora-block : v1') < 0);
  assert.strictEqual(t.split('0.0.0.0\talphonso.tv').length - 1, 1);
});
test('setAdBlock off: no block in the table, the choice survives', async function () {
  const s = setup();
  await s.p.applyHosts('ads');
  const r = await s.p.setAdBlock('off');
  assert.strictEqual(r.ok, true);
  assert.strictEqual(s.fs.files['/data/adblock.mode'].trim(), 'off');
  assert.strictEqual(s.fs.files['/tmp/aurora-hosts'].indexOf(P.BEGIN), -1);
  assert.strictEqual((await s.p.setAdBlock('everything')).ok, false);
  assert.strictEqual(s.p.adblockInfo().mode, 'off');
});
test('custom list: added to the table, redirects ignored', async function () {
  const s = setup({ files: { '/data/hosts-custom.txt': '0.0.0.0 my-tracker.example.com\n192.168.1.9 nas.example.com\n' } });
  await s.p.applyHosts('ads');
  const t = s.fs.files['/tmp/aurora-hosts'];
  assert.ok(t.indexOf('my-tracker.example.com') >= 0 && t.indexOf('nas.example.com') < 0);
  assert.strictEqual(s.p.adblockInfo().custom, 1);
  assert.strictEqual(s.p.adblockInfo().customSkipped, 1);
});
test('app sandboxes: a stale copy is replaced; with the blocker off only our own copies are', function () {
  const s = setup();
  const fresh = P.buildTable(['x.example.com'], ['127.0.0.1 localhost']);
  s.fs.files['/var/palm/jail/com.webos.chromecast/etc/hosts'] = '127.0.0.1 localhost\n';
  s.fs.files['/var/palm/jail/other.app/etc/hosts'] = fresh;
  s.fs.files['/var/palm/jail/bad id/etc/hosts'] = 'x';
  assert.strictEqual(s.p.syncJails(fresh, true).updated, 1);
  assert.strictEqual(s.fs.files['/var/palm/jail/com.webos.chromecast/etc/hosts'], fresh);
  const clean = P.buildTable([], ['127.0.0.1 localhost']);
  s.fs.files['/var/palm/jail/third.app/etc/hosts'] = '127.0.0.1 localhost\n# LG original\n';
  s.p.syncJails(clean, false);
  assert.strictEqual(s.fs.files['/var/palm/jail/third.app/etc/hosts'], '127.0.0.1 localhost\n# LG original\n', 'LG\'s own copy is left alone');
  assert.strictEqual(s.fs.files['/var/palm/jail/other.app/etc/hosts'], clean, 'our copy is cleaned');
  assert.strictEqual(s.fs.files['/var/palm/jail/bad id/etc/hosts'], 'x');
});
test('status: the folder webOS really uses says the ACR client would start, so it is not asked', async function () {
  const s = setup({ opts: { busDir: undefined }, ps: '/usr/sbin/otherthing\n', files: {
    '/usr/share/luna-service2/services.d/com.webos.service.acr.service': '[D-BUS Service]\nName=com.webos.service.acr;\nExec=/usr/sbin/acr2\nType=dynamic\n' } });
  await s.p.status();
  assert.strictEqual(s.tv.calls.filter(function (c) { return JSON.stringify(c).indexOf('getACRSolutionStatus') >= 0; }).length, 0);
});
test('unchanged jail copies skip reads and recheck after replacement or a policy change', function () {
  const s = setup(), path = '/var/palm/jail/other.app/etc/hosts';
  const fresh = P.buildTable(['x.example.com'], ['127.0.0.1 localhost']);
  const stat = s.fs.lstatSync, read = s.fs.readFileSync;
  let ino = 10, reads = 0;
  s.fs.files[path] = fresh;
  s.fs.lstatSync = p => Object.assign(stat(p), { dev: 1, ino, size: fresh.length, mtimeMs: 1, ctimeMs: 1 });
  s.fs.readFileSync = p => { if (p === path) reads++; return read(p); };
  s.p.syncJails(fresh, true);
  s.p.syncJails(fresh, true);
  assert.strictEqual(reads, 1);
  ino++;
  s.fs.files[path] = fresh.replace('x.example', 'y.example');
  assert.strictEqual(s.p.syncJails(fresh, true).updated, 1);
  s.p.syncJails(fresh, true);
  assert.strictEqual(s.p.syncJails('127.0.0.1 localhost\n', false).updated, 1);
});
test('setConsent: switches the flag off together with the ones sharing its agreement', async function () {
  const s = setup();
  const r = await s.p.setConsent('acrAllowed', false);
  assert.strictEqual(r.ok, true);
  assert.strictEqual(s.tv.state.eulaStatus.acrAllowed, false);
  assert.strictEqual(s.tv.state.eulaStatus.acrOnAllowed, false, 'same agreement');
  assert.strictEqual(s.tv.state.eulaStatus.customAdAllowed, true);
  assert.strictEqual((await s.p.setConsent('generalTermsAllowed', false)).ok, false, 'terms are never written');
  assert.strictEqual((await s.p.setConsent('noSuchAllowed', false)).ok, false);
});
test('setAcr(off): Live Plus and both consent flags the ACR client names', async function () {
  const s = setup();
  const r = await s.p.setAcr(false);
  assert.strictEqual(r.ok, true, JSON.stringify(r));
  assert.strictEqual(s.tv.state.livePlus, 'off');
  assert.strictEqual(s.tv.state.eulaStatus.acrAllowed, false);
});
test('setLimitTracking: only where the TV has the setting', async function () {
  const s = setup();
  assert.deepStrictEqual(await s.p.setLimitTracking(true), { ok: true, limitTracking: true });
  const none = setup();
  const orig = none.tv.luna;
  const p2 = createPrivacy({ fs: none.fs, path: path, base: '/data', log: function () {}, run: async function () { return { err: null, stdout: '' }; },
    luna: async function (u, params) { if (params && params.keys && params.keys[0] === 'lmt') return { returnValue: true, settings: {} }; return orig(u, params); } });
  assert.strictEqual((await p2.setLimitTracking(true)).ok, false);
});
test('LG ad and upload settings: only the ones this TV has; uploads are remembered as held off', async function () {
  const s = setup();
  const rows = await s.p.readLgSettings();
  const ids = rows.map(function (r) { return r.id; });
  assert.ok(ids.indexOf('screenSaverAd') >= 0 && ids.indexOf('dbgLogUpload') >= 0);
  assert.ok(ids.indexOf('livePromotion') < 0, 'this fake TV has no livePromotion');
  assert.strictEqual((await s.p.setLgSetting('screenSaverAd', false)).ok, true);
  assert.strictEqual(s.tv.state.general.screenSaverAd, 'off');
  await s.p.setLgSetting('dbgLogUpload', false);
  assert.strictEqual(s.tv.state.option.dbgLogUpload, false, 'stored as a boolean');
  assert.ok(JSON.parse(s.fs.files['/data/privacy-holds.json']).dbgLogUpload);
  await s.p.setLgSetting('dbgLogUpload', true);
  assert.ok(!JSON.parse(s.fs.files['/data/privacy-holds.json']).dbgLogUpload);
  assert.strictEqual((await s.p.setLgSetting('nope', false)).ok, false);
});
test('status: reports everything, and never wakes a service LG starts on demand', async function () {
  const s = setup({ files: {
    '/dbus/com.webos.service.acr.service': 'Name=com.webos.service.acr;\nExec=/usr/sbin/acr2\nType=dynamic\n' }, ps: '/usr/sbin/otherthing\n' });
  const st = await s.p.status();
  assert.strictEqual(st.acr.livePlus, true);
  assert.strictEqual(st.acr.consentOn, true);
  assert.strictEqual(st.acr.running, false);
  assert.strictEqual(st.acr.on, true);
  assert.strictEqual(st.limitTracking, false);
  assert.ok(st.consent.available && st.consent.rows.length >= 3);
  assert.ok(st.lgSettings.length >= 4);
  assert.ok(!s.tv.calls.some(function (c) { return /getACRSolutionStatus/.test(c[0]); }), 'acr2 is not running, so it must not be asked');
  const running = setup({ files: { '/dbus/com.webos.service.acr.service': 'Name=com.webos.service.acr;\nExec=/usr/sbin/acr2\nType=dynamic\n' }, ps: '/usr/sbin/acr2 --x\n' });
  await running.p.status();
  assert.ok(running.tv.calls.some(function (c) { return /getACRSolutionStatus/.test(c[0]); }), 'it is running, so it can be asked');
});

/* ---------------- background services ---------------- */
function svcSetup(disabled) {
  const fs = memfs({ '/bin/systemctl': '', '/sbin/initctl': '', '/lib/systemd/system/uploadd.service': '', '/etc/init/uploadd.conf': '',
    '/lib/systemd/system/nudge.service': '', '/lib/systemd/system/rdxd.service': '' });
  fs.mkdirSync('/data'); fs.mkdirSync('/proc');
  if (disabled) fs.files['/data/services-disabled.json'] = JSON.stringify(disabled);
  const runs = [];
  const s = createServices({ fs: fs, path: path, base: '/data', log: function () {}, transientDir: '/run/systemd/transient', procRoot: '/proc', killWaitMs: 0,
    run: async function (cmd, args) { runs.push([cmd.split('/').pop()].concat(args)); return null; } });
  return { s: s, fs: fs, runs: runs };
}
test('services: only services this TV has are present; nothing is off by default', function () {
  const x = svcSetup();
  const l = x.s.list(), by = {}; l.forEach(function (r) { by[r.id] = r; });
  assert.ok(by.uploadd.present && by.nudge.present && by.rdxd.present);
  assert.ok(!by.camera.present && !by.contentminer.present);
  assert.ok(l.every(function (r) { return !r.disabled; }));
});
test('services: off masks and stops it, on lets it run again, nothing is deleted', async function () {
  const x = svcSetup();
  const r = await x.s.set('uploadd', false);
  assert.strictEqual(r.ok, true);
  assert.strictEqual(x.fs.links['/run/systemd/transient/uploadd.service'], '/dev/null');
  assert.ok(x.runs.some(function (c) { return c[0] === 'systemctl' && c[1] === 'stop' && c[2] === 'uploadd.service'; }));
  assert.ok(x.runs.some(function (c) { return c[0] === 'initctl' && c[1] === 'stop' && c[2] === 'uploadd'; }));
  assert.deepStrictEqual(JSON.parse(x.fs.files['/data/services-disabled.json']), ['uploadd']);
  assert.ok(x.fs.existsSync('/lib/systemd/system/uploadd.service'), 'the unit file is untouched');
  assert.strictEqual((await x.s.set('uploadd', true)).ok, true);
  assert.ok(!('/run/systemd/transient/uploadd.service' in x.fs.links));
  assert.deepStrictEqual(JSON.parse(x.fs.files['/data/services-disabled.json']), []);
  assert.strictEqual((await x.s.set('camera', false)).ok, false, 'not on this TV');
  assert.strictEqual((await x.s.set('bogus', false)).ok, false);
});
test('services: at boot the held-down services are masked again', async function () {
  const x = svcSetup(['uploadd', 'nudge']);
  assert.deepStrictEqual((await x.s.apply()).sort(), ['nudge', 'uploadd']);
  assert.strictEqual(x.fs.links['/run/systemd/transient/nudge.service'], '/dev/null');
  assert.deepStrictEqual(await x.s.apply(), [], 'already masked and not running: nothing to do');
});
test('services: "recommended" holds down the telemetry ones that exist, and not the RAM savers', async function () {
  const x = svcSetup();
  const r = await x.s.applyRecommended();
  assert.deepStrictEqual(r.map(function (y) { return y.id; }).sort(), ['nudge', 'rdxd', 'uploadd']);
  assert.ok(r.every(function (y) { return y.ok; }));
  assert.ok(createServices.CATALOG.filter(function (c) { return !c.recommended; }).every(function (c) { return ['mycar', 'camera'].indexOf(c.id) >= 0; }));
});
test('lockdown: reports each step, skips voice, and ends with the blocker and ACR off', async function () {
  const s = setup({ flags: { voiceAllowed: true } });
  const withSvc = createPrivacy({ fs: s.fs, path: path, base: '/data', luna: s.tv.luna, log: function () {}, hostsFile: '/etc/hosts', tableFile: '/tmp/aurora-hosts',
    mountinfo: '/proc/self/mountinfo', jailRoot: '/var/palm/jail', busDir: '/dbus', run: async function () { return { err: null, stdout: '' }; },
    services: svcSetup().s });
  s.fs.files['/var/palm/license/eulaInfoNetwork.json'] = JSON.stringify({ eulaMappingList: { eulaInfo: [
    { settingKey: 'acrAllowed', mandatory: ['S_ACR'] }, { settingKey: 'acrOnAllowed', mandatory: ['S_ACR'] },
    { settingKey: 'customAdAllowed', mandatory: ['S_ADS'] }, { settingKey: 'generalTermsAllowed', mandatory: ['S_TERMS'] },
    { settingKey: 'voiceAllowed', mandatory: ['S_VOICE'] }] } });
  s.tv.eln.eulaList.push({ id: 'S_VOICE', accepted: true });
  const r = await withSvc.lockdown();
  const names = r.steps.map(function (x) { return x.step; });
  assert.ok(names.indexOf('Ad & telemetry blocker') >= 0 && names.indexOf('Screen recognition (ACR)') >= 0 && names.indexOf('Limit ad tracking') >= 0);
  assert.strictEqual(s.tv.state.eulaStatus.acrAllowed, false);
  assert.strictEqual(s.tv.state.eulaStatus.customAdAllowed, false);
  assert.strictEqual(s.tv.state.eulaStatus.voiceAllowed, true, 'voice is left alone');
  assert.strictEqual(s.tv.state.eulaStatus.generalTermsAllowed, true, 'terms are never written');
  assert.strictEqual(s.tv.state.livePlus, 'off');
  assert.strictEqual(s.tv.state.lmt, 'on');
  assert.strictEqual(s.tv.state.general.screenSaverAd, 'off');
  assert.strictEqual(s.tv.state.option.dbgLogUpload, false);
  assert.ok(s.fs.files['/tmp/aurora-hosts'].indexOf(P.BEGIN) >= 0);
  assert.ok(r.ok, JSON.stringify(r.steps.filter(function (x) { return !x.ok; })));
});

/* ---------------- removing LG extras, LG Channels servers ---------------- */
test('LG Channels servers: only blocked when chosen, never the clock domains', async function () {
  const s = setup();
  await s.p.applyHosts('ads');
  assert.ok(s.fs.files['/tmp/aurora-hosts'].indexOf('lgchhomeapp.lgtvcommon.com') < 0, 'off by default');
  const r = await s.p.setLgChannelsBlocked(true);
  assert.strictEqual(r.ok, true);
  const t = s.fs.files['/tmp/aurora-hosts'];
  ['lgchhomeapp.lgtvcommon.com', 'eic.lgchhomeapp.lgtvcommon.com', 'app-lgwebos.pluto.tv', 'cdpsvc.lgtvcommon.com'].forEach(function (n) {
    assert.ok(t.indexOf('0.0.0.0\t' + n + '\n') >= 0, n);
  });
  assert.ok(!/nextlgsdp\.com|tv\.wiselg\.com/.test(t));
  await s.p.setLgChannelsBlocked(false);
  assert.ok(s.fs.files['/tmp/aurora-hosts'].indexOf('lgchhomeapp') < 0);
});
test('removing LG extras: only catalog apps, never setup/settings/home, recorded for reapplying', async function () {
  const s = setup();
  const calls = [];
  const p = createPrivacy({ fs: s.fs, path: path, base: '/data', log: function () {}, run: async function () { return { err: null, stdout: '' }; },
    blockedDir: '/blocked', blockSchema: '/schema',
    luna: async function (u, params) { calls.push([u.split('/').pop(), params]); return u.indexOf('listApps') >= 0 ? { returnValue: true, apps: [{ id: 'com.webos.app.store-demo' }] } : { returnValue: true }; } });
  s.fs.files['/schema'] = '{"properties":{"forceBlockSystemApp":{}}}';
  const r = await p.setAppRemoved('com.webos.app.store-demo', true);
  assert.strictEqual(r.ok, true);
  assert.deepStrictEqual(calls[calls.length - 1], ['blockSystemApp', { id: 'com.webos.app.store-demo', forceBlockSystemApp: false }]);
  assert.ok(JSON.parse(s.fs.files['/data/removed-apps.json'])['com.webos.app.store-demo']);
  assert.strictEqual((await p.setAppRemoved('com.palm.app.settings', true)).ok, false);
  assert.strictEqual((await p.setAppRemoved('com.webos.app.home', true)).ok, false);
  assert.strictEqual((await p.setAppRemoved('com.palm.app.firstuse', true)).ok, false);
  assert.ok(P.REMOVABLE.every(function (x) { return !P.NEVER_REMOVE.test(x.id); }));
  const put = await p.setAppRemoved('com.webos.app.store-demo', false);
  assert.strictEqual(put.ok, true);
  assert.deepStrictEqual(calls[calls.length - 1], ['releaseBlockSystemApp', { id: 'com.webos.app.store-demo', forceBlockSystemApp: false }]);
  assert.ok(!JSON.parse(s.fs.files['/data/removed-apps.json'])['com.webos.app.store-demo']);
});
test('ACR off is remembered, so Live Plus is switched off again if the TV turns it on', async function () {
  const s = setup();
  await s.p.setAcr(false);
  assert.ok(JSON.parse(s.fs.files['/data/privacy-holds.json']).acr);
  await s.p.setAcr(true);
  assert.ok(!JSON.parse(s.fs.files['/data/privacy-holds.json']).acr);
});

/* ---------------- Plex helpers ---------------- */
test('plex: direct play only for containers and codecs the TV takes as they are', function () {
  const plex = require('../tv/plex')({ fs: memfs({}), path: path, base: '/p', log: function () {}, fetch: async function () { throw new Error('no network'); } });
  assert.ok(plex.canDirectPlay({ container: 'mkv', videoCodec: 'hevc', audioCodec: 'eac3' }));
  assert.ok(plex.canDirectPlay({ container: 'mp4', videoCodec: 'h264', audioCodec: 'aac' }));
  assert.ok(!plex.canDirectPlay({ container: 'mkv', videoCodec: 'hevc', audioCodec: 'truehd' }), 'TrueHD goes through the transcoder');
  assert.ok(!plex.canDirectPlay({ container: 'avi', videoCodec: 'mpeg4', audioCodec: 'mp3' }));
  const url = plex.hlsUrl({ uri: 'http://10.0.0.9:32400', token: 'T', local: true }, '123', 61.7, 'abc');
  assert.ok(/start\.m3u8\?/.test(url) && /offset=61(&|$)/.test(url) && /location=lan/.test(url) && /path=%2Flibrary%2Fmetadata%2F123/.test(url));
  const st = plex._state();
  assert.ok(/^aurora-[0-9a-f]{24}$/.test(st.clientId), 'a stable client id is created');
});

/* ---------------- run ---------------- */
(async function () {
  let failed = 0;
  for (const t of tests) {
    try { await t[1](); console.log('  ok   ' + t[0]); }
    catch (e) { failed++; console.log('  FAIL ' + t[0] + '\n       ' + (e && e.message)); }
  }
  console.log('\n' + (tests.length - failed) + ' of ' + tests.length + ' passed');
  if (failed) process.exitCode = 1;
})();
