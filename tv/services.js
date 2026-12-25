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
  // LG Sports (Scarlet, 2026-12-21, the owner: "block LG Sports"). The Luna hub starts both on demand and they have no
  // systemd or Upstart job, so they are held down with a stub mounted over the program. Nothing is deleted; unmounting
  // puts LG's own program back. The C4 ran /usr/sbin/sportsalarm all the time (alerts through push.lgtviot.com).
  { id: 'sportsalarm', bin: 'sportsalarm', unit: null, upstart: null, stub: '/usr/sbin/sportsalarm', recommended: true,
    title: 'LG Sports alerts', desc: 'Pushes LG Sports scores and match alerts over the picture. Held down, LG Sports is blocked.' },
  { id: 'sportsalert', bin: null, cmd: '/usr/palm/services/com.webos.service.sportsalert', unit: null, upstart: null,
    stub: '/usr/palm/services/com.webos.service.sportsalert/index.js', stubKind: 'js', recommended: true,
    title: 'LG Sports team alerts', desc: 'Schedules LG Sports team alerts from your LG account and reports them to LG.' },
  { id: 'mycar', bin: 'com.webos.service.mycar', unit: 'com.webos.service.mycar.service', upstart: null, recommended: false,
    title: 'Car-to-home telematics', desc: 'Hyundai/Kia vehicle status listener. Unnecessary unless you link a connected car. Saves about 2 MB of RAM.' },
  { id: 'camera', bin: 'com.webos.service.camera2', unit: 'com.webos.service.camera.service', upstart: null, recommended: false,
    title: 'USB camera listener', desc: 'Background USB webcam detection. Unnecessary unless a webcam is attached. Saves about 2.5 MB of RAM.' }
];

const serviceBins = new Set(CATALOG.map(it => it.bin).filter(Boolean));
const JS_HOSTS = new Set(['node', 'run-js-service']);
const STUBS = { sh: '#!/bin/sh\n# Aurora: held down. Unmount this file to restore the original program.\nexit 0\n',
  js: '// Aurora: held down. Unmount this file to restore the original service.\nprocess.exit(0);\n' };
