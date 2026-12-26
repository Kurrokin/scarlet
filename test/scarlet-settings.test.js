'use strict';
const test = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), os = require('node:os'), path = require('node:path'), vm = require('node:vm');
const source = fs.readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const part = (from, to) => source.slice(source.indexOf(from), source.indexOf(to, source.indexOf(from)));
const plain = v => JSON.parse(JSON.stringify(v));

/* The service's own POST /settings with its own rules, on settings and a Default theme of the test. */
function service(before, mylook) {
  const picked = [], kept = {};
  const scope = { path, fs: { existsSync: file => /settings\.json$/.test(file) }, log() {}, BASE: '/b', PANEL_FILE: '/b/panel', cfg: {}, scarletLib: require('../tv/scarlet'), youtube: null, liveTvDisabled: true, scarletKit: () => null,
    readObject: () => ({ ...before }), readJSON: () => mylook, writeJSON: (file, v) => { kept[path.basename(file)] = plain(v); },
    wallpapers: { now: 'mine', current: () => ({ id: scope.wallpapers.now }), pick: async ({ id }) => { picked.push(id); if (mylook.gone) return { ok: false }; scope.wallpapers.now = id; return { ok: true }; } },
    require: name => require('../tv/' + name.slice(2)), readBody: async req => req.body, send: (res, code, body) => { res.code = code; res.body = plain(body); } };
  vm.createContext(scope);
  vm.runInContext(part("const SETTINGS_FILE =", '// A weather place from the launcher') + '\nfunction validWeather(w) { return w; }\nthis.post = async (req, res, u) => {' +
    part("    if (u.pathname === '/settings' && req.method === 'POST') {", "    if (u.pathname === '/settings') {") + '};', scope);
  return { picked, kept, wall: () => scope.wallpapers.now, post: async body => { const res = {}; await scope.post({ method: 'POST', body }, res, { pathname: '/settings' }); return res; } };
}
const MYLOOK = { appearance: { overallTheme: 'glass', theme: 'classic', glassTint: 'blue', pcTheme: 'cinema', ccOrder: { round: ['volume'] } }, wallpaper: { id: '20261129-mylook' } };
const MINE = { overallTheme: 'midnight', theme: 'glass', pcTheme: 'fusion', ccOrder: { round: ['input'] }, themes: { tv: 'glass' }, layouts: { home: 'tempest' }, glassTint: 'red' };

test('choosing the Dynamic Default brings its layouts and themes back and leaves the rest', async () => {
  const s = service({ ...MINE, scarletTvPrefs: { host: 'example.org', layout: 'Netflix' }, picturePresets: [] }, null);
  const { body } = await s.post({ overallTheme: 'dynamic' });
  const { look } = require('../tv/dynamic-default.json');
  assert.deepEqual([body.overallTheme, body.themes, body.layouts, body.glassTint, body.dynamicHeader], ['dynamic', look.themes, look.layouts, look.glassTint, true]);
  assert.deepEqual([body.scarletTvPrefs.host, body.scarletTvPrefs.layout, body.ccOrder], ['example.org', look.scarletTvPrefs.layout, MINE.ccOrder]);
  // A single part changed afterwards does not bring the others back.
  const next = await s.post({ layouts: { home: 'crimson' }, barSide: 'nowhere' });
  assert.deepEqual([next.body.layouts, next.body.overallTheme, next.body.barSide], [{ home: 'crimson' }, 'dynamic', undefined]);
});
test('choosing the Default theme brings back all that was saved with it, its wallpaper too', async () => {
  const s = service(MINE, MYLOOK);
  const { code, body } = await s.post({ overallTheme: 'mylook' });
  assert.deepEqual([code, body.overallTheme, body.mylookBase, body.theme, body.glassTint, body.pcTheme], [200, 'mylook', 'glass', 'classic', 'blue', 'cinema']);
  assert.deepEqual([body.ccOrder, body.themes], [{ round: ['volume'] }, { tv: 'glass' }]);
  assert.deepEqual([s.picked, s.wall()], [['20261129-mylook'], '20261129-mylook']);
  // Another style for it, as Aurora and Scarlet send it.
  const copy = await s.post({ mylookSource: 'midnight' });
  assert.deepEqual([copy.body.overallTheme, copy.body.mylookBase, s.kept['mylook-theme.json'].appearance.overallTheme], ['mylook', 'midnight', 'midnight']);
});

test('changes sent together with the Default theme are saved, by the usual rules', async () => {
  const s = service(MINE, MYLOOK);
  const { body } = await s.post({ overallTheme: 'mylook', clockZone: 'Europe/Berlin', glassTint: 'green', screenGlass: '55', themes: { home: 'crimson', kitchen: 'glass' }, nonsense: 1 });
  assert.deepEqual([body.overallTheme, body.clockZone, body.glassTint, body.themes], ['mylook', 'Europe/Berlin', 'green', { home: 'crimson' }]);
  assert.equal('screenGlass' in body || 'nonsense' in body, false);
  assert.equal(body.pcTheme, 'cinema', 'the rest comes from the theme');
  assert.equal(s.kept['settings.json'].clockZone, 'Europe/Berlin');
});

