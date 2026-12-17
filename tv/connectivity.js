'use strict';

// Only feature-specific units are managed. The network stack, Luna, SAM and the launcher stay available.
const GROUPS = {
  airplay: /^(?:airplay(?:d|2|-adaptor)?|com\.webos\.service\.airplay(?:2|[.-]adaptor)?)\.(?:service|socket)$/i,
  chromecast: /^(?:chromecast(?:d|-provisioning)?|cast-provisioning|com\.webos\.(?:service\.)?chromecast(?:\.cell|[.-]provisioning)?)\.(?:service|socket)$/i,
  miracast: /^(?:miracast(?:d|-adaptor)?|wfd(?:-adaptor)?|com\.webos\.service\.(?:miracast|wifidisplay|wfd))\.(?:service|socket)$/i,
  discovery: /^(?:netscan(?:d)?|device-discovery|ssdp-discovery-lgtv|com\.webos\.service\.(?:netscan|devicediscovery|networkdevice(?:scan|discovery)))\.(?:service|socket)$/i,
  voice: /^(?:farfield(?:voice|voiced)?|voice-listener|voiceconductor|voiceinput|wakeword(?:d)?|com\.webos\.service\.(?:farfieldvoice|voicelistener|wakeword))\.(?:service|socket)$/i
};
const DEFAULTS = { airplay: false, chromecast: false, miracast: false, discovery: false, voice: false, webos: true };

