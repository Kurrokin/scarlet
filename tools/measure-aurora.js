#!/usr/bin/env node
/* Measures Aurora on the TV (2.6.3): memory of its processes, and frame pacing while Home moves, while Quick Settings
 * opens and while the input picker opens. Run on the TV next to tools/cdp.js (copied to /tmp):
 *   node /tmp/measure-aurora.js [memory|home|quick|inputs|hdmi3|all]
 * "hdmi3" requires permission, HDMI 3 already selected and a hidden, idle overlay. It never switches inputs.
 * "home", "quick" and "inputs" change what is on screen: Aurora comes in front, Quick Settings / the input picker open
 * and close again. Frames are requestAnimationFrame callbacks in the page that animates (what the renderer produced,
 * not what the panel showed). */
'use strict';
const fs = require('fs');
const http = require('http');
const { execSync } = require('child_process');
const { json, connect } = require('./cdp');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const what = process.argv[2] || 'all';

function cmd(name) {
  return new Promise(resolve => http.get({ host: '127.0.0.1', port: 7777, path: '/cmd/' + name, timeout: 4000 }, res => { res.resume(); res.on('end', resolve); }).on('error', resolve));
}
function processes() {
  const rows = [];
  for (const pid of fs.readdirSync('/proc').filter(n => /^\d+$/.test(n))) {
    let args, status, rollup = '';
    try { args = fs.readFileSync('/proc/' + pid + '/cmdline', 'utf8').split('\0').join(' '); status = fs.readFileSync('/proc/' + pid + '/status', 'utf8'); } catch (_) { continue; }
    try { rollup = fs.readFileSync('/proc/' + pid + '/smaps_rollup', 'utf8'); } catch (_) { /* older kernels */ }
    const kb = (text, key) => { const m = new RegExp('^' + key + ':\\s+(\\d+) kB', 'm').exec(text); return m ? +m[1] : 0; };
    let name = '';
    if (/aurora\/aurorad\.js/.test(args)) name = 'aurorad (Node)';
    else if (/--app-id=com\.aurora\.launcher/.test(args)) name = 'launcher page (renderer)';
    else if (/--app-id=com\.aurora\.cc/.test(args)) name = 'overlay page (renderer)';
    else if (/--app-id=com\.aurora\.tvplayer/.test(args)) name = 'TV player page (renderer)';
    else if (/^\/usr\/bin\/WebAppMgr(?! --type)/.test(args)) name = 'WebAppMgr browser process (shared by all web apps)';
    if (name) rows.push({ name, pid: +pid, rssMB: kb(status, 'VmRSS') / 1024, pssMB: kb(rollup, 'Pss') / 1024, swapMB: kb(status, 'VmSwap') / 1024 });
  }
  return rows;
}
async function page(part) {
  const list = await json('/json/list');
  const p = list.find(x => x.type === 'page' && x.url.includes(part));
  return p ? connect(p.webSocketDebuggerUrl) : null;
}
async function evaluate(cdp, expression) {
  const r = await cdp.send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  return r.exceptionDetails ? null : r.result.value;
}
const RECORDER = `(() => { const s = window.__frames = { t: [], on: true }; const tick = t => { if (!s.on) return; s.t.push(t); requestAnimationFrame(tick); }; requestAnimationFrame(tick); return true; })()`;
function stats(times) {
  const gaps = times.slice(1).map((t, i) => t - times[i]);
  if (!gaps.length) return null;
  const sorted = gaps.slice().sort((a, b) => a - b), span = times[times.length - 1] - times[0];
  return { frames: times.length, seconds: +(span / 1000).toFixed(2), fps: +((gaps.length * 1000) / span).toFixed(1),
    avgMs: +(span / gaps.length).toFixed(1), p95Ms: +sorted[Math.floor(sorted.length * .95)].toFixed(1), worstMs: +sorted[sorted.length - 1].toFixed(1),
    over25ms: gaps.filter(g => g > 25).length };
}
async function record(cdp, during) {
  await evaluate(cdp, RECORDER);
  await during();
  const times = await evaluate(cdp, '(() => { const s = window.__frames; s.on = false; return s.t; })()');
  return stats(times || []);
}
async function key(cdp, code) {
  await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', windowsVirtualKeyCode: code, nativeVirtualKeyCode: code });
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', windowsVirtualKeyCode: code, nativeVirtualKeyCode: code });
}
(async () => {
  const out = {};
  if (what === 'hdmi3') {
    // With explicit permission only. Measure the first and second visible seconds separately.
    const front = () => JSON.parse(execSync("luna-send -n 1 -w 2000 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null")).appId;
    for (const name of ['control-center','control-center','control-center','inputs']) {
      const c = await page('com.aurora.cc/overlay.html');
      if (!c) throw Error('Need an idle overlay');
      let requested = false;
      try {
        if (front() !== 'com.webos.app.hdmi3' || !await evaluate(c, 'document.hidden && !Aurora.S.cc && !Aurora.S.layers.length'))
          throw Error('Need HDMI 3 and an idle overlay');
        await evaluate(c, `(()=>{
          const s=window.__auroraFPS={frames:[],tasks:[]};
          if(PerformanceObserver.supportedEntryTypes.includes('longtask')){
            const obs=new PerformanceObserver(list=>{
              for(const t of list.getEntries())s.tasks.push([Math.round(t.startTime),Math.round(t.duration)]);
            });
            obs.observe({type:'longtask'});
            s.stop=()=>obs.disconnect();
          }
          function frame(t){
            if(window.__auroraFPS!==s)return;
            if(!document.hidden){
              if(!s.frames.length)s.first=Date.now();
              s.frames.push(t);
              if(t-s.frames[0]>=2000)return;
            }
            requestAnimationFrame(frame);
          }
          requestAnimationFrame(frame);
          return true;
        })()`);
        const start=Date.now();
        requested = true;
        await cmd(name); await sleep(2700);
        const {frames:t,first,level,glass,menu,tasks}=await evaluate(c, `({...window.__auroraFPS,glass:document.body.classList.contains('bakedGlass'),level:document.documentElement.dataset.screenGlass,menu:Aurora.S.cc?'control-center':Aurora.S.layers.some(l=>l.inputPicker)?'inputs':''})`);
        if(menu!==name)throw Error('Menu changed during measurement');
        const i=t.findIndex(v=>v-t[0]>=1000), end=t.length-1;
        if(i<1 || end<=i || t[end]-t[0]<2000)throw Error('Incomplete sample');
        const gaps=t.slice(1).map((v,j)=>[Math.round(t[j]-t[0]),Math.round(v-t[j])]).filter(g=>g[1]>40);
        console.log(JSON.stringify({name,firstMs:first-start,level,glass,opening:[i,t[i]-t[0]],steady:[end-i,t[end]-t[i]],gaps,tasks:tasks.map(([t0,d])=>[Math.round(t0-t[0]),d])}));
      } finally {
        try {
          const own=requested && await evaluate(c,`(window.__auroraFPS?.stop?.(),delete window.__auroraFPS,!document.hidden && (Aurora.S.cc?'control-center':Aurora.S.layers.some(l=>l.inputPicker)?'inputs':''))`);
          if(own===name && ['com.webos.app.hdmi3','com.aurora.cc'].includes(front()))await cmd(name);
        } finally { c.close(); }
      }
      await sleep(1300);
    }
    process.exit(0);
  }
  if (what === 'memory' || what === 'all') {
    out.memory = processes();
    out.meminfo = execSync("grep -E 'MemTotal|MemAvailable|SwapTotal|SwapFree' /proc/meminfo").toString().trim().split('\n');
    const launcher = await page('com.aurora.launcher/index.html');
    if (launcher) { out.launcherHeapMB = await evaluate(launcher, 'performance.memory ? +(performance.memory.usedJSHeapSize / 1048576).toFixed(1) : null'); launcher.close(); }
  }
  if (what === 'home' || what === 'all') {
    await cmd('launcher'); await sleep(2500);
    const launcher = await page('com.aurora.launcher/index.html');
    out.homeMoves = await record(launcher, async () => { for (let i = 0; i < 8; i++) { await key(launcher, 39); await sleep(260); } for (let i = 0; i < 8; i++) { await key(launcher, 37); await sleep(260); } });
    launcher.close();
  }
  // Quick Settings and the input picker over what is in front (over HDMI: the overlay page). The recorder goes in first, so
  // the opening itself is measured from its first frame.
  async function overlayRun(command) {
    let overlay = await page('com.aurora.cc/overlay.html');
    if (!overlay) { await cmd(command); await sleep(1800); await cmd(command); await sleep(1500); overlay = await page('com.aurora.cc/overlay.html'); }
    if (!overlay) return null;
    const result = await record(overlay, async () => { await cmd(command); await sleep(1000); });
    overlay.close();
    await cmd(command); await sleep(1500);
    return result;
  }
  if (what === 'quick' || what === 'all') {
    out.quickSettingsOpen = [];
    for (let i = 0; i < 3; i++) out.quickSettingsOpen.push(await overlayRun('control-center'));
  }
  if (what === 'inputs' || what === 'all') {
    out.inputPickerOpen = [];
    for (let i = 0; i < 3; i++) out.inputPickerOpen.push(await overlayRun('inputs'));
  }
  console.log(JSON.stringify(out, null, 1));
  process.exit(0);
})().catch(err => { console.error('ERR', err.message); process.exit(1); });
