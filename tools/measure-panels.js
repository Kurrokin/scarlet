#!/usr/bin/env node
/* How fast and how smoothly Quick Settings, the input picker and Recently opened come over what is on screen (HDMI 3).
 * Only with the owner's permission: it opens and closes the three panels on the TV. It never switches inputs, chooses
 * anything or changes a setting. Run on the TV next to tools/cdp.js:
 *   node measure-panels.js [warm runs, default 3]
 * Per opening, in ms after the button's command: the page's first visible frame, the panel in the page, and the frames of the
 * first and second second (requestAnimationFrame: what the page produced). "gpu" is the share of time the GPU was busy. */
'use strict';
const fs = require('fs');
const http = require('http');
const { execFileSync } = require('child_process');
const { json, connect } = require('./cdp');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const CC = 'com.aurora.cc';

function cmd(name) {
  return new Promise(resolve => http.get({ host: '127.0.0.1', port: 7777, path: '/cmd/' + name, timeout: 6000 },
    res => { res.resume(); res.on('end', resolve); }).on('error', resolve));
}
function luna(uri, params) {
  try { return JSON.parse(execFileSync('luna-send', ['-n', '1', '-w', '3000', uri, JSON.stringify(params)], { stdio: ['ignore', 'pipe', 'ignore'] })); }
  catch (_) { return {}; }
}
const front = () => luna('luna://com.webos.applicationManager/getForegroundAppInfo', {}).appId;
// Mali's own counters: busy and idle time since the last read by its frequency governor.
function gpu() {
  try {
    const t = fs.readFileSync('/sys/kernel/debug/mali0/dvfs_utilization', 'utf8');
    const n = t.match(/\d+/g).map(Number);
    return { busy: n[0], idle: n[1], text: t.trim().replace(/\s+/g, ' ') };
  } catch (_) { return null; }
}
async function load(ms) {
  const shares = [];
  for (let at = 0; at < ms; at += 200) {
    const g = gpu();
    if (g && g.busy + g.idle) shares.push(g.busy / (g.busy + g.idle));
    await sleep(200);
  }
  return shares.length ? Math.round(100 * shares.reduce((a, b) => a + b, 0) / shares.length) + ' %' : '?';
}
async function overlay() {
  const list = await json('/json/list').catch(() => []);
  const p = list.find(x => x.type === 'page' && x.url.includes(CC + '/overlay.html'));
  return p ? connect(p.webSocketDebuggerUrl) : null;
}
async function evaluate(c, expression) {
  const r = await c.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  return r.exceptionDetails ? null : r.result.value;
}
const OPEN = "(Aurora.S.cc ? 'control-center' : Aurora.S.layers.some(l => l.inputPicker) ? 'inputs' : Aurora.S.layers.length ? 'recents' : '')";
const RECORD = `(() => {
  const s = window.__panel = { t: [], long: [], shown: 0, first: 0 };
  try { s.obs = new PerformanceObserver(l => l.getEntries().forEach(e => s.long.push([e.startTime, e.duration]))); s.obs.observe({ type: 'longtask' }); } catch (e) {}
  (function frame(t) {
    if (window.__panel !== s) return;
    if (!document.hidden) {
      if (!s.first) s.first = Date.now();
      if (!s.shown && window.Aurora && ${OPEN}) s.shown = Date.now();
      s.t.push(t);
      if (t - s.t[0] > 2100) return;
    }
    requestAnimationFrame(frame);
  })(performance.now());
  return true;
})()`;
function pace(t, from, to) {
  const v = t.filter(x => x - t[0] >= from && x - t[0] <= to);
  if (v.length < 2) return null;
  const gaps = v.slice(1).map((x, i) => x - v[i]);
  return { fps: +(gaps.length * 1000 / (v[v.length - 1] - v[0])).toFixed(1), worst: Math.round(Math.max(...gaps)), late: gaps.filter(g => g > 25).length };
}
async function close(name) {
  const c = await overlay();
  if (!c) return;
  const open = await evaluate(c, 'document.hidden ? "" : ' + OPEN);
  if (open === 'recents') {
    for (const type of ['rawKeyDown', 'keyUp']) await c.send('Input.dispatchKeyEvent', { type, windowsVirtualKeyCode: 461, nativeVirtualKeyCode: 461 });
  } else if (open) await cmd(name);
  c.close();
}
async function once(name, cold) {
  if (cold) { luna('luna://com.webos.applicationManager/closeByAppId', { id: CC }); await sleep(1500); }
  let c = await overlay();
  const fresh = !c;
  if (c) await evaluate(c, RECORD);
  const sent = Date.now();
  cmd(name);
  while (!c && Date.now() - sent < 9000) { await sleep(15); c = await overlay(); }
  if (!c) return { name, error: 'did not open' };
  if (fresh) while (!await evaluate(c, `document.readyState !== 'loading' && !!window.Aurora && ${RECORD}`) && Date.now() - sent < 9000) await sleep(15);
  const busy = await load(2600);
  const r = await evaluate(c, `(() => { const s = window.__panel; delete window.__panel; if (s.obs) s.obs.disconnect();
    return { t: s.t, long: s.long, first: s.first, shown: s.shown, origin: performance.timeOrigin, open: ${OPEN}, glass: document.body.classList.contains('bakedGlass') }; })()`);
  c.close();
  await close(name);
  await sleep(1600);
  if (!r || !r.t.length) return { name, page: fresh ? 'new' : 'kept', error: 'never visible' };
  return { name, page: fresh ? 'new' : 'kept', firstFrame: r.first - sent, panel: r.shown ? r.shown - sent : null, opened: r.open, glass: r.glass,
    firstSecond: pace(r.t, 0, 1000), secondSecond: pace(r.t, 1000, 2000), gpu: busy,
    gaps: r.t.slice(1).map((t, i) => [Math.round(r.t[i] - r.t[0]), Math.round(t - r.t[i])]).filter(g => g[1] > 25),
    tasks: r.long.map(e => [Math.round(e[0] - r.t[0]), Math.round(e[1])]).filter(e => e[0] > -1500) };
}
(async () => {
  const runs = Number(process.argv[2]) || 3, origin = front();
  if (!/^com\.webos\.app\.hdmi/.test(origin || '')) throw new Error('An HDMI input must be on screen, not ' + origin);
  console.log(JSON.stringify({ origin, gpu: gpu() && gpu().text, idleGpu: await load(2000) }));
  for (const name of ['control-center', 'inputs', 'recents']) {
    for (let i = 0; i <= runs; i++) {
      if (front() !== origin) throw new Error('The input is no longer in front');
      console.log(JSON.stringify(await once(name, i === 0)));
    }
  }
  process.exit(0);
})().catch(err => { console.error('ERR', err.message); process.exit(1); });