module.exports = function createConnectivity(options) {
  const fs = options.fs || require('fs'), path = options.path || require('path');
  const run = options.run, log = options.log;
  const runtime = options.runtime || '/run/aurora-connectivity';
  // Runtime control units take precedence over the retail firmware's /etc/systemd/system units.
  const masks = options.masks || '/run/systemd/system.control';
  const individualMasks = options.individualMasks || '/run/systemd/transient';
  const preferences = path.join(options.base, 'connectivity.json');
  const registry = path.join(runtime, 'masks.json');
  const directPolicy = path.join(options.base, 'wifi-direct-guard.json');
  const directState = path.join(runtime, 'wifi-direct.json');
  const optional = new Set(options.optional || []);
  function read(file) {
    try {
      const value = JSON.parse(fs.readFileSync(file, 'utf8'));
      if (value && typeof value === 'object' && !Array.isArray(value)) return value;
    } catch (_) {}
    return {};
  }
  function write(file, value) {
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file + '.tmp', JSON.stringify(value, null, 2));
    fs.renameSync(file + '.tmp', file);
  }
  function maskTarget(file) { try { return fs.readlinkSync(file); } catch (_) { return ''; } }
  const desired = { ...DEFAULTS };
  const saved = read(preferences);
  for (const key of Object.keys(desired)) if (typeof saved[key] === 'boolean') desired[key] = saved[key];
  let status = null, initialRead = null, queue = Promise.resolve(), needsReload = false;
  function serialize(fn) {
    const job = queue.then(fn);
    queue = job.catch(err => log('Feature controls:', err.message));
    return job;
  }
  const unitName = /^[a-zA-Z0-9_.-]+\.(?:service|socket)$/;
  function supports(id) { return typeof id === 'string' && Object.hasOwn(DEFAULTS, id); }
  // Opt-in workaround for the C4's Wi-Fi Direct channel-expiry panic. Miracast's
  // systemd mask alone leaves discovery running in the Wi-Fi supplicant.
  async function syncDirect(pause) {
    if (!options.p2p) return;
    const previous = read(directState);
    const requested = pause && read(directPolicy).enabled === true;
    if (!requested && !previous.socket) return;
    try {
      if (!fs.existsSync('/sys/module/wlan_mt7668_usb')) return;
      const socket = fs.statSync('/var/run/wpa_supplicant/p2p0');
      if (!socket.isSocket()) return;
      const identity = socket.ino + ':' + socket.ctimeMs;
      const owned = previous.socket === identity;
      // GET p2p_disabled is the interface configuration. It remains 0 on this C4
      // even after the runtime P2P_SET succeeds. Restore by ownership, not GET.
      if (requested ? owned && !previous.pending : !owned) return;
      if (requested) {
        if (await options.p2p(['get', 'p2p_disabled']) !== '0') return;
        const state = await options.p2p(['status']);
        if (!/^wpa_state=DISCONNECTED$/m.test(state || '') ||
            fs.readdirSync('/sys/class/net').some(name => /^p2p-/.test(name))) return;
        write(directState, { socket: identity, pending: true });
      }
      const result = await options.p2p(['p2p_set', 'disabled', requested ? '1' : '0']);
      if (result !== 'OK') {
        if (requested && result === 'FAIL') write(directState, {});
        log('Wi-Fi Direct guard: change not confirmed');
        return;
      }
      log('Wi-Fi Direct guard:', requested ? 'paused discovery' : 'restored discovery');
      write(directState, requested ? { socket: identity } : {});
    } catch (error) {
      if (error.code !== 'ENOENT') log('Wi-Fi Direct guard:', error.message);
    }
  }
  async function apply() {
    if (desired.miracast) await syncDirect(false);
    const [detected, running] = await Promise.all([
      run(['list-unit-files', '--type=service,socket', '--no-legend', '--no-pager']),
      run(['list-units', '--type=service,socket', '--state=active,activating', '--no-legend', '--no-pager'])
    ]);
    if (detected === null) {
      status = Object.fromEntries(Object.entries(desired).map(([id, enabled]) => [id, { enabled, available: false, applied: false }]));
      return status;
    }
    const unitFiles = new Map(detected.split('\n').map(line => line.trim().split(/\s+/))
      .filter(([unit]) => unitName.test(unit)).map(([unit, state]) => [unit, state]));
    const active = new Set((running || '').split('\n').map(line => line.trim().replace(/^●\s+/, '').split(/\s+/)[0]));
    const owned = read(registry);
    const units = new Set([...unitFiles.keys(), ...Object.keys(owned).filter(unit => unitName.test(unit))]);
    const members = Object.fromEntries(Object.keys(desired).map(id => [id, [...units].filter(unit =>
      id === 'webos' ? optional.has(unit) : GROUPS[id].test(unit))]));
    const failures = new Set(), stop = new Set(), resume = new Set();
    fs.mkdirSync(masks, { recursive: true });
    for (const [id, group] of Object.entries(members)) {
      for (const unit of group) {
        const file = path.join(masks, unit), target = maskTarget(file);
        try {
          if (!desired[id]) {
            if (!target && !fs.existsSync(file) && !/^masked/.test(unitFiles.get(unit) || '')) {
              // Record ownership before making the mask so an interrupted write can be retried safely.
              owned[unit] = active.has(unit) || owned[unit] === true;
              write(registry, owned);
              fs.symlinkSync('/dev/null', file);
              needsReload = true;
            } else if (target !== '/dev/null' && !/^masked/.test(unitFiles.get(unit) || '')) {
              failures.add(id);
              continue;
            }
            if (running === null || active.has(unit)) stop.add(unit);
          } else if (Object.hasOwn(owned, unit)) {
            if (target === '/dev/null') {
              fs.unlinkSync(file);
              needsReload = true;
            }
            if (owned[unit] === true && maskTarget(path.join(individualMasks, unit)) !== '/dev/null') resume.add(unit);
            else { delete owned[unit]; write(registry, owned); }
          } else if (id !== 'webos' && /^masked/.test(unitFiles.get(unit) || '')) {
            failures.add(id);
          }
        } catch (err) { log(id + ':', err.message); failures.add(id); }
      }
    }
    const reloadFailed = needsReload && (await run(['daemon-reload'])) === null;
    if (!reloadFailed) needsReload = false;
    const stopFailed = stop.size && (await run(['stop', '--no-block', ...stop])) === null;
    const startFailed = resume.size && (reloadFailed || (await run(['start', '--no-block', ...resume])) === null);
    if (resume.size && !startFailed) {
      resume.forEach(unit => { delete owned[unit]; });
      write(registry, owned);
    }
    const states = new Map();
    if (reloadFailed || stopFailed || startFailed) {
      const relevant = [...new Set(Object.values(members).flat())];
      const reported = relevant.length ? await run(['show', '--no-pager',
        '--property=Id,LoadState,ActiveState', ...relevant]) : '';
      for (const block of (reported || '').split(/\n\s*\n/)) {
        const state = Object.fromEntries(block.split('\n').filter(line => line.includes('=')).map(line => line.split('=', 2)));
        if (state.Id) states.set(state.Id, state);
      }
    }
    status = Object.fromEntries(Object.entries(members).map(([id, group]) => [id, {
      enabled: desired[id], available: group.length > 0, applied: group.length > 0 && !failures.has(id) && group.every(unit => {
        if (!reloadFailed && !(stopFailed && stop.has(unit)) && !(startFailed && resume.has(unit))) return true;
        const state = states.get(unit);
        if (!state) return false;
        if (!desired[id]) return state.LoadState === 'masked' && /^(?:inactive|failed)$/.test(state.ActiveState);
        if (resume.has(unit) && !/^(?:active|activating)$/.test(state.ActiveState)) return false;
        return state.LoadState === 'loaded' || (id === 'webos' && state.LoadState === 'masked');
      })
    }]));
    if (!desired.miracast && status.miracast.applied) await syncDirect(true);
    return status;
  }
  return {
    supports,
    cachedStatus() { return status; },
    status() {
      if (status) return Promise.resolve(status);
      if (!initialRead) initialRead = serialize(apply).finally(() => { initialRead = null; });
      return initialRead;
    },
    set(id, enabled) {
      if (!supports(id) || typeof enabled !== 'boolean') throw new Error('Invalid feature selection');
      return serialize(async () => {
        const next = { ...desired, [id]: enabled };
        write(preferences, next);
        Object.assign(desired, next);
        return apply();
      });
    },
    start() {
      const refresh = () => { serialize(apply).catch(() => {}); };
      setTimeout(refresh, 5000).unref();
      setInterval(refresh, 2 * 60000).unref();
    }
  };
};
