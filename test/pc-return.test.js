'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path'), vm = require('node:vm');
const code = fs.readFileSync(path.join(__dirname, '../tv/aurorad.js'), 'utf8').replace(/\r/g, '');
/* After a film of the PC page, with a clock of its own: when does Scarlet come back? */
function tv(running) {
  const h = { now: 0, timers: [], opened: [], running, power: { state: 'Active' } };
  const env = { performance: { now: () => h.now }, clearTimeout: id => { h.timers = h.timers.filter(t => t.id !== id); }, setTimeout: (run, ms) => { const id = Math.random(); h.timers.push({ id, run, at: h.now + ms }); return id; },
    PC_PLAYER: 'pc', TV_PLAYER: 'tvp', PLAYER: 'web', SCARLET: 'scarlet', POWER_URI: '', tvPower: 'Active', poweringOff: false, actualForeground: '', pcReturn: { origin: 'scarlet', arrived: true },
    luna: async () => h.power, readForeground: async () => env.actualForeground, runningApps: async () => h.running, log() {}, fromScarletPlayer: () => false,
    resumePcCatalog: async () => { h.opened.push(['scarlet', h.now]); return { returnValue: true }; }, launchHome: async () => { h.opened.push(['home', h.now]); return { returnValue: true }; }, launch: async () => ({ returnValue: true }), launcherId: () => 'l' };
  vm.runInNewContext(code.slice(code.indexOf('let emptyFrontTimer = 0'), code.indexOf('/* For the SSH reachability task')) + ';this.watch=watchEmptyFront', env);
  h.env = env;
  h.run = async until => { for (;;) { const t = h.timers.sort((a, b) => a.at - b.at)[0]; if (!t || t.at > until) { h.now = until; return; } h.timers.shift(); h.now = t.at; t.run(); for (let i = 0; i < 20; i++) await new Promise(setImmediate); } };
  return h;
}
test('a film that ended brings Scarlet back at once', async () => {
  const h = tv(['scarlet']); h.env.watch('pc'); await h.run(3000);
  assert.deepEqual(h.opened, [['scarlet', 40]]);
});
test('a player that still ends is waited for, and no longer than that', async () => {
  const h = tv(['scarlet', 'pc']); h.env.watch('pc'); await h.run(300); assert.equal(h.opened.length, 0);
  h.running = ['scarlet']; await h.run(3000); assert.ok(h.opened[0][1] < 500);
});
test('during a film something else is opened: Scarlet does not come in between', async () => {
  const h = tv(['scarlet', 'pc']); h.env.watch('pc'); await h.run(600);
  h.env.actualForeground = 'netflix'; h.env.watch('pc'); await h.run(4000);
  assert.deepEqual(h.opened, []);
});
test('after any other app the wait stays as long as it was', async () => {
  const h = tv([]); h.env.watch('netflix'); await h.run(1100); assert.equal(h.opened.length, 0);
  await h.run(3000); assert.deepEqual(h.opened, [['home', 1200]]);
});
