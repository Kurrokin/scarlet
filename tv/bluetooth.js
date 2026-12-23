'use strict';
/* Bluetooth devices for Quick Settings (owner, 2026-12-22): the devices this TV knows and the ones nearby; choosing one
 * connects or disconnects it. The TV has two managers, and LG's own settings page uses them the same way: btaudiosrc for
 * headphones and speakers, bthidmanager for keyboards, mice and gamepads. The Magic Remote is in neither, so it can never be
 * disconnected from here. Sound follows a speaker that was connected here, and goes back to where it was afterwards. */
const AUDIO = 'luna://com.webos.service.btaudiosrc/';
const INPUT = 'luna://com.webos.service.bthidmanager/';
const SOUND = 'luna://com.webos.settingsservice/getSystemSettings';
const ROUTE = 'luna://com.webos.service.apiadapter/audio/changeSoundOutput';    // as tv-settings.js changes it
const MAC = /^(?:[0-9a-f]{2}:){5}[0-9a-f]{2}$/i;
const WIRELESS = /^(?:bt_|tv_speaker_b(?:luetooth|t))/;
const SEARCH_MS = 25000, CONNECT_MS = 25000;

module.exports = function bluetooth({ luna, stream, log, wait = ms => new Promise(r => setTimeout(r, ms)), now = Date.now,
  remember = () => {}, recall = () => '' }) {
  const found = new Map();                 // seen in this search, not yet known to the TV
  let search = null, job = null, failed = null, heard = -Infinity;

  const clean = name => String(name || '').replace(/[\u0000-\u001f]/g, '').trim().slice(0, 60);
  async function known() {
    const [audio, input, adapter] = await Promise.all([
      luna(AUDIO + 'getPairedDevices', {}, 4000), luna(INPUT + 'getPairedDeviceLists', {}, 4000),
      luna('luna://com.webos.service.bluetooth2/adapter/getStatus', {}, 4000)
    ]);
    const devices = [];
    for (const d of audio.devices || [])
      if (MAC.test(d.address)) devices.push({ address: d.address, name: clean(d.name), kind: 'audio', known: true, connected: d.state === 'connected' });
    for (const d of input.deviceLists || [])
      if (d.isPaired && MAC.test(d.deviceAddr)) devices.push({ address: d.deviceAddr, name: clean(d.deviceName), kind: 'input', known: true, connected: d.isConnected === true });
    // audio, input: whether that half of the list is an answer. A silent TV says nothing about what is connected.
    return { devices, audio: audio.returnValue !== false, input: input.returnValue !== false, on: adapter.adapters ? adapter.adapters.some(a => a.powered) : null,
      answered: audio.returnValue !== false || input.returnValue !== false };
  }
  async function status() {
    const { devices, on, answered } = await known();
    if (!answered) throw new Error('The TV did not answer about Bluetooth');
    const mine = new Set(devices.map(d => d.address.toLowerCase()));
    for (const d of found.values()) if (!mine.has(d.address.toLowerCase())) devices.push(d);
    for (const d of devices) {
      if (job && job.address === d.address) d.busy = job.connect ? 'connecting' : 'disconnecting';
      if (failed && failed.address === d.address) d.failed = true;
      if (!d.name) d.name = 'Unnamed device';
    }
    // Connected first, then the known ones, then what is nearby.
    const rank = d => d.connected ? 0 : d.known ? 1 : 2;
    devices.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
    // The TV can connect a known speaker by itself: where the sound was before is noted while the list is open.
    if (!job && now() - heard > 60000) {
      heard = now();
      output().then(at => { if (at && !WIRELESS.test(at) && at !== recall()) remember(at); }).catch(() => {});
    }
    return { on, searching: !!search, devices };
  }
  function stopSearch() {
    if (!search) return;
    const s = search; search = null;
    clearTimeout(s.timer);
    s.streams.forEach(stop => stop());
    luna(INPUT + 'cancelDiscovery', {}, 3000).catch(() => {});
  }
  function startSearch() {
    if (search) return;
    found.clear(); failed = null;
    const seen = (address, name, kind) => {
      if (MAC.test(address) && clean(name) && found.size < 40) found.set(address, { address, name: clean(name), kind, known: false, connected: false });
    };
    search = { streams: [], timer: setTimeout(stopSearch, SEARCH_MS) };
    if (search.timer.unref) search.timer.unref();
    // The search of each manager ends when nobody listens any more.
    search.streams.push(stream(AUDIO + 'startDiscovery', { subscribe: true }, m => {
      if (m.device) seen(m.device.address, m.device.name, 'audio');
    }));
    search.streams.push(stream(INPUT + 'subscribeDiscovery', { subscribe: true }, m => {
      if (m.address) seen(m.address, m.name || m.deviceName, 'input');
    }));
    luna(INPUT + 'requestDiscovery', {}, 5000).catch(() => {});
  }
  async function output() {
    const r = await luna(SOUND, { category: 'sound', keys: ['soundOutput'] }, 4000);
    return r.settings?.soundOutput || '';
  }
  // LG's page sends the sound to Bluetooth before it shows the list of speakers; here it follows the connection.
  async function routeSound(connected, was) {
    // The TV may move the sound by itself while a speaker comes or goes: what counts is where it was before.
    const at = await output();
    if (!at) return;
    let to = '';
    if (connected) { if (was && !WIRELESS.test(was)) remember(was); if (!WIRELESS.test(at)) to = 'bt_soundbar'; }
    // Kept on disk, as Aurora may restart while the speaker is connected. Another speaker keeps the sound.
    else if (WIRELESS.test(was)) {
      const list = await known();
      if (list.audio && !list.devices.some(d => d.kind === 'audio' && d.connected)) to = recall() || 'tv_speaker';
    }
    if (to && to !== at) await luna(ROUTE, { output: to }, 4000);
  }
  async function change(device, connect) {
    const ask = device.kind === 'audio'
      ? luna(AUDIO + (connect ? 'connect' : 'disconnect'), { address: device.address }, CONNECT_MS)
      : connect ? luna(INPUT + 'requestConnect', { name: device.name, address: device.address }, CONNECT_MS)
        : luna(INPUT + 'requestDisconnect', { deviceAddr: device.address }, 10000);
    ask.catch(() => {});
    // The answer comes before the connection does: the list of the TV says when it is there.
    const end = now() + (connect ? CONNECT_MS : 10000);
    while (now() < end) {
      await wait(800);
      const list = await known();
      if (!list[device.kind]) continue;
      const at = list.devices.find(d => d.address === device.address);
      if (!!at?.connected === connect) return true;
    }
    return false;
  }
  async function toggle(address) {
    if (!MAC.test(address || '')) throw new Error('Not a Bluetooth address');
    if (job) throw new Error('One device at a time');
    const mine = { address, connect: true };
    job = mine;                                    // taken before the first await: a second press waits its turn
    try {
      const device = (await known()).devices.find(d => d.address === address) || found.get(address);
      if (!device) throw new Error('That device is no longer there. Search again');
      mine.connect = !device.connected;
      failed = null;
      if (mine.connect) stopSearch();              // a connection and a search disturb each other
      const was = device.kind === 'audio' ? await output() : '';
      change(device, mine.connect).then(async ok => {
        if (!ok) failed = { address };
        else if (device.kind === 'audio') await routeSound(mine.connect, was);
        log('Bluetooth:', mine.connect ? 'connect' : 'disconnect', device.kind, ok ? 'done' : 'did not happen');
      }).catch(err => { failed = { address }; log('Bluetooth:', err.message); }).finally(() => { if (job === mine) job = null; });
    } catch (err) { if (job === mine) job = null; throw err; }
    return status();
  }
  return {
    status, toggle,
    search(on) { if (on) startSearch(); else stopSearch(); return status(); }
  };
};
