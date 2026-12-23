'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const createPlex = require('../tv/plex');
const createPlexRoute = require('../tv/plex-route');

function client(id) {
  return createPlex({
    fs: { readFileSync: () => JSON.stringify({
      clientId: 'aurora', token: 'account-token',
      server: { id: id, token: 'server-token', uri: 'https://plex.example', local: true }
    }) },
    log: () => {}
  });
}

test('PlxNative launch scopes playback to the server without passing Plex credentials', async () => {
  const [status, params] = await client('my-server').handle('native', { key: '12345' });
  assert.equal(status, 200);
  assert.deepEqual(params, { plex: { server: 'my-server', ratingKey: '12345', action: 'play' }, aurora: { returnOnStop: true } });
  const [, details] = await client('my-server').handle('native', { key: '12345', action: 'open' });
  assert.deepEqual(details.plex, { server: 'my-server', ratingKey: '12345', action: 'open' });
});

test('refuses malformed keys and a missing server identity', async () => {
  const plex = client('my-server');
  for (const key of ['', '-1', '4/children', '1'.repeat(21)]) {
    assert.equal((await plex.handle('native', { key }))[0], 400);
  }
  assert.equal((await client().handle('native', { key: '42' }))[0], 409);
});

function reconnecting(server, fetch, checkRoute) {
  return createPlex({ fetch, checkRoute, log() {}, fs: {
    readFileSync: () => JSON.stringify({ clientId: 'aurora', token: 'account', server }),
    writeFileSync() {}, chmodSync() {}, renameSync() {}
  } });
}

function plexJson(data) { return new Response(JSON.stringify(data)); }

test('concurrent requests recover a failed direct route on the same Plex server', async () => {
  const cached = { uri: 'http://192.0.2.4:32400', rank: 1, local: true, relay: false };
  let probes = 0, alternateRequests = 0;
  const plex = reconnecting({ id: 'pms', uri: 'https://lost.example', token: 'server', candidates: [cached] }, async raw => {
    const url = new URL(raw);
    if (url.hostname === 'lost.example') throw Object.assign(new Error('Connection lost'), { code: 'ENETUNREACH' });
    assert.equal(url.origin, cached.uri);
    if (url.pathname === '/identity') { probes++; return plexJson({ MediaContainer: { machineIdentifier: 'pms' } }); }
    alternateRequests++;
    return plexJson({ MediaContainer: { Directory: [], Metadata: [] } });
  });
  const results = await Promise.all([plex.handle('sections'), plex.handle('ondeck')]);
  assert.deepEqual(results.map(result => result[0]), [200, 200]);
  assert.equal(probes, 1);
  assert.equal(alternateRequests, 2);
  assert.equal(plex._state().server.uri, cached.uri);
});

test('refreshes Plex server authorization after a 403 without switching libraries', async () => {
  const uri = 'https://plex.example';
  const plex = reconnecting({ id: 'pms', uri, token: 'old' }, async (raw, { headers }) => {
    const url = new URL(raw);
    if (url.hostname === 'clients.plex.tv') {
      assert.equal(headers['X-Plex-Token'], 'account');
      return plexJson([
        { provides: 'server', clientIdentifier: 'other', owned: true, connections: [{ uri: 'https://wrong.example' }] },
        { provides: 'server', clientIdentifier: 'pms', accessToken: 'fresh', connections: [{ uri, local: true }] }
      ]);
    }
    assert.equal(url.origin, uri);
    if (headers['X-Plex-Token'] === 'old') return new Response(null, { status: 403 });
    assert.equal(headers['X-Plex-Token'], 'fresh');
    return plexJson({ MediaContainer: { machineIdentifier: 'pms', Directory: [] } });
  });
  assert.deepEqual(await plex.handle('sections'), [200, { sections: [] }]);
  assert.equal(plex._state().server.token, 'fresh');
  assert.equal(plex._state().server.id, 'pms');
});

