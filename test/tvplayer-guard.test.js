'use strict';
// Aurora TV Player guard (2.6.3): the page script's false-end handling and BACK answer, and the path parser aurorad uses.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');
const { parsePath } = require('../tv/tvplayer-guard');

function page(path, Date = globalThis.Date) {
  const listeners = {}, sent = [], timers = [];
  const [pathname, search] = path.split('?');
  const video = {
    tagName: 'VIDEO', currentTime: 0, duration: 2038, paused: false, isConnected: true, seeking: false,
    currentSrc: 'https://media.example/p/token.png', src: 'https://media.example/p/token.png', loads: 0, plays: 0, own: {},
    load() { this.loads++; }, play() { this.plays++; this.paused = false; return Promise.resolve(); }, pause() { this.paused = true; },
    addEventListener(type, fn) { (this.own[type] = this.own[type] || []).push(fn); },
    removeEventListener(type, fn) { this.own[type] = (this.own[type] || []).filter(f => f !== fn); }
  };
  const window = {
    addEventListener(type, fn, capture) { (listeners[type] = listeners[type] || []).push({ fn, capture }); },
    auroraTvPlayer(payload) { sent.push(JSON.parse(payload)); }
  };
  const context = vm.createContext({
    window, location: { pathname, search }, document: { title: 'Show · watched', querySelector: s => s === 'video' ? video : null },
    history: { pushState() {}, replaceState() {} }, setTimeout(fn) { timers.push(fn); return timers.length; }, setInterval() {},
    clearTimeout() {}, JSON, Math, Date, String, Object, WeakMap, Set, isFinite
  });
  vm.runInContext(readFileSync(join(__dirname, '../tv/tvplayer-page.js'), 'utf8'), context);
  function fire(type, props) {
    Object.assign(video, props || {});
    const event = { type, keyCode: props?.keyCode, target: video, stopped: false, stopImmediatePropagation() { this.stopped = true; }, preventDefault() {} };
    for (const l of listeners[type] || []) { l.fn(event); if (event.stopped) break; }
    return event;
  }
  // Runs the timers queued so far (not the ones they queue), as one turn of the event loop would.
  function flush() { timers.splice(0).forEach(fn => fn()); }
  return { video, sent, fire, flush, api: window.__auroraTv };
}

test('hosted Green passes through and only pointer drift is suppressed for the current video', () => {
  const p = page('/tv/100001?s=6&e=4');
  assert.equal(p.fire('keydown', { keyCode: 404 }).stopped, false);
  for (const type of ['pointermove','mousemove','pointerover','mouseover']) assert.equal(p.fire(type).stopped, true);
  assert.equal(p.fire('keydown', { keyCode: 1537 }).stopped, true);
  p.fire('wheel');
  assert.equal(p.fire('mousemove').stopped, false);
  p.fire('keydown', { keyCode: 404 });
  p.video.isConnected = false;
  assert.equal(p.fire('mousemove').stopped, false);
  const browse = page('/browse');
  browse.fire('keydown', { keyCode: 404 });
  assert.equal(browse.fire('mousemove').stopped, false);
});

test('the path parser accepts only the player routes Aurora opens', () => {
  assert.deepEqual(parsePath('/tv/100001?s=6&e=4'), { path: '/tv/100001?s=6&e=4', key: 'tv-100001', season: 6, n: 4 });
  assert.deepEqual(parsePath('/movie/42'), { path: '/movie/42', key: 'movie-42', season: null, n: 1 });
  for (const bad of ['/tv/1', '/movie/42?s=1&e=1', '/browse/tv/1', '/tv/1?s=1&e=0', 'https://x/tv/1?s=1&e=1', null]) assert.equal(parsePath(bad), null);
});

test('a jump to the end after a seek is stopped and the stream reloads where the viewer went', () => {
  const p = page('/tv/100001?s=6&e=4');
  p.fire('timeupdate', { currentTime: 43 });
  p.fire('timeupdate', { currentTime: 43.9 });
  p.fire('seeking', { currentTime: 394.7 });
  p.fire('timeupdate', { currentTime: 394.7 });
  const pause = p.fire('pause', { currentTime: 2038.02, paused: true });
  const ended = p.fire('ended', { currentTime: 2038.02 });
  assert.equal(pause.stopped, true);
  assert.equal(ended.stopped, true);
  assert.equal(p.sent.filter(m => m.type === 'rescue').length, 1);
  p.flush();
  assert.equal(p.video.loads, 1);
  for (const fn of p.video.own.loadedmetadata || []) fn();
  assert.equal(Math.round(p.video.currentTime), 395);
  assert.ok(p.video.plays >= 1);
});