test('restoring the default look changes what it names, and neither the wallpaper nor the buttons', async () => {
  // As scarlet/src/dialog.rs sends it.
  const reset = { overallTheme: 'mylook', snapshot: false, themes: {}, layouts: {}, theme: 'glass', glassTint: 'none', glassTintStrength: 'medium', glassClear: '10', screenGlass: '30',
    hdmiStyle: 'dark', inputPickerTheme: 'overall', inputPickerSize: 'medium', settingsDesign: 'split' };
  // Also when the picture of the theme is not there any more.
  for (const gone of [false, true]) {
    const s = service(MINE, { ...MYLOOK, gone });
    const { code, body } = await s.post(reset);
    const { snapshot, ...named } = reset;
    assert.equal(code, 200);
    for (const [k, v] of Object.entries(named)) assert.deepEqual(body[k], v, k);
    assert.deepEqual([s.picked, s.wall(), body.pcTheme, body.ccOrder], [[], 'mine', 'fusion', { round: ['input'] }]);
    assert.equal('snapshot' in body, false);
  }
  const s = service(MINE, { ...MYLOOK, gone: true });
  assert.equal((await s.post({ overallTheme: 'mylook' })).code, 404);
  assert.equal((await service(MINE, null).post(reset)).code, 404);
});

test('the icon check sees a changed drawing, a changed name and a changed picture', t => {
  const root = path.join(__dirname, '..'), dir = fs.mkdtempSync(path.join(os.tmpdir(), 'scarlet-icons-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const files = ['scarlet/icons.cjs', 'scarlet/src/icons.rs', 'scarlet/assets/icons.png', 'scarlet/assets/marks.png', ...fs.readdirSync(path.join(root, 'scarlet/assets/marks')).map(f => 'scarlet/assets/marks/' + f), 'app/main.js', 'app/settings-ui.js', 'app/catalog/tv.js', 'app/catalog/anime.js'];
  for (const f of files) { fs.mkdirSync(path.dirname(path.join(dir, f)), { recursive: true }); fs.copyFileSync(path.join(root, f), path.join(dir, f)); }
  const check = () => require('node:child_process').spawnSync(process.execPath, [path.join(dir, 'scarlet/icons.cjs'), '--check'], { encoding: 'utf8' }).status;
  const change = (f, edit) => {
    const at = path.join(dir, f), was = fs.readFileSync(at), now = Buffer.from(edit(was.toString('latin1')), 'latin1');
    assert.notDeepEqual(now, was, f);
    fs.writeFileSync(at, now);
    assert.notEqual(check(), 0, f);
    fs.writeFileSync(at, was);
  };
  assert.equal(check(), 0);
  // The lock is drawn in icons.cjs itself, the others come from Aurora.
  change('scarlet/icons.cjs', s => s.replace('M12 14.500v2', 'M12 14.500v3'));
  change('app/main.js', s => s.replace(/(var UI =[\s\S]*?<path d="M)(\d)/, (all, a, n) => a + (n + 1) % 10));
  change('scarlet/src/icons.rs', s => s.replace('"airplay"', '"airplane"'));
  change('scarlet/assets/icons.png', s => s + 'x');
  change('scarlet/assets/marks.png', s => s + 'x');
  change('scarlet/assets/marks/mark-pc.svg', s => s.replace(/\d(?=[^\d]*$)/, n => (Number(n) + 1) % 10));
  // Windows line ends are no change.
  const map = path.join(dir, 'scarlet/src/icons.rs');
  fs.writeFileSync(map, fs.readFileSync(map, 'utf8').replace(/\r?\n/g, '\r\n'));
  assert.equal(check(), 0);
});
test('the parts of the clock are switches, nothing else', async () => {
  const s = service(MINE, null);
  const { body } = await s.post({ ccTime: false, ccDate: false, clockDate: false });
  assert.deepEqual([body.ccTime, body.ccDate, body.clockDate], [false, false, false]);
  const next = await s.post({ ccTime: 'no', ccDate: null, clockDate: true });
  assert.deepEqual([next.body.ccTime, next.body.ccDate, next.body.clockDate], [false, false, true]);
});
test('square corners belong to every part, beside its layout; the old names for them move there', async () => {
  const s = service(MINE, null);
  const { body } = await s.post({ layouts: { quick: 'square', recents: 'square', home: 'crimson' } });
  assert.deepEqual([body.layouts, body.squares], [{ home: 'crimson' }, { quick: true }]);
  const next = await s.post({ squares: { home: true, tv: false, fridge: true, picker: 'yes' } });
  assert.deepEqual(next.body.squares, { home: true });
});
test('the looks of the HDMI tabs are kept, one for every size', async () => {
  const s = service(MINE, null);
  const { body } = await s.post({ hdmiTabLookSlim: 'fill', hdmiTabLookFull: 'glass', hdmiTabLookDynamic: 'logo', hdmiTabLookLarge: 7 });
  assert.deepEqual([body.hdmiTabLookSlim, body.hdmiTabLookFull, body.hdmiTabLookDynamic, body.hdmiTabLookLarge], ['fill', 'glass', 'logo', undefined]);
});

test('the service\'s table is the one made from these lists', { skip: !fs.existsSync(path.join(__dirname, '../scarletd/tables.cjs')) && 'only with the source' }, () => {
  const r = require('node:child_process').spawnSync(process.execPath, [path.join(__dirname, '../scarletd/tables.cjs'), '--check'], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stderr);
});