test('refreshes the configured Plex route when the TV changes interfaces', async () => {
  const calls = [];
  const check = createPlexRoute(() => '192.0.2.4 192.0.2.1', async args => {
    calls.push(args);
    if (args[3] === 'default') return 'default via 192.0.2.1 dev wlan0\n';
    if (args[2] === 'show') return '192.0.2.4 via 192.0.2.1 dev eth0 proto static\n';
    return '';
  }, () => {}, null, async () => false);
  assert.deepEqual(await Promise.all([check(), check()]), [true, true]);
  assert.equal(calls.length, 3);
  assert.deepEqual(calls[2], ['-4', 'route', 'replace', '192.0.2.4/32', 'via', '192.0.2.1', 'dev', 'wlan0', 'proto', 'static']);
});

test('the Plex route follows the server to a new home address, never off the home network', async () => {
  const calls = [], logs = [];
  let lan = '192.0.2.5';
  const check = createPlexRoute(() => '192.0.2.4 192.0.2.1', async args => {
    calls.push(args);
    if (args[3] === 'default') return 'default via 192.0.2.1 dev wlan0\n';
    if (args[2] === 'show') return '';
    return '';
  }, line => logs.push(line), () => lan, async () => false);
  assert.equal(await check(), false, 'one check without an answer is not enough');
  assert.deepEqual(calls[0], ['-4', 'route', 'del', '192.0.2.4/32', 'via', '192.0.2.1', 'proto', 'static'], 'the old address needs no route');
  assert.equal(await check(), true);
  assert.deepEqual(calls.at(-1), ['-4', 'route', 'add', '192.0.2.5/32', 'via', '192.0.2.1', 'dev', 'wlan0', 'proto', 'static']);
  assert.match(logs[0], /192\.0\.2\.5 now \(configured 192\.0\.2\.4\)/);
  calls.length = 0; lan = '198.51.100.7';
  await check();
  assert.deepEqual(calls.map(args => args[2] + ' ' + args[3]), ['del 192.0.2.5/32', 'show default', 'show 192.0.2.4/32'],
    'an address on another network keeps the configured route');
});

test('the Plex route goes while the server answers directly, and comes back after two checks without an answer', async () => {
  const asked = [], logs = [], changes = [];
  let table = '192.0.2.4 via 192.0.2.1 dev wlan0 proto static\n', answers = true;
  const check = createPlexRoute(() => '192.0.2.4 192.0.2.1', async args => {
    if (args[3] === 'default') return 'default via 192.0.2.1 dev wlan0\n';
    if (args[2] === 'show') return table;
    changes.push(args.slice(2).join(' '));
    table = args[2] === 'del' ? '' : '192.0.2.4 via 192.0.2.1 dev wlan0 proto static\n';
    return '';
  }, line => logs.push(line), () => '', async (host, device) => { asked.push(host + ' ' + device); return answers; });
  assert.equal(await check(), true);
  assert.deepEqual(asked, ['192.0.2.4 wlan0']);
  assert.deepEqual(changes, ['del 192.0.2.4/32 via 192.0.2.1 proto static']);
  assert.match(logs[0], /^Plex LAN route removed: /);
  assert.equal(await check(), false, 'nothing to remove');
  answers = false;
  assert.equal(await check(), false);
  answers = true; await check(); answers = false;
  assert.equal(await check(), false, 'an answer in between starts the count again');
  assert.equal(changes.length, 1);
  assert.equal(await check(), true);
  assert.equal(changes[1], 'add 192.0.2.4/32 via 192.0.2.1 dev wlan0 proto static');
  assert.equal(await check(), false, 'it stays while nobody answers');
  assert.equal(changes.length, 2);
});

test('a route somebody else made is never removed or replaced', async () => {
  for (const line of ['192.0.2.4 via 192.0.2.1 dev wlan0 proto dhcp', '192.0.2.4 via 192.0.2.9 dev wlan0 proto static', '192.0.2.4 dev eth0 scope link'])
    for (const answers of [true, false]) {
      const changes = [];
      const check = createPlexRoute(() => '192.0.2.4 192.0.2.1', async args => {
        if (args[3] === 'default') return 'default via 192.0.2.1 dev wlan0\n';
        if (args[2] === 'show') return line + '\n';
        changes.push(args); return '';
      }, () => {}, null, async () => answers);
      for (let i = 0; i < 3; i++) assert.equal(await check(), false);
      assert.deepEqual(changes, [], line);
    }
});