test('a seek that did not take falls back to the position that really played', () => {
  let clock = 1e6;
  const p = page('/tv/100001?s=6&e=4', { now: () => clock });
  const pass = (ms, type, currentTime) => { clock += ms; return p.fire(type, { currentTime }); };
  pass(0, 'seeking', 430); pass(500, 'timeupdate', 430);
  pass(500, 'seeking', 1281);
  for (const t of [431, 432, 433]) pass(1000, 'timeupdate', t);
  for (let i = 0; i < 3; i++) {
    assert.equal(pass(2000, 'pause', 2038.02).stopped, true);
    p.flush();
    for (const fn of p.video.own.loadedmetadata || []) fn();
    // the settle timer of reloadAt lets the next false end through
    clock += 1600;
    p.flush();
  }
  assert.deepEqual(p.sent.filter(m => m.type === 'rescue').map(m => m.at), [1281, 1281, 433]);
});

test('a real end reaches the site', () => {
  const p = page('/tv/100001?s=6&e=4');
  for (let t = 2020; t <= 2037; t += 1) p.fire('timeupdate', { currentTime: t });
  assert.equal(p.fire('pause', { currentTime: 2038.02 }).stopped, false);
  assert.equal(p.fire('ended', { currentTime: 2038.02 }).stopped, false);
  assert.equal(p.sent.filter(m => m.type === 'rescue').length, 0);
});

test('a short video or a seek to the last seconds is never treated as a false end', () => {
  const short = page('/tv/1?s=1&e=1');
  short.video.duration = 90;
  short.fire('timeupdate', { currentTime: 10 });
  assert.equal(short.fire('ended', { currentTime: 90 }).stopped, false);
  const late = page('/tv/1?s=1&e=1');
  late.fire('timeupdate', { currentTime: 100 });
  late.fire('seeking', { currentTime: 2030 });
  assert.equal(late.fire('ended', { currentTime: 2038 }).stopped, false);
});

test('BACK away from a player page goes straight back to Aurora', () => {
  const p = page('/browse/tv/100001?s=6');
  assert.equal(p.api.back(), 'leave');
  assert.equal(p.sent.at(-1).type, 'leave');
});

// Section 0 of the page script with a relay address in place, on stand-ins for the media element's src, currentSrc and
// src attribute (the element keeps its real address in `real`).
function relayPage(base = 'http://127.0.0.1:7777/relay/abc123/') {
  const listeners = {}, timers = [], real = new WeakMap();
  function Element() {}
  Element.prototype.setAttribute = function (name, value) { if (name === 'src') { real.set(this, String(value)); this.loads++; } };
  Element.prototype.getAttribute = function (name) { return name === 'src' ? (real.has(this) ? real.get(this) : null) : null; };
  function HTMLMediaElement() {}
  HTMLMediaElement.prototype = Object.create(Element.prototype);
  Object.defineProperty(HTMLMediaElement.prototype, 'src', { configurable: true,
    get() { return real.get(this) || ''; }, set(value) { real.set(this, String(value)); this.loads++; } });
  Object.defineProperty(HTMLMediaElement.prototype, 'currentSrc', { configurable: true, get() { return real.get(this) || ''; } });
  const video = Object.create(HTMLMediaElement.prototype);
  Object.assign(video, { tagName: 'VIDEO', currentTime: 0, duration: 2038, paused: false, isConnected: true, seeking: false, loads: 0, plays: 0, own: {},
    load() { this.loads++; }, play() { this.plays++; this.paused = false; return Promise.resolve(); }, pause() { this.paused = true; },
    addEventListener(type, fn) { (this.own[type] = this.own[type] || []).push(fn); },
    removeEventListener(type, fn) { this.own[type] = (this.own[type] || []).filter(f => f !== fn); } });
  const window = { addEventListener(type, fn) { (listeners[type] = listeners[type] || []).push(fn); }, auroraTvPlayer() {} };
  const context = vm.createContext({
    window, location: { pathname: '/tv/1', search: '?s=1&e=1' }, document: { title: '', querySelector: s => s === 'video' ? video : null },
    history: { pushState() {}, replaceState() {} }, setTimeout(fn) { timers.push(fn); return timers.length; }, setInterval() {},
    clearTimeout() {}, JSON, Math, Date, String, Object, WeakMap, Set, isFinite, HTMLMediaElement, Element,
    btoa: s => Buffer.from(s, 'binary').toString('base64'), unescape, encodeURIComponent
  });
  const source = readFileSync(join(__dirname, '../tv/tvplayer-page.js'), 'utf8').split("'__AURORA_RELAY__'").join(JSON.stringify(base));
  vm.runInContext(source, context);
  function fire(type, props) {
    Object.assign(video, props || {});
    const event = { type, target: video, stopped: false, stopImmediatePropagation() { this.stopped = true; }, preventDefault() {} };
    for (const fn of listeners[type] || []) { fn(event); if (event.stopped) break; }
    return event;
  }
  return { video, real: () => real.get(video), setReal: url => real.set(video, url), fire, flush: () => timers.splice(0).forEach(fn => fn()), api: window.__auroraTv };
}
const MP4 = 'https://cdn.example.com/p/token.png?x=1';
const relayOf = (base, url) => base + Buffer.from(url).toString('base64url') + '/video.mp4';

