'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), os = require('node:os'), path = require('node:path');
const create = require('../tv/tv-settings');
function tv(t) {
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'tvset-')); t.after(() => fs.rmSync(base, { recursive: true, force: true }));
  const h = { base, writes: [], refuse: false, dimension: { input: 'hdmi3', pictureMode: 'cinema' },
    all: { picture: { backlight: '60', pictureMode: 'cinema' }, option: { audioGuidance: 'off' }, sound: { audioDescription: 'off' } } };
  const desc = { backlight: { key: 'backlight', dimension: ['input', 'pictureMode'], values: { range: { min: 0, max: 100, interval: 1 } } },
    pictureMode: { key: 'pictureMode', dimension: ['input'], values: { array: ['cinema', 'eco'] } } };
  h.api = create({ base, log() {}, luna: async (uri, p) => {
    if (uri.endsWith('getSystemSettings')) {
      const have = h.all[p.category] || {};
      if (p.keys.some(k => !(k in have))) return { returnValue: false };        // as the TV does: one unknown key spoils all
      return { returnValue: true, settings: Object.fromEntries(p.keys.map(k => [k, have[k]])), dimension: h.dimension };
    }
    if (uri.endsWith('getSystemSettingDesc')) return { returnValue: true, results: p.keys.map(k => desc[k]).filter(Boolean) };
    h.writes.push(p);
    if (h.refuse) return { returnValue: false, errorText: 'no' };
    Object.assign(h.all[p.category], p.settings); return { returnValue: true };
  } });
  return h;
}
const item = (r, id) => r.pages.flatMap(p => p.items).find(i => i.id === id);
test('only settings this TV has are shown, with its own range and choices', async t => {
  const r = await tv(t).api.read();
  assert.deepEqual([item(r, 'picture.backlight').value, item(r, 'picture.backlight').max], [60, 100]);
  assert.deepEqual(item(r, 'picture.pictureMode').choices.map(c => c[0]), ['cinema', 'eco']);
  assert.equal(item(r, 'option.audioGuidance').value, false);
  assert.equal(item(r, 'picture.contrast'), undefined);
  assert.equal(r.changed, 0);
});
test('a change keeps the TV\'s own type, and undo puts it back where it belongs', async t => {
  const h = tv(t);
  await h.api.write('picture.backlight', 45); await h.api.write('picture.backlight', 30);
  await h.api.write('option.audioGuidance', true);
  assert.equal(h.all.picture.backlight, '30'); assert.equal(h.all.option.audioGuidance, 'on');
  assert.equal((await h.api.read()).changed, 2);
  h.dimension = { input: 'hdmi1', pictureMode: 'eco' };
  assert.deepEqual(await h.api.undo(), { ok: true, done: 2, left: 0 });
  assert.equal(h.all.picture.backlight, '60'); assert.equal(h.all.option.audioGuidance, 'off');
  assert.deepEqual(h.writes.find(w => w.settings.backlight === '60').dimension, { input: 'hdmi3', pictureMode: 'cinema' });
});
test('nothing outside the list, the range or the choices reaches the TV', async t => {
  const h = tv(t);
  for (const [id, v] of [['picture.backlight', 101], ['picture.backlight', 'x'], ['picture.pictureMode', 'secret'], ['option.audioGuidance', 'on'], ['option.zipcode', '1'], ['picture.contrast', 5]])
    await assert.rejects(h.api.write(id, v), id);
  assert.equal(h.writes.length, 0);
  h.refuse = true; await assert.rejects(h.api.write('picture.backlight', 45), /refused/);
  assert.equal((await h.api.undo()).ok, false, 'a refused undo is kept for another try');
});
test('undo resets a factory value the TV does not take back, and only that key', async t => {
  const h = { all: { option: { pointerShape: 'auto', pointerSize: 'medium' }, picture: { contrast: '90' } }, resets: [] };
  const base = fs.mkdtempSync(path.join(os.tmpdir(), 'tvset-')); t.after(() => fs.rmSync(base, { recursive: true, force: true }));
  const api = create({ base, log() {}, luna: async (uri, p) => {
    const name = uri.split('/').pop(), have = h.all[p.category] || {};
    if (name === 'getSystemSettings') return p.keys.some(k => !(k in have)) ? { returnValue: false } : { returnValue: true, settings: Object.fromEntries(p.keys.map(k => [k, have[k]])) };
    if (name === 'getSystemSettingDesc') return { returnValue: true, results: p.category === 'picture' ? [{ key: 'contrast', values: { range: { min: 0, max: 100, interval: 1 } } }] : p.keys.filter(k => k === 'pointerShape').map(key => ({ key, values: { arrayExt: ['a', 'b'].map(value => ({ value, visible: true })) } })) };
    if (name === 'getSystemSettingFactoryValue') return { returnValue: true, settings: p.category === 'picture' ? { contrast: '85' } : { pointerShape: 'auto' } };
    if (name === 'resetSystemSettings') { h.resets.push(p); for (const k of p.keys) have[k] = 'auto'; return { returnValue: true }; }
    if (p.settings.pointerShape === 'auto' || p.settings.contrast === '85') return { returnValue: false, errorText: 'There is No matched extended item' };
    Object.assign(have, p.settings); return { returnValue: true };
  } });
  assert.equal(item(await api.read(), 'option.pointerShape').label, 'Automatic');
  await api.write('option.pointerShape', 'b');
  await assert.rejects(api.write('picture.contrast', 85), /refused/);
  assert.equal(h.resets.length, 0, 'an ordinary change never resets');
  assert.deepEqual(await api.undo(), { ok: true, done: 2, left: 0 });
  assert.equal(h.all.option.pointerShape, 'auto');
  assert.deepEqual(h.resets, [{ category: 'option', keys: ['pointerShape'] }]);
});
