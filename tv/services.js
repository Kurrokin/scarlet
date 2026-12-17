'use strict';
/*
 * Aurora services: switch off LG background services that report to LG or push ads.
 *
 * Ported to Node 20 from Glasshouse (https://github.com/rorygallagher2024/glasshouse), lib/services.js.
 * MIT License, Copyright (c) 2026 Rory Gallagher. The catalog and the way services are held down are theirs;
 * see THIRD_PARTY_NOTICES.md.
 *
 * Nothing is deleted. A service is held down with a runtime mask (systemd: a symlink to /dev/null in
 * /run/systemd/transient) or by stopping its Upstart job, and the choice is kept in services-disabled.json and
 * applied again at every boot. Switching a service back on removes the mask; it starts again at the next boot
 * or when something needs it.
 *
 * Not ported: Glasshouse's LG Account and Network Device Scans switches (they hold a service down by mounting a
 * stub program or editing LG's block list, and switching them off breaks sign-in, ThinQ and device setup).
 *
 *   node services.js list | apply | recommended | on <id> | off <id>
 */

// recommended: reports to LG, pushes ads, or logs to flash. The two RAM savers are not touched by "recommended".
const CATALOG = [
  { id: 'uploadd', bin: 'uploadd', unit: 'uploadd.service', upstart: 'uploadd', recommended: true,
    title: 'Telemetry & diagnostics uploader', desc: 'Uploads crash logs, diagnostic traces and usage telemetry to LG servers.' },
  { id: 'rdxd', bin: 'rdxd', unit: 'rdxd.service', upstart: 'rdxd', recommended: true,
    title: 'Remote diagnostics daemon', desc: 'Continuously logs diagnostic traces, core dumps and event data to internal flash memory.' },
  { id: 'crashreportd', bin: 'crashreportd', unit: null, upstart: 'crashreportd', recommended: true,
    title: 'Crash reporter', desc: 'Background daemon on older webOS versions that generates automated crash reports.' },
  { id: 'contentminer', bin: 'contentminer', unit: 'contentminer.service', upstart: null, recommended: true,
    title: 'ACR content miner', desc: 'Scans and indexes on-screen audio and video content for advertising and viewing-habit telemetry.' },
  { id: 'nudge', bin: 'nudge', unit: 'nudge.service', upstart: null, recommended: true,
    title: 'LG promotions & tips pop-ups', desc: 'Pushes marketing notifications, promotional pop-ups and feature tips to the TV interface.' },
  { id: 'remotelogger', bin: 'remotelogger', unit: 'remotelogger.service', upstart: 'remotelogger', recommended: true,
    title: 'Remote logging daemon', desc: 'Ships system log messages to remote servers.' },
  { id: 'mycar', bin: 'com.webos.service.mycar', unit: 'com.webos.service.mycar.service', upstart: null, recommended: false,
    title: 'Car-to-home telematics', desc: 'Hyundai/Kia vehicle status listener. Unnecessary unless you link a connected car. Saves about 2 MB of RAM.' },
  { id: 'camera', bin: 'com.webos.service.camera2', unit: 'com.webos.service.camera.service', upstart: null, recommended: false,
    title: 'USB camera listener', desc: 'Background USB webcam detection. Unnecessary unless a webcam is attached. Saves about 2.5 MB of RAM.' }
];

