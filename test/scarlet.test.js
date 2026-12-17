'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const source = file => fs.readFileSync(path.join(__dirname, '..', file), 'utf8');

function shortcuts() {
  const code = source('tv/aurorad.js');
  const env = { actualForeground: 'com.aurora.scarlet', overlayVisible: false,
    setTimeout, clearTimeout, send(res, status, data) { res.reply = data.key; } };
  vm.runInNewContext(code.slice(code.indexOf('const SCARLET ='), code.indexOf('function openHome()')), env);
  return env;
}

test('Scarlet receives a shortcut once, only in front and with no overlay', () => {
  const h = shortcuts(), res = new EventEmitter();
  h.waitForScarlet(res);
  h.actualForeground = 'com.webos.app.hdmi3';
  assert.equal(h.scarletKey('quick'), false);
  h.actualForeground = 'com.aurora.scarlet';
  h.overlayVisible = true;
  assert.equal(h.scarletKey('inputs'), false);
  h.overlayVisible = false;
  assert.equal(h.scarletKey('quick'), true);
  assert.equal(res.reply, 'quick');
  assert.equal(h.scarletKey('quick'), false);
});

test('Stale or disconnected Scarlet requests leave the original overlay usable', () => {
  const h = shortcuts(), a = new EventEmitter(), b = new EventEmitter();
  h.waitForScarlet(a);
  h.waitForScarlet(b);
  assert.equal(a.reply, '');
  a.emit('close');
  assert.equal(h.scarletKey('home'), true);
  assert.equal(b.reply, 'home');
  const c = new EventEmitter();
  h.waitForScarlet(c);
  c.emit('close');
  assert.equal(h.scarletKey('inputs'), false);
});

function initial(...args) {
  let frame;
  const A = { S: {}, pushLayer() {} };
  const document = { createElement(tag) {
    if (tag === 'iframe') return frame = {};
    return { appendChild() {} };
  } };
  vm.runInNewContext(source('app/catalog.js'), { window: { Aurora: A }, document, MutationObserver: class {} });
  A.openCatalog(...args);
  return JSON.parse(JSON.stringify(frame.catalog.initial));
}

test('Catalog handoff preserves explicit episode and season without constructing a playback URL', () => {
  assert.deepEqual(initial('tv', 'tv-124', 11, 2), { id: 'tv-124', ep: 11, season: 2, play: true });
  assert.deepEqual(initial('anime', 'example-id', 3, 1), { id: 'example-id', ep: 3, play: true });
  assert.deepEqual(initial('tv', 'movie-88'), { id: 'movie-88' });
  assert.equal(initial('tv'), null);
  assert.equal(initial('tv', 'https://invalid.example', 1), null);
  assert.equal(initial('anime', '../escape', 1), null);
  assert.deepEqual(initial('tv', 'tv-2', -4), { id: 'tv-2' });
});

test('Home choice is opt-in and falls back when Scarlet is unavailable', async () => {
  const sourceCode = source('tv/aurorad.js');
  const calls = [];
  const env = { homeRequest: null, settings: {}, panelRequest: false, tvPower: '', performance,
    noteActivity() {}, log() {}, isPictureOff: () => false, scarletKey: () => false,
    SCARLET: 'scarlet', launcherId: () => 'aurora', launch: async id => {
      calls.push(id);
      return { returnValue: id === 'aurora' };
    } };
  vm.runInNewContext(sourceCode.slice(sourceCode.indexOf('function primaryHomeId()'), sourceCode.indexOf('function isLauncher(id)')), env);
  assert.equal(env.primaryHomeId(), 'aurora');
  await env.openHome();
  assert.deepEqual(calls, ['aurora']);
  env.settings.scarletHome = true;
  assert.equal(env.primaryHomeId(), 'scarlet');
  await env.openHome();
  assert.deepEqual(calls, ['aurora','scarlet','aurora']);
  env.launch = async id => ({ returnValue: true, id });
  assert.equal((await env.launchHome()).id, 'scarlet');
  env.settings.scarletHome = false;
  assert.equal((await env.launchHome()).id, 'aurora');
});