test('progressive addresses go through the relay while the site reads back its own', () => {
  const p = relayPage();
  p.video.src = MP4;
  assert.equal(p.real(), relayOf('http://127.0.0.1:7777/relay/abc123/', MP4));
  assert.equal(p.video.src, MP4);
  assert.equal(p.video.currentSrc, MP4);
  assert.equal(p.video.getAttribute('src'), MP4);
  p.video.setAttribute('src', 'https://cdn.example.com/b.mp4');
  assert.equal(p.real(), relayOf('http://127.0.0.1:7777/relay/abc123/', 'https://cdn.example.com/b.mp4'));
  for (const own of ['blob:https://watched.cx/1-2', 'https://cdn.example.com/live/index.m3u8?t=1', 'https://cdn.example.com/a.mpd',
    'https://10.0.0.6/a.mp4', 'https://cdn.example.com:8443/a.mp4', 'http://127.0.0.1:7777/relay/abc123/eA/video.mp4']) {
    p.video.src = own;
    assert.equal(p.real(), own, own);
  }
});

test('a seek in a stream set before the script moves it to the relay after the site saw the seek', () => {
  const p = relayPage();
  p.setReal(MP4);                               // the address the element had before the script came in
  p.fire('seeking', { currentTime: 1200 });
  assert.equal(p.real(), MP4);                  // not inside the site's own seeking event
  p.flush();
  assert.equal(p.real(), relayOf('http://127.0.0.1:7777/relay/abc123/', MP4));
  for (const fn of p.video.own.loadedmetadata || []) fn();
  assert.equal(p.video.currentTime, 1200);
});

test('after aurorad restarts the page takes the new relay address, and nothing else', () => {
  const p = relayPage();
  p.api.setRelay('http://127.0.0.1:7777/relay/zzz/');
  p.api.setRelay('https://evil.example/relay/abc/');
  p.video.src = MP4;
  assert.ok(p.real().startsWith('http://127.0.0.1:7777/relay/abc123/'));
  p.api.setRelay('http://127.0.0.1:7777/relay/def456/');
  p.video.src = 'https://cdn.example.com/c.png';
  assert.ok(p.real().startsWith('http://127.0.0.1:7777/relay/def456/'));
});

test('when the relay fails the site\'s own address plays from where the video was, once', () => {
  const p = relayPage();
  p.video.src = MP4;
  p.fire('seeking', { currentTime: 300 });
  p.fire('timeupdate', { currentTime: 300.5 });
  const error = p.fire('error');
  assert.equal(error.stopped, true);
  assert.equal(p.real(), MP4);
  for (const fn of p.video.own.loadedmetadata || []) fn();
  assert.equal(p.video.currentTime, 300.5);
  p.video.src = MP4;                            // the site sets it again: no second try through the relay
  assert.equal(p.real(), MP4);
  assert.equal(p.fire('error').stopped, false);
});

test('after aurorad restarts, a relayed stream that fails moves to the new relay before playing directly', () => {
  const p = relayPage();
  p.video.src = MP4;
  p.api.setRelay('http://127.0.0.1:7777/relay/def456/');      // the guard after the restart
  p.fire('seeking', { currentTime: 900 });
  const first = p.fire('error');
  assert.equal(first.stopped, true);
  assert.equal(p.real(), relayOf('http://127.0.0.1:7777/relay/def456/', MP4));
  assert.equal(p.video.src, MP4);
  const second = p.fire('error');                              // the new relay fails too: the site's own address
  assert.equal(second.stopped, true);
  assert.equal(p.real(), MP4);
});