const serviceBins = new Set(CATALOG.map(it => it.bin));
function create(opts) {
  opts = opts || {};
  const fs = opts.fs || require('fs');
  const path = opts.path || require('path');
  const cp = opts.cp || require('child_process');
  const base = opts.base || process.env.AURORA_BASE || '/media/developer/aurora';
  const log = opts.log || function () { console.log.apply(console, ['[services]'].concat([].slice.call(arguments))); };
  const stateFile = path.join(base, 'services-disabled.json');
  const transient = opts.transientDir || '/run/systemd/transient';
  const proc = opts.procRoot || '/proc';
  const run = opts.run || function (cmd, args) {
    return new Promise(function (resolve) { cp.execFile(cmd, args, { timeout: 8000 }, function (err) { resolve(err); }); });
  };

  function disabledList() {
    try { const l = JSON.parse(fs.readFileSync(stateFile, 'utf8')); return Array.isArray(l) ? l : []; } catch (e) { return []; }
  }
  function saveDisabled(list) {
    try { fs.mkdirSync(base, { recursive: true }); fs.writeFileSync(stateFile, JSON.stringify(list, null, 2)); return true; }
    catch (e) { log('could not save', stateFile, e.message); return false; }
  }
  function first(files) { for (const f of files) if (fs.existsSync(f)) return f; return null; }
  const systemctl = function () { return first(['/bin/systemctl', '/usr/bin/systemctl']); };
  const initctl = function () { return first(['/sbin/initctl', '/usr/sbin/initctl']); };

  // Whether this TV has the service at all
  function exists(item) {
    if (item.unit && systemctl() && first(['/etc/systemd/system/' + item.unit, '/lib/systemd/system/' + item.unit, '/usr/lib/systemd/system/' + item.unit])) return true;
    if (item.upstart && initctl() && fs.existsSync('/etc/init/' + item.upstart + '.conf')) return true;
    return false;
  }
  // A list or enforcement pass takes one /proc snapshot for every service. Always rescan
  // immediately before signalling a process because PIDs can be reused across awaits.
  function processes() {
    const bins = new Map();
    let all;
    try { all = fs.readdirSync(proc); } catch (e) { return bins; }
    all.forEach(function (p) {
      if (!/^\d+$/.test(p)) return;
      try {
        const name = path.basename(fs.readlinkSync(path.join(proc, p, 'exe')));
        if (!serviceBins.has(name)) return;
        if (!bins.has(name)) bins.set(name, []);
        bins.get(name).push(Number(p));
      } catch (e) { /* exited or inaccessible */ }
    });
    return bins;
  }
  // Recheck the executable just before a signal. A stop may already have released that PID.
  function signalHeld(held, signal) {
    const running = processes();
    held.forEach(function (it) {
      (running.get(it.bin) || []).forEach(function (pid) {
        try {
          if (path.basename(fs.readlinkSync(path.join(proc, String(pid), 'exe'))) !== it.bin) return;
          process.kill(pid, signal);
          if (signal === 'SIGKILL') log(it.id, 'did not stop, killed');
        } catch (e) { /* gone */ }
      });
    });
  }
  function maskFile(item) { return item.unit ? path.join(transient, item.unit) : null; }
  function isMasked(item) { const m = maskFile(item); return !!m && fs.existsSync(m); }

  function item(id) { return CATALOG.find(it => it.id === id) || null; }
  /* Holds these services down together (2.5.5): every mask first, then one systemd reload and one stop for all of them.
     On the C4 each reload during the TV's start took about 6 s, and each mask-reload-stop round was followed by systemd
     restarting WebAppMgr, which ended Aurora's page: with five services held one by one, Aurora was closed and reopened
     four times between 70 s and 100 s after power-on (2026-12-12). Returns the services held down. */
  async function holdDownAll(items) {
    if (!items.length) return [];
    const sc = systemctl(), ic = initctl(), units = [], held = [];
    for (const it of items) {
      if (sc && it.unit) {
        try {
          fs.mkdirSync(transient, { recursive: true });
          const m = maskFile(it);
          if (!fs.existsSync(m)) fs.symlinkSync('/dev/null', m);
        } catch (e) { log('could not mask', it.id, e.message); continue; }
        units.push(it.unit);
      }
      held.push(it);
    }
    if (units.length) {
      await run(sc, ['daemon-reload']);
      await run(sc, ['stop'].concat(units));
    }
    for (const it of held) if (ic && it.upstart) await run(ic, ['stop', it.upstart]);
    if (held.length) {
      signalHeld(held, 'SIGTERM');
      // Some ignore SIGTERM. Give them a grace period, then take a fresh snapshot.
      await new Promise(function (r) { setTimeout(r, opts.killWaitMs === undefined ? 3000 : opts.killWaitMs); });
      signalHeld(held, 'SIGKILL');
    }
    return held;
  }
  // Lets one service run again (it starts at the next boot or when something needs it)
  async function release(it) {
    const sc = systemctl();
    if (sc && it.unit) {
      const m = maskFile(it);
      try { if (fs.existsSync(m)) fs.unlinkSync(m); } catch (e) { log('could not unmask', it.id, e.message); return false; }
      await run(sc, ['daemon-reload']);
    }
    return true;
  }

  function list() {
    const off = disabledList(), running = processes();
    return CATALOG.map(function (c) {
      return { id: c.id, title: c.title, desc: c.desc, recommended: c.recommended, present: exists(c),
        running: running.has(c.bin), disabled: off.indexOf(c.id) >= 0 };
    });
  }
  let changes = Promise.resolve();
  function serialize(change) {
    const next = changes.then(change);
    changes = next.catch(function () {});
    return next;
  }
  function set(id, on) {
    return serialize(function () { return changeService(id, on); });
  }
  async function changeService(id, on) {   // on = let it run; off = hold it down
    const it = item(id);
    if (!it) return { ok: false, id: id, title: id, error: 'unknown service' };
    if (!exists(it)) return { ok: false, id: id, title: it.title, error: 'this TV does not have it' };
    const off = disabledList().filter(function (x) { return x !== id; });
    let ok;
    if (on) ok = await release(it);
    else { off.push(id); ok = (await holdDownAll([it])).length === 1; }
    if (!ok) return { ok: false, id: id, title: it.title, error: 'could not change it' };
    if (!saveDisabled(off)) return { ok: false, id: id, title: it.title, error: 'changed now, but could not save the choice for the next boot' };
    log(id, on ? 'allowed to run' : 'held down');
    return { ok: true, id: id, title: it.title, disabled: !on };
  }
  async function applyRecommended() {
    const out = [];
    for (const c of CATALOG) {
      if (!c.recommended) continue;
      if (!exists(c)) continue;   // not on this TV: nothing to do, and not a failure
      out.push(await set(c.id, false));
    }
    return out;
  }
  // Boot, and every few minutes: hold down again whatever is in the list (the mask lives in /run and is gone after a reboot)
  function apply() { return serialize(applyHeld); }
  async function applyHeld() {
    const off = disabledList(), todo = [];
    let running;
    for (const id of off) {
      const it = item(id);
      if (!it || !exists(it)) continue;
      if (!isMasked(it)) { todo.push(it); continue; }
      if (!running) running = processes();
      if (running.has(it.bin)) todo.push(it);
    }
    return (await holdDownAll(todo)).map(function (it) { return it.id; });
  }
  function start() {
    apply().then(function (d) { if (d.length) log('held down at start:', d.join(', ')); }).catch(function () {});
    const t = setInterval(function () { apply().catch(function () {}); }, 5 * 60000);
    if (t.unref) t.unref();
  }

  return { list: list, set: set, apply: apply, applyRecommended: applyRecommended, start: start, catalog: CATALOG };
}

module.exports = create;
create.CATALOG = CATALOG;

if (require.main === module) {
  const s = create({});
  const cmd = process.argv[2] || 'list', id = process.argv[3];
  (async function () {
    if (cmd === 'apply') console.log('held down:', (await s.apply()).join(', ') || 'nothing to do');
    else if (cmd === 'recommended') console.log(JSON.stringify(await s.applyRecommended(), null, 2));
    else if (cmd === 'on' || cmd === 'off') console.log(JSON.stringify(await s.set(id, cmd === 'on')));
    else s.list().forEach(function (x) { console.log((x.disabled ? '[off] ' : x.present ? '[on]  ' : '[n/a] ') + x.id + ' - ' + x.title + (x.running ? ' (running)' : '')); });
    process.exit(0);
  })().catch(function (e) { console.error(e && e.stack || e); process.exit(1); });
}
