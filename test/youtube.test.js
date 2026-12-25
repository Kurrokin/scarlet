'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const youtube = require('../tv/youtube');
const settle = () => new Promise(resolve => setImmediate(resolve));

function harness({ url = 'https://www.youtube.com/tv?env=1#/', refuse = false } = {}) {
  const h = { sent: [], saved: [], logs: [], waits: [], front: true, wants: { size: '9', light: 1 }, closed: 0 };
  h.api = youtube({
    log: (...a) => h.logs.push(a.join(' ')), inFront: () => h.front, want: () => h.wants,
    save: size => { h.saved.push(size); h.wants = { ...h.wants, size }; h.api.update(); },
    pages: async () => [{ type: 'page', url, webSocketDebuggerUrl: 'ws://127.0.0.1:9998/devtools/page/1' }],
    wait: (f, ms) => h.waits.push({ f, ms }),
    link: async (ws, event, close) => {
      h.event = event; h.drop = close;
      return { close: () => h.closed++, send: async (method, params) => {
        h.sent.push([method, params]);
        if (method === 'Runtime.evaluate') return refuse ? { exceptionDetails: {} } : { result: { value: 'object' } };
        return { identifier: 'script-' + h.sent.length };
      } };
    }
  });
  h.last = method => h.sent.filter(s => s[0] === method).pop()?.[1];
  return h;
}

test('YouTube gets its options once, later changes are sent, and leaving it lets go', async () => {
  const h = harness();
  h.api.start(); await settle(); await settle();
  assert.equal(h.api.attached(), true);
  const before = h.sent.length;
  h.api.update(); h.api.start();
  assert.equal(h.sent.length, before, 'nothing changed');
  h.wants = { size: 'small', light: 0.5 };
  h.api.update(); await settle(); await settle();
  assert.match(h.last('Runtime.evaluate').expression, /set\(\{"size":"small","light":0\.5\}\)$/);
  assert.match(h.last('Page.addScriptToEvaluateOnNewDocument').source, /set\(\{"size":"small","light":0\.5\}\)$/, 'a page loaded again starts with the change');
  assert.ok(h.last('Page.removeScriptToEvaluateOnNewDocument').identifier);
  h.api.stop();
  assert.equal(h.api.attached(), false);
  assert.equal(h.closed, 1);
});
test('only the ten sizes are taken from the page', async () => {
  const h = harness();
  h.api.start(); await settle(); await settle();
  const report = payload => h.event({ method: 'Runtime.bindingCalled', params: { name: 'scarletYouTubeSaved', payload } });
  for (const bad of ['', '{', '{"size":"huge"}', '{"size":{"a":1}}', '[]', '{"size":"9"}', '{"size":"11"}', '{"size":"large"}']) report(bad);
  h.event({ method: 'Runtime.bindingCalled', params: { name: 'other', payload: '{"size":"10"}' } });
  assert.deepEqual(h.saved, []);
  report('{"size":"10"}');
  assert.deepEqual(h.saved, ['10']);
});
test('another page is never touched, and a page that goes away is looked for again', async () => {
  for (const url of ['https://www.youtube.com/watch?v=1', 'https://example.com/tv', 'http://www.youtube.com/tv']) {
    const h = harness({ url });
    h.api.start(); await settle();
    assert.equal(h.sent.length, 0);
    h.front = false; h.waits.pop().f(); await settle();
    assert.equal(h.waits.length, 0, 'YouTube is no longer in front');
  }
  const h = harness();
  h.api.start(); await settle(); await settle();
  h.drop();
  assert.equal(h.api.attached(), false);
  h.waits.pop().f(); await settle(); await settle();
  assert.equal(h.api.attached(), true);
});
test('a page that refuses the script is left alone after six tries', async () => {
  const h = harness({ refuse: true });
  h.api.start(); await settle(); await settle();
  for (let i = 0; i < 10 && h.waits.length; i++) { h.waits.shift().f(); await settle(); await settle(); }
  assert.equal(h.logs.length, 1);
  assert.equal(h.closed, 6);
});

