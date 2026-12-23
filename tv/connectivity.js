'use strict';

// Only feature-specific units are managed. The network stack, Luna, SAM and the launcher stay available.
const GROUPS = {
  airplay: /^(?:airplay(?:d|2|-adaptor)?|com\.webos\.service\.airplay(?:2|[.-]adaptor)?)\.(?:service|socket)$/i,
  chromecast: /^(?:chromecast(?:d|-provisioning)?|cast-provisioning|com\.webos\.(?:service\.)?chromecast(?:\.cell|[.-]provisioning)?)\.(?:service|socket)$/i,
  miracast: /^(?:miracast(?:d|-adaptor)?|wfd(?:-adaptor)?|com\.webos\.service\.(?:miracast|wifidisplay|wfd))\.(?:service|socket)$/i,
  discovery: /^(?:netscan(?:d)?|device-discovery|ssdp-discovery-lgtv|com\.webos\.service\.(?:netscan|devicediscovery|networkdevice(?:scan|discovery)))\.(?:service|socket)$/i,
  voice: /^(?:farfield(?:voice|voiced)?|voice-listener|voiceconductor|voiceinput|wakeword(?:d)?|com\.webos\.service\.(?:farfieldvoice|voicelistener|wakeword))\.(?:service|socket)$/i
};
/* The receivers themselves (the owner, 2026-12-23: off by default, and off is off). LG's bus starts them on demand, so a systemd
 * mask never reached them: with AirPlay and Chromecast off the TV still answered on ports 7000, 8008, 8009 and 8443. While they
 * are off an empty file in RAM covers the programs, as tv/broadcast.js does for the DVB tuner. Switching the feature on, or a
 * restart of the TV, takes it away. Chromecast runs in a jail that sees the programs at a second place. */
const CAST = '/media/system/apps/usr/palm/services/com.webos.chromecast.', JAIL = '/var/palm/jail/com.webos.chromecast';
const RECEIVERS = {
  airplay: ['/usr/sbin/airplay'],
  chromecast: ['cell', 'core'].flatMap(name => [CAST + name + '/com.webos.chromecast.' + name, JAIL + CAST + name + '/com.webos.chromecast.' + name])
};
const COVER = '/run/aurora-cast.block';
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
  const receivers = options.receivers || {}, mount = options.mount;
  const stat = file => fs.lstatSync(file, { throwIfNoEntry: false });
  function receiverState(file) {
    const at = stat(file);
    if (!at?.isFile()) return 'unavailable';
    if (!fs.readFileSync('/proc/self/mountinfo', 'utf8').split('\n').some(line => line.split(' ', 6)[4] === file)) return 'clear';
    const source = stat(COVER);
    return source?.isFile() && source.dev === at.dev && source.ino === at.ino && at.size === 0 ? 'blocked' : 'foreign';
  }
  /** Covers or frees the receivers of a feature. False when one is not as it was asked for. */
  async function hold(id, off) {
    let right = true;
    for (const file of receivers[id] || []) {
      try {
        const before = receiverState(file);
        if (before === (off ? 'clear' : 'blocked')) {
          if (off && !stat(COVER)) fs.writeFileSync(COVER, '', { flag: 'wx', mode: 0o400 });
          await mount(off ? ['--bind', COVER, file] : [file], !off);
        }
        const now = before === 'unavailable' ? before : receiverState(file);
        right = right && (now === 'unavailable' || now === (off ? 'blocked' : 'clear'));
      } catch (err) { log(id + ':', err.message); right = false; }
    }
    // One that runs already keeps its ports open until it ends.
    if (off && right && receivers[id]) options.end(receivers[id]);
    return right;
  }
  async function holdAll() {
    const wrong = new Set();
    for (const id of Object.keys(receivers)) if (!await hold(id, !desired[id])) wrong.add(id);
    return wrong;
  }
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
  let asking = null;
  async function apply() {
    const wrong = await holdAll();
    if (desired.miracast) await syncDirect(false);
    const [detected, running] = await Promise.all([
      run(['list-unit-files', '--type=service,socket', '--no-legend', '--no-pager']),
      run(['list-units', '--type=service,socket', '--state=active,activating', '--no-legend', '--no-pager'])
    ]);
    if (detected === null) {
      // systemctl can be too slow while the TV starts: what is known stays, and it is asked again soon.
      status = Object.fromEntries(Object.entries(desired).map(([id, enabled]) => [id, { enabled,
        available: status?.[id]?.available === true || !!receivers[id]?.some(file => stat(file)), applied: false }]));
      if (!asking && options.again) asking = options.again(() => { asking = null; serialize(apply).catch(() => {}); });
      return status;
    }
    const unitFiles = new Map(detected.split('\n').map(line => line.trim().split(/\s+/))
      .filter(([unit]) => unitName.test(unit)).map(([unit, state]) => [unit, state]));
    const active = new Set((running || '').split('\n').map(line => line.trim().replace(/^●\s+/, '').split(/\s+/)[0]));
    const owned = read(registry);
    const units = new Set([...unitFiles.keys(), ...Object.keys(owned).filter(unit => unitName.test(unit))]);
    const members = Object.fromEntries(Object.keys(desired).map(id => [id, [...units].filter(unit =>
      id === 'webos' ? optional.has(unit) : GROUPS[id].test(unit))]));
    const failures = wrong, stop = new Set(), resume = new Set();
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
        const result = await apply();
        // The bus starts a receiver when somebody asks for it.
        if (enabled && options.wake) await options.wake(id);
        return result;
      });
    },
    start() {
      const refresh = () => { serialize(apply).catch(() => {}); };
      // The receivers go at once, before systemctl has answered.
      serialize(holdAll).catch(() => {});
      setTimeout(refresh, 5000).unref();
      setInterval(refresh, 2 * 60000).unref();
    }
  };
};

