'use strict';
const test = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), os = require('node:os'), path = require('node:path'), vm = require('node:vm');
const source = fs.readFileSync(require.resolve('../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
const part = (from, to) => source.slice(source.indexOf(from), source.indexOf(to, source.indexOf(from)));
function service() {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'svc-')), said = [];
  const scope = { fs, path, BASE: base, SETTINGS_FILE: path.join(base, 'settings.json'), log: (...a) => said.push(a.join(' ')) };
  vm.runInNewContext(part('function readJSON(', 'const cfg =') + part('function storedSettings()', 'const settings = newHere') + ';this.stored=storedSettings;this.write=writeJSON;', scope);
  return { ...scope, base, said, plain: () => JSON.parse(JSON.stringify(scope.stored())) };
}
test('a settings file that a power cut damaged does not cost every choice', () => {
  const s = service();
  assert.deepEqual(s.plain(), {});
  s.write(s.SETTINGS_FILE, { overallTheme: 'dynamic' });
  assert.deepEqual(s.plain(), { overallTheme: 'dynamic' });
  fs.writeFileSync(s.SETTINGS_FILE, '{"overallTheme":"dyn');
  assert.deepEqual(s.plain(), { overallTheme: 'dynamic' });
  assert.equal(fs.readFileSync(path.join(s.base, 'settings-damaged.json'), 'utf8'), '{"overallTheme":"dyn', 'kept, not thrown away');
  assert.deepEqual(JSON.parse(fs.readFileSync(s.SETTINGS_FILE, 'utf8')), { overallTheme: 'dynamic' });
  assert.equal(s.said.length, 1);
  if (process.platform !== 'win32') assert.equal(fs.statSync(s.SETTINGS_FILE).mode & 0o777, 0o600);
  fs.rmSync(s.base, { recursive: true });
});
test('an app gets pictures from /icon and nothing else, also through a link with a picture\'s name', { skip: process.platform === 'win32' && 'links need rights here' }, async () => {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'icon-')), app = path.join(base, 'app') + path.sep;
  fs.mkdirSync(app); fs.writeFileSync(path.join(base, 'plex.json'), '{"token":"x"}'); fs.writeFileSync(path.join(app, 'real.png'), 'png');
  fs.symlinkSync(path.join(base, 'plex.json'), path.join(app, 'icon.png')); fs.symlinkSync(path.join(app, 'real.png'), path.join(app, 'also.png'));
  const scope = { fs, path, ICON_ROOTS: [app], send: (res, code) => { res.code = code; }, sendFile: (res, file) => { res.code = 200; res.file = file; } };
  vm.runInNewContext(part('const MIME', 'function sendHeaders') + 'this.get=async(u,res)=>{' + part("    if (u.pathname === '/icon') {", "    if (u.pathname === '/wallpaper' && req.method") + '};', scope);
  const ask = async name => { const res = {}; await scope.get({ pathname: '/icon', searchParams: new Map([['p', path.join(app, name)]]) }, res); return res; };
  assert.equal((await ask('icon.png')).code, 404);
  assert.equal((await ask('real.png')).code, 200);
  assert.equal((await ask('also.png')).code, 200);
  assert.equal((await ask('../plex.json')).code, 403);
  assert.equal((await ask('gone.png')).code, 404);
  fs.rmSync(base, { recursive: true });
});
