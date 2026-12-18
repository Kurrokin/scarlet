'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const source = require('node:fs').readFileSync(require.resolve('../app/catalog/motion.js'), 'utf8');

function harness(reduce = false) {
  const queue = new Set();
  let now = 0, styles = 0;
  const scope = { innerWidth: 1920, performance: { now: () => now }, matchMedia: () => ({ matches: reduce }),
    getComputedStyle() { styles++; return { gridTemplateColumns: '10px 10px 10px' }; },
    requestAnimationFrame(fn) { queue.add(fn); return fn; }, cancelAnimationFrame(fn) { queue.delete(fn); } };
  vm.runInNewContext(source, scope);
  return { ...scope, queue, styles: () => styles, tick() {
    now += 16;
    for (const fn of [...queue]) { queue.delete(fn); fn(now); }
  } };
}
test('held arrows retarget without restarting, reverse, settle and stop on removal', () => {
  const h = harness(), rail = { isConnected: true, scrollLeft: 0, scrollWidth: 800, clientWidth: 300 };
  h.glide(rail, 'x', 200);
  h.tick();
  const first = rail.scrollLeft;
  h.glide(rail, 'x', 900);
  assert.equal(h.queue.size, 1);
  h.tick();
  assert.ok(first > 0 && rail.scrollLeft > first);
  const at = rail.scrollLeft;
  h.glide(rail, 'x', -10);
  h.tick();
  assert.ok(rail.scrollLeft < at);
  for (let i = 0; i < 25; i++) h.tick();
  assert.equal(rail.scrollLeft, 0);
  assert.equal(h.queue.size, 0);
  h.glide(rail, 'x', 500);
  rail.isConnected = false;
  h.tick();
  assert.equal(h.queue.size, 0);
  rail.isConnected = true;
  harness(true).glide(rail, 'x', 999);
  assert.equal(rail.scrollLeft, 500);
});
test('vertical grid steps use one style read and handle a short final row', () => {
  const h = harness(), grid = {};
  const cards = Array.from({ length: 8 }, (_, i) => ({ parentElement: grid, offsetTop: Math.floor(i / 3) * 25 }));
  grid.lastElementChild = cards[7];
  cards.forEach((el, i) => { el.previousElementSibling = cards[i-1]; el.nextElementSibling = cards[i+1]; });
  assert.equal(h.gridStep(cards[1], 1), cards[4]);
  assert.equal(h.gridStep(cards[5], 1), cards[7]);
  assert.equal(h.gridStep(cards[7], -1), cards[4]);
  assert.equal(h.gridStep(cards[7], 1), null);
  assert.equal(h.styles(), 1);
});

test('TV and Anime share one frame for both axes and cancel independently', () => {
  const h = harness(), page = { isConnected: true, scrollTop: 0, scrollHeight: 1300, clientHeight: 480 },
    rail = { isConnected: true, scrollLeft: 0, scrollWidth: 940, clientWidth: 320 };
  h.glide(rail, 'x', 480);
  h.glide(page, 'y', 900);
  assert.equal(h.queue.size, 1);
  h.tick();
  const left = rail.scrollLeft;
  assert.ok(left > 0 && page.scrollTop > 0);
  h.glide(rail, 'x', left);
  assert.equal(h.queue.size, 1);
  for (let i = 0; i < 28; i++) h.tick();
  assert.equal(rail.scrollLeft, left);
  assert.equal(page.scrollTop, 820);
  assert.equal(h.queue.size, 0);
  h.glide(page, 'y', 40);
  h.glide(page, 'y', page.scrollTop);
  assert.equal(h.queue.size, 0);
});

test('irregular navigation keeps hero priority and skips offscreen rails', () => {
  const h = harness();
  const rect = (left, top) => ({ left, top, width: 36, height: 28, right: left + 36 });
  const item = (x, y, parents, primary) => ({
    closest: name => parents.includes(name), matches: () => primary, getBoundingClientRect: () => rect(x,y)
  });
  const first = item(8,10,['.sideHome header','nav']), near = item(110,10,['main']),
    hero = item(190,10,['main'],true), hidden = item(-50,68,['.rail']), below = item(170,100,[]);
  const root = { querySelectorAll: () => [near,hero,hidden,below] };
  assert.equal(h.spatialTarget(root,first,rect(8,10),true,1,false),hero);
  assert.equal(h.spatialTarget(root,near,rect(8,10),false,1,false),below);
});