module.exports.RECEIVERS = RECEIVERS;

/* What answers on the network (SSDP): routers, media servers, players. One entry for each address, with the name the device gives
 * itself. A description is read only from the device that answered, 64 kB and 1.5 s at most. */
const KINDS = [[/MediaServer/i, 'Media server'], [/InternetGateway|WANDevice/i, 'Router'], [/MediaRenderer|dial-multiscreen|:tv:/i, 'TV or player'], [/Printer/i, 'Printer']];
function describe(url) {
  return new Promise(resolve => {
    let text = '';
    const req = require('http').get(url, { agent: false, signal: AbortSignal.timeout(1500) }, res => {
      res.setEncoding('utf8');
      res.on('data', part => { text += part; if (text.length > 65536) req.destroy(); });
      res.on('error', () => {});
    });
    req.on('error', () => {});
    req.on('close', () => resolve(text));      // also when it was cut off
  });
}
module.exports.nearby = function nearby({ own = [], dgram = require('dgram'), read = describe, time = 2600 } = {}) {
  return new Promise(resolve => {
    const seen = new Map(), socket = dgram.createSocket({ type: 'udp4', reuseAddr: true });
    let done = false;
    async function finish() {
      if (done) return;
      done = true;
      try { socket.close(); } catch (_) { /* not open */ }
      const devices = await Promise.all([...seen].slice(0, 12).map(async ([address, { types, places }]) => {
        const kind = (KINDS.find(([test]) => test.test(types)) || [0, 'Device'])[1];
        const text = places.length ? await read(places[0]) : '';
        const plain = tag => ((text.match(new RegExp('<' + tag + '>([^<]{1,80})')) || [])[1] || '').replace(/&(?:apos|#39);/g, "'").replace(/&quot;/g, '"').replace(/&amp;/g, '&').replace(/[\u0000-\u001f]/g, '').trim();
        return { address, kind, name: plain('friendlyName') || plain('modelName') || address };
      }));
      resolve(devices.sort((a, b) => a.name.localeCompare(b.name)));
    }
    socket.on('error', finish);
    socket.on('message', (data, from) => {
      if (own.includes(from.address)) return;
      const text = String(data), field = name => ((text.match(new RegExp('^' + name + ':[ \t]*(.*)$', 'im')) || [])[1] || '').trim();
      if (!seen.has(from.address) && seen.size >= 64) return;
      const device = seen.get(from.address) || { types: '', places: [] };
      device.types = (device.types + ' ' + field('st')).slice(0, 2000);
      const place = field('location');
      try { const url = new URL(place); if (url.protocol === 'http:' && url.hostname === from.address && !device.places.includes(place)) device.places.push(place); } catch (_) { /* no description */ }
      seen.set(from.address, device);
    });
    socket.bind(0, () => {
      const ask = () => { for (const st of ['ssdp:all', 'upnp:rootdevice']) socket.send('M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: "ssdp:discover"\r\nMX: 2\r\nST: ' + st + '\r\n\r\n', 1900, '239.255.255.250', () => {}); };
      ask();
      setTimeout(() => { if (!done) ask(); }, 600);
      setTimeout(finish, time);
    });
  });
};
module.exports.describe = describe;
