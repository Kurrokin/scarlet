'use strict';
const { test } = require('node:test'), assert = require('node:assert/strict');
const create = require('../tv/bluetooth');
const A = 'aa:bb:cc:dd:ee:01', B = 'aa:bb:cc:dd:ee:02', N = 'aa:bb:cc:dd:ee:03';
function tv(options = {}) {
  const h = { calls: [], streams: [], stopped: 0, sound: 'external_arc', audio: { [A]: { name: 'Buds', state: 'disconnected' } }, input: { [B]: { name: 'Pad', on: true } }, time: 0, deaf: false, visible: true };
  const luna = async (uri, params) => {
    const method = uri.split('/').pop(); h.calls.push([method, params]);
    if (h.leaves <= h.time) { h.audio[A].state = 'disconnected'; h.leaves = undefined; }
    if (method === 'getPairedDevices') return { returnValue: true, devices: Object.entries(h.audio).map(([address, d]) => ({ address, name: d.name, state: d.state })) };
    if (method === 'getPairedDeviceLists') return { returnValue: true, deviceLists: [{ isPaired: false, deviceName: 'Not Paired', deviceAddr: 'N/A' }]
      .concat(Object.entries(h.input).map(([deviceAddr, d]) => ({ isPaired: true, isConnected: d.on, deviceName: d.name, deviceAddr }))) };
    if (method === 'getStatus') return { returnValue: true, adapters: [{ powered: true, discoverable: h.visible }] };
    if (method === 'setState') { assert.deepEqual(Object.keys(params), ['discoverable'], 'never the power, nor anything else the remote needs'); h.visible = params.discoverable; return { returnValue: true }; }
    if (method === 'getSystemSettings') return { returnValue: true, settings: { soundOutput: h.sound } };
    if (method === 'changeSoundOutput') { h.sound = params.output; return { returnValue: true }; }
    if (h.deaf) return { returnValue: true };
    if (method === 'connect') h.audio[params.address] = { name: h.audio[params.address]?.name || 'New', state: 'connected' };
    if (method === 'disconnect' && h.slow) { h.leaves = h.time + h.slow; return { returnValue: true }; }
    if (method === 'disconnect') { h.audio[params.address].state = 'disconnected'; if (h.moves) h.sound = 'tv_speaker'; }
    if (method === 'requestDisconnect') h.input[params.deviceAddr].on = false;
    if (method === 'requestConnect') h.input[params.address] = { name: params.name, on: true };
    return { returnValue: true };
  };
  h.luna = luna;
  h.make = () => create({ luna, remember: v => { h.kept = v; }, recall: () => h.kept || '', log() {}, now: () => h.time, wait: async ms => { h.time += ms; await new Promise(setImmediate); },
    stream: (uri, params, on, end) => { h.streams.push({ uri, on, end }); return () => { h.stopped++; }; }, ...options });
  h.api = h.make();
  h.idle = async () => { for (let i = 0; i < 400; i++) { await new Promise(setImmediate); if (!(await h.api.status()).devices.some(d => d.busy)) return; } throw Error('still busy'); };
  return h;
}
test('the list has the known devices, connected ones first, and no empty places', async () => {
  const { devices, on, searching } = await tv().api.status();
  assert.deepEqual(devices.map(d => [d.name, d.kind, d.connected]), [['Pad', 'input', true], ['Buds', 'audio', false]]);
  assert.equal(on, true); assert.equal(searching, false);
});
test('a press connects, the next one disconnects, and the sound follows and comes back', async () => {
  const h = tv();
  const first = await h.api.toggle(A);
  assert.equal(first.devices.find(d => d.address === A).busy, 'connecting');
  await h.idle();
  assert.equal(h.audio[A].state, 'connected'); assert.equal(h.sound, 'bt_soundbar');
  await h.api.toggle(A); await h.idle();
  assert.equal(h.audio[A].state, 'disconnected'); assert.equal(h.sound, 'external_arc');
});
test('a gamepad goes through the other manager and leaves the sound alone', async () => {
  const h = tv();
  await h.api.toggle(B); await h.idle();
  assert.equal(h.input[B].on, false); assert.equal(h.sound, 'external_arc');
  assert.deepEqual(h.calls.find(c => c[0] === 'requestDisconnect')[1], { deviceAddr: B });
});
test('a search adds what is nearby, and connecting to it ends the search', async () => {
  const h = tv();
  assert.equal((await h.api.search(true)).searching, true);
  h.streams.find(s => /startDiscovery/.test(s.uri)).on({ state: 'started', device: { address: N, name: 'Speaker' } });
  h.streams.find(s => /subscribeDiscovery/.test(s.uri)).on({ address: 'nonsense', name: 'x' });
  const list = (await h.api.status()).devices;
  assert.deepEqual(list.map(d => d.name), ['Pad', 'Buds', 'Speaker']);
  await h.api.toggle(N); assert.equal(h.stopped, 2);
  await h.idle(); assert.equal(h.audio[N].state, 'connected');
});
test('a device that does not answer is marked, only one is changed at a time, and other text is refused', async () => {
  const h = tv(); h.deaf = true;
  await h.api.toggle(A);
  await assert.rejects(h.api.toggle(B), /One device/);
  await h.idle();
  assert.equal((await h.api.status()).devices.find(d => d.address === A).failed, true);
  assert.equal(h.sound, 'external_arc');
  await assert.rejects(h.api.toggle('$(reboot)'), /Not a Bluetooth/);
});
test('the sound goes back also after a restart, and stays while another speaker is connected', async () => {
  const h = tv(); h.audio[N] = { name: 'Speaker', state: 'disconnected' };
  await h.api.toggle(A); await h.idle();
  h.api = h.make();                                  // aurorad started again
  await h.api.toggle(N); await h.idle();
  await h.api.toggle(A); await h.idle();
  assert.equal(h.sound, 'bt_soundbar', 'the other one still plays');
  await h.api.toggle(N); await h.idle();
  assert.equal(h.sound, 'external_arc');
});
test('the sound goes back even when the TV moves it to its own speakers first', async () => {
  const h = tv(); h.moves = true;
  await h.api.toggle(A); await h.idle();
  await h.api.toggle(A); await h.idle();
  assert.equal(h.sound, 'external_arc');
});
test('a TV that does not answer for a moment has not disconnected anything', async () => {
  const h = tv(), said = [];
  let silent = 0, heard = '';
  const answer = h.luna;
  const luna = async (uri, params) => {
    if (uri.endsWith('/getPairedDevices')) {
      if (h.time < silent) return { returnValue: false };
      if (silent) h.audio[A].state = 'disconnected';
    }
    if (uri.endsWith('/disconnect')) { silent = h.time + 2500; return { returnValue: true }; }      // still connected until then
    if (uri.endsWith('/changeSoundOutput')) heard = h.audio[A].state;
    return answer(uri, params);
  };
  h.api = create({ luna, remember: v => { h.kept = v; }, recall: () => h.kept || '', log: (...a) => said.push(a.join(' ')), now: () => h.time, wait: async ms => { h.time += ms; await new Promise(setImmediate); }, stream: () => () => {} });
  await h.api.toggle(A); await h.idle();
  assert.equal(h.sound, 'bt_soundbar');
  await h.api.toggle(A);
  // Its line in the log is the end: a list without an answer has no busy device either.
  for (let i = 0; i < 400 && said.length < 2; i++) await new Promise(setImmediate);
  assert.match(said[1], /disconnect audio done/);
  assert.deepEqual([h.sound, heard], ['external_arc', 'disconnected'], 'the sound moves only once the speaker is gone');
});
/* The switch: off lets nothing new in and never touches Bluetooth itself or the remote. */
const settle = async () => { for (let i = 0; i < 60; i++) await new Promise(setImmediate); };
test('off hides the TV, ends the search and refuses new connections; on undoes it', async () => {
  const h = tv();
  await h.api.search(true);
  h.api.open(false); await settle();
  assert.equal(h.visible, false);
  const s = await h.api.status();
  assert.deepEqual([s.open, s.searching, s.on], [false, false, true]);
  assert.throws(() => h.api.search(true), /are off/);
  await assert.rejects(h.api.toggle(A), /are off/);
  assert.equal(h.audio[A].state, 'disconnected');
  // LG's own page can show the TV again: it is hidden once more.
  h.visible = true;
  h.streams.at(-1).on({}); await settle();
  assert.equal(h.visible, false);
  const listening = h.stopped;
  h.api.open(true); await settle();
  assert.equal(h.visible, true);
  assert.equal(h.stopped, listening + 3);
  await h.api.toggle(A); await h.idle();
  assert.equal(h.audio[A].state, 'connected');
});
test('while off, what was connected stays, what comes by itself goes, and the remote is never touched', async () => {
  const h = tv();
  h.input['aa:bb:cc:dd:ee:09'] = { name: 'LGE MR24', on: false };
  h.api.open(false); await settle();
  const cut = () => h.calls.filter(c => /^(?:requestD|d)isconnect$/.test(c[0])).map(c => c[1].address || c[1].deviceAddr);
  assert.deepEqual(cut(), [], 'the gamepad that was there stays');
  // A headphone that knows the TV connects by itself, and the TV sends its sound there.
  h.audio[A].state = 'connected'; h.sound = 'bt_soundbar';
  h.input['aa:bb:cc:dd:ee:09'].on = true;
  h.streams.at(-3).on({}); await settle();
  assert.deepEqual(cut(), [A]);
  assert.equal(h.sound, 'external_arc', 'the sound is back where it was');
  assert.equal(h.input['aa:bb:cc:dd:ee:09'].on, true);
  // The gamepad left: its place is gone too. Leaving from here still works for what is connected.
  h.input[B].on = false; h.streams.at(-2).on({}); await settle();
  h.input[B].on = true; h.time += 6000; h.streams.at(-2).on({}); await settle();
  assert.deepEqual(cut(), [A, B]);
  h.api.open(true);
});
test('after a start of the TV with the switch off, a headphone that was quicker than the service goes as well', async () => {
  const h = tv();
  h.audio[A].state = 'connected'; h.input[B].on = false;
  h.api.open(false, true); await settle();
  assert.equal(h.audio[A].state, 'disconnected');
  h.api.open(true);
});
test('while off, a headphone that leaves slowly gives the sound back as well', async () => {
  const h = tv(); h.api.open(false); await settle();
  h.slow = 2500; h.audio[A].state = 'connected'; h.sound = 'bt_soundbar';
  h.streams[0].on({}); await settle();
  assert.deepEqual([h.audio[A].state, h.sound], ['disconnected', 'external_arc']);
  h.api.open(true);
});
test('while off, sound that never went to the headphone stays where the viewer put it', async () => {
  const h = tv(); h.api.open(false); await settle();
  h.sound = 'external_optical'; h.audio[A].state = 'connected';
  h.streams[0].on({}); await settle();
  assert.deepEqual([h.audio[A].state, h.sound], ['disconnected', 'external_optical']);
  h.api.open(true);
});
test('while off, a device without a name is left alone, and LG\'s remotes never reach the list', async () => {
  const h = tv(); h.api.open(false); await settle();
  h.input['aa:bb:cc:dd:ee:07'] = { name: '', on: true };
  h.input['aa:bb:cc:dd:ee:08'] = { name: 'AN-MR22GA', on: true };
  h.input['aa:bb:cc:dd:ee:09'] = { name: 'LGE MR24', on: true };
  h.input['aa:bb:cc:dd:ee:0a'] = { name: 'Magic Keyboard', on: true };
  h.streams[1].on({}); await settle();
  assert.deepEqual(h.calls.filter(c => c[0] === 'requestDisconnect').map(c => c[1].deviceAddr), ['aa:bb:cc:dd:ee:0a']);
  assert.ok(!(await h.api.status()).devices.some(d => /MR/.test(d.name)));
  await assert.rejects(h.api.toggle('aa:bb:cc:dd:ee:09'));
  h.api.open(true);
});
test('on right after off leaves the TV visible, and a listener that ended comes back only while off', async () => {
  const h = tv(); h.api.open(false); h.api.open(true); await settle();
  assert.equal(h.visible, true);
  h.api.open(false); await settle();
  const n = h.streams.length; h.streams.at(-1).end(); await settle();
  assert.equal(h.streams.length, n + 1);
  h.api.open(true); h.streams.at(-1).end(); await settle();
  assert.equal(h.streams.length, n + 1);
});