/* The page script with YouTube's lists replaced by small stand-ins. */
function page(watch, hash) {
  const section = { tagName: 'YTLR-SECTION-LIST-RENDERER' };
  class List {
    constructor(props) { this.props = props; this.laid = []; }
    A() { this.laid.push({ size: this.props.size, first: this.props.getSize && this.props.getSize({}, 0), pad: this.props.Ga }); }
  }
  const make = (props, inside) => {
    const list = new List(props);
    list.el = { isConnected: true, querySelector: () => list.stale ? {} : null, parentElement: inside ? section : { tagName: 'DIV' }, __instance: list,
      closest: tag => tag === 'ytlr-watch-page' ? (watch ? {} : null) : inside ? section : null };
    return list.el;
  };
  const lists = [make({ layout: 'vertical', size: 36, getSize: () => 30 }, true), make({ layout: 'horizontal', size: 80, Ga: 6.5 }, true),
    make({ layout: 'vertical', size: 39, getSize: () => 3 }, false)];
  const style = { isConnected: true, textContent: '' };
  const env = { setTimeout(fn) { env.look = fn; }, clearTimeout() {}, Object, JSON, document: { readyState: 'complete', head: { appendChild() {} }, createElement: () => style,
    querySelector: q => q === 'yt-virtual-list' ? lists[0] : null, querySelectorAll: () => lists } };
  env.window = env; env.top = env; env.addEventListener = () => {}; env.document.body = { className: '' }; env.location = { pathname: '/tv', hash: hash || (watch ? '#/watch?v=a' : '#/') };
  vm.runInNewContext(fs.readFileSync(path.join(__dirname, '../tv/youtube-page.js'), 'utf8'), env);
  return { env, lists: lists.map(l => l.__instance), style };
}
test('the page scales shelves and tells the lists the same factor; other lists stay', () => {
  const p = page(false);
  p.env.__scarletYouTube.set({ size: 'small' });
  assert.deepEqual(p.lists[0].laid.pop().first, 24);
  assert.deepEqual({ ...p.lists[1].laid.pop() }, { size: 100, first: undefined, pad: 8.125 });
  assert.equal(p.lists[2].laid.length, 0);
  assert.match(p.style.textContent, /zoom:0\.8/);
  // YouTube hands a list new sizes all the time: they are scaled too.
  p.lists[1].props = { layout: 'horizontal', size: 80, Ga: 6.5 };
  assert.equal(p.lists[1].props.size, 100);
  p.env.__scarletYouTube.set({ size: 'normal' });
  assert.equal(p.lists[1].props.size, 80);
  assert.doesNotMatch(p.style.textContent, /zoom/);
  p.env.__scarletYouTube.set({ size: 'huge', light: 0.3 });
  assert.equal(p.env.__scarletYouTube.state().size, '9');
  assert.match(p.style.textContent, /rgba\(0,0,0,0\.70\)/);
});
test('the rows under a playing title keep their size', () => {
  const p = page(true);
  p.env.__scarletYouTube.set({ size: 'large' });
  assert.equal(p.lists[1].props.size, 80);
  assert.equal(p.lists[0].props.getSize({}, 0), 30);
});
test('the size is for the home page, and with the switch for all of YouTube', () => {
  for (const [hash, all, width] of [['#/', false, 100], ['#/browse?c=FEtopics', false, 100], ['#/browse?c=UCabc', false, 80], ['#/search?q=a', false, 80], ['#/search?q=a', true, 100], ['#/browse?c=UCabc', true, 100]]) {
    const p = page(false, hash);
    p.env.__scarletYouTube.set({ size: '6', all });
    assert.equal(p.lists[1].props.size, width, hash + ' ' + all);
    assert.equal(/zoom:0\.8/.test(p.style.textContent), width === 100);
  }
});
test('smaller videos under a playing one fill the row: rows of three become longer ones, named rows stay', () => {
  const p = page(true), row = (n, title) => ({ shelfRenderer: { headerRenderer: { shelfHeaderRenderer: { title: { simpleText: title || ' ' } } }, content: { horizontalListRenderer: { visibleItemCount: 3, items: Array.from({ length: 3 }, (_, i) => ({ id: n * 3 + i })) } } } });
  p.env.__scarletYouTube.set({ size: '2', all: true });
  const raw = { layout: 'vertical', size: 36, getSize: () => 30, selectedIndex: 4, items: [row(0), row(1), row(2), row(3), row(4, 'Music'), row(5)] };
  p.lists[0].props = raw;
  const items = p.lists[0].props.items, count = items.map(r => r.shelfRenderer.content.horizontalListRenderer.items.length);
  assert.deepEqual([...count], [5, 5, 2, 5, 1], 'the name "Music" begins a new row');
  const names = items.map(r => r.shelfRenderer.headerRenderer.shelfHeaderRenderer.title.simpleText.trim());
  assert.deepEqual([...names], ['', '', '', 'Music', '']);
  assert.deepEqual([...items.flatMap(r => r.shelfRenderer.content.horizontalListRenderer.items.map(i => i.id))], Array.from({ length: 18 }, (_, i) => i), 'no video is lost');
  assert.equal(raw.items[0].shelfRenderer.content.horizontalListRenderer.items.length, 3, 'what YouTube holds stays');
  // An empty row takes nothing with it, and a video that YouTube exchanged is the new one.
  const empty = { shelfRenderer: { content: { horizontalListRenderer: { items: [] } } } }, other = row(1);
  other.shelfRenderer.content.horizontalListRenderer.items[0] = { id: 'new' };
  p.lists[0].props = { ...raw, items: [row(9, 'A'), empty, row(9, 'B')] };
  assert.equal(p.lists[0].props.items.length, 2);
  p.lists[0].props = { ...raw, items: [raw.items[0], other] };
  assert.equal(p.lists[0].props.items[0].shelfRenderer.content.horizontalListRenderer.items[3].id, 'new');
  p.lists[0].props = raw;
  // More videos arrive: the rows that are full are the same ones, so the focus stays in them.
  p.lists[0].props = { ...raw, items: raw.items.concat([row(6)]) };
  const again = p.lists[0].props.items[0];
  p.lists[0].props = { ...raw, items: raw.items.concat([row(6)]) };
  assert.equal(p.lists[0].props.items[0], again);
});
test('a row YouTube laid out before the script came is laid out once more, and only once', () => {
  const p = page(false), row = p.lists[1];
  // Not in the page yet as the size arrives: that change passes it by.
  row.el.isConnected = false;
  p.env.__scarletYouTube.set({ size: 'small' });
  row.laid.length = 0;
  row.el.isConnected = true;
  p.env.look(); p.env.look();
  assert.deepEqual(row.laid.map(l => l.pad), [8.125]);
  // YouTube put the tiles back: once more, until they stand right.
  row.stale = true; row.laid.length = 0;
  p.env.look(); p.env.look();
  row.stale = false;
  p.env.look();
  assert.equal(row.laid.length, 2);
  // One that never comes right is not laid out for ever.
  row.stale = true;
  for (let i = 0; i < 100; i++) p.env.look();
  assert.equal(row.laid.length, 40);
  row.stale = false;
  p.env.__scarletYouTube.set({ size: 'normal' });
  row.laid.length = 0;
  p.env.look(); p.env.look();
  assert.deepEqual(row.laid.map(l => l.pad), [6.5]);
  assert.equal(p.lists[2].laid.length, 0);
});