function procKey(it) { return it.bin || 'cmd:' + it.id; }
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
    if (item.stub && fs.existsSync(item.stub)) return true;
    return false;
  }
  const cmdItems = CATALOG.filter(it => it.cmd);
  function cmdline(pid) {
    try { return String(fs.readFileSync(path.join(proc, String(pid), 'cmdline'), 'utf8')).split('\0'); } catch (e) { return []; }
  }
  // Whether this PID is still the service: its program, or for a JavaScript service its host with the service folder.
  function matches(it, pid, exe) {
    if (it.bin) return exe === it.bin;
    return JS_HOSTS.has(exe) && cmdline(pid).some(function (arg) { return arg === it.cmd || arg.indexOf(it.cmd + '/') === 0; });
  }
  // A list or enforcement pass takes one /proc snapshot for every service. Always rescan
  // immediately before signalling a process because PIDs can be reused across awaits.
  function processes() {
    const bins = new Map();
    let all;
    try { all = fs.readdirSync(proc); } catch (e) { return bins; }
    function add(key, pid) { if (!bins.has(key)) bins.set(key, []); bins.get(key).push(pid); }
    all.forEach(function (p) {
      if (!/^\d+$/.test(p)) return;
      try {
        const name = path.basename(fs.readlinkSync(path.join(proc, p, 'exe')));
        if (serviceBins.has(name)) return add(name, Number(p));
        if (!JS_HOSTS.has(name) || !cmdItems.length) return;
        cmdItems.forEach(function (it) { if (matches(it, p, name)) add(procKey(it), Number(p)); });
      } catch (e) { /* exited or inaccessible */ }
    });
    return bins;
  }
  // Recheck the executable just before a signal. A stop may already have released that PID.
  function signalHeld(held, signal) {
    const running = processes();
    let sent = 0;
    held.forEach(function (it) {
      (running.get(procKey(it)) || []).forEach(function (pid) {
        try {
          if (!matches(it, pid, path.basename(fs.readlinkSync(path.join(proc, String(pid), 'exe'))))) return;
          process.kill(pid, signal);
          sent++;
          if (signal === 'SIGKILL') log(it.id, 'did not stop, killed');
        } catch (e) { /* gone */ }
      });
    });
    return sent;
  }
  function maskFile(item) { return item.unit ? path.join(transient, item.unit) : null; }
  // Mount points from the mount table (octal escapes as the kernel writes them).
  function mountPoints() {
    const out = new Set();
    let text = '';
    try { text = String(fs.readFileSync(opts.mountinfo || '/proc/self/mountinfo', 'utf8')); } catch (e) { return out; }
    text.split('\n').forEach(function (line) {
      const point = line.split(' ')[4];
      if (point) out.add(point.replace(/\\(\d{3})/g, function (_, o) { return String.fromCharCode(parseInt(o, 8)); }));
    });
    return out;
  }
  function isStubbed(item, points) { return !!item.stub && (points || mountPoints()).has(item.stub); }
  function isMasked(item) {
    if (item.stub) return isStubbed(item);
    const m = maskFile(item); return !!m && fs.existsSync(m);
  }
  function stubFile(item) {
    const kind = item.stubKind === 'js' ? 'js' : 'sh', file = path.join(base, 'stubs', 'held-down.' + kind);
    if (fs.existsSync(file) && String(fs.readFileSync(file, 'utf8')) === STUBS[kind]) return file;
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, STUBS[kind], { mode: kind === 'sh' ? 0o755 : 0o644 });
    if (fs.chmodSync) fs.chmodSync(file, kind === 'sh' ? 0o755 : 0o644);
    return file;
  }
  async function stub(item) {
    if (isStubbed(item)) return true;
    let file;
    try { file = stubFile(item); } catch (e) { log('could not write the stub for', item.id, e.message); return false; }
    const err = await run('/bin/mount', ['--bind', file, item.stub]);
    if (err) { log('could not hold down', item.id, err.message || err); return false; }
    return true;
  }

  function item(id) { return CATALOG.find(it => it.id === id) || null; }
  /* Holds these services down together (2.5.5): every mask first, then one systemd reload and one stop for all of them.
     On the C4 each reload during the TV's start took about 6 s, and each mask-reload-stop round was followed by systemd
     restarting WebAppMgr, which ended Aurora's page: with five services held one by one, Aurora was closed and reopened
     four times between 70 s and 100 s after power-on (2026-12-12). A mask that is there already needs no reload: after each one LG's
     lsm-ready.service stops and starts WebAppMgr, and YouTube ends in the middle of a video (2026-12-25: LG starts its uploader
     again after every standby, masked or not). Returns the services held down. */
  async function holdDownAll(items) {
    if (!items.length) return [];
    const sc = systemctl(), ic = initctl(), units = [], held = [];
    for (const it of items) {
      if (it.stub) {
        if (await stub(it)) held.push(it);
        continue;
      }
      if (sc && it.unit) {
        try {
          fs.mkdirSync(transient, { recursive: true });
          const m = maskFile(it);
          if (!fs.existsSync(m)) { fs.symlinkSync('/dev/null', m); units.push(it.unit); }
        } catch (e) { log('could not mask', it.id, e.message); continue; }
      }
      held.push(it);
    }
    if (units.length) {
      await run(sc, ['daemon-reload']);
      await run(sc, ['stop'].concat(units));
    }
    for (const it of held) if (ic && it.upstart) await run(ic, ['stop', it.upstart]);
    // Some ignore SIGTERM. Give them a grace period, then take a fresh snapshot (only when something was signalled).
    if (held.length && signalHeld(held, 'SIGTERM')) {
      await new Promise(function (r) { setTimeout(r, opts.killWaitMs === undefined ? 3000 : opts.killWaitMs); });
      signalHeld(held, 'SIGKILL');
    }
    return held;
  }
  // Lets one service run again (it starts at the next boot or when something needs it)
  async function release(it) {
    if (it.stub) {
      if (!isStubbed(it)) return true;
      for (let i = 0; i < 4 && isStubbed(it); i++) await run('/bin/umount', [it.stub]);   // stacked mounts unwind one by one
      if (isStubbed(it)) await run('/bin/umount', ['-l', it.stub]);
      if (isStubbed(it)) { log('could not unmount the stub for', it.id); return false; }
      return true;
    }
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
        running: running.has(procKey(c)), disabled: off.indexOf(c.id) >= 0 };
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
  /* All recommended services in one pass: one reload, one grace period (one by one it took 3 s each, past the screens' wait). */
  function applyRecommended() {
    return serialize(async function () {
      const items = CATALOG.filter(function (c) { return c.recommended && exists(c); });   // absent: nothing to do, not a failure
      const held = new Set((await holdDownAll(items)).map(function (it) { return it.id; }));
      const saved = !held.size || saveDisabled(disabledList().filter(function (id) { return !held.has(id); }).concat(Array.from(held)));
      return items.map(function (it) {
        if (!held.has(it.id)) return { ok: false, id: it.id, title: it.title, error: 'could not change it' };
        return saved ? { ok: true, id: it.id, title: it.title, disabled: true }
          : { ok: false, id: it.id, title: it.title, error: 'changed now, but could not save the choice for the next boot' };
      });
    });
  }
  function held(id) { return disabledList().indexOf(id) >= 0; }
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
      if (running.has(procKey(it))) todo.push(it);
    }
    return (await holdDownAll(todo)).map(function (it) { return it.id; });
  }
  /* Services the owner wants held down by default (LG Sports). Each is added once; allowing it again later is respected,
     because services-defaults.json remembers that the default was already applied. */
  function seedDefaults() {
    const ids = (opts.defaultHeld || []).filter(function (id) { return !!item(id); });
    if (!ids.length) return;
    const markFile = path.join(base, 'services-defaults.json');
    let done = [];
    try { done = JSON.parse(fs.readFileSync(markFile, 'utf8')); if (!Array.isArray(done)) done = []; } catch (e) { done = []; }
    const todo = ids.filter(function (id) { return done.indexOf(id) < 0; });
    if (!todo.length) return;
    const off = disabledList();
    todo.forEach(function (id) { if (off.indexOf(id) < 0) off.push(id); });
    if (!saveDisabled(off)) return;
    try { fs.writeFileSync(markFile, JSON.stringify(done.concat(todo))); } catch (e) { log('could not save', markFile, e.message); }
    log('held down by default:', todo.join(', '));
  }
  function start() {
    try { seedDefaults(); } catch (e) { log('default services:', e.message); }
    apply().then(function (d) { if (d.length) log('held down at start:', d.join(', ')); }).catch(function () {});
    const t = setInterval(function () { apply().catch(function () {}); }, 5 * 60000);
    if (t.unref) t.unref();
  }

  return { list: list, set: set, held: held, apply: apply, applyRecommended: applyRecommended, start: start, catalog: CATALOG };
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
