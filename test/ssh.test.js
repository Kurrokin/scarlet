'use strict';

const assert = require('node:assert/strict');
const test = require('node:test');
const sshRecovery = require('../tv/ssh');

test('restores the configured SSH listener without restarting an existing listener', async () => {
  let enabled = false, tcp6 = '', calls = 0;
  const recover = sshRecovery({
    fs: {
      existsSync: file => !file.endsWith('webosbrew_sshd_enabled') || enabled,
      readFileSync: file => file.endsWith('tcp6') ? tcp6 : '0: 00000000:0016 00000000:0000 01'
    },
    async run(command, args) {
      assert.match(command, /org\.webosbrew\.hbchannel\.service\/bin\/dropbear$/);
      assert.deepEqual(args, ['-r', '/var/lib/webosbrew/sshd/dropbear_ed25519_host_key']);
      calls++;
    },
    probe: async () => true,
    log() {}
  });
  await recover();
  assert.equal(calls, 0);
  enabled = true;
  tcp6 = '0: 00000000000000000000000000000000:0016 00000000000000000000000000000000:0000 0A';
  await recover();
  assert.equal(calls, 0);
  tcp6 = '';
  await Promise.all([recover(), recover()]);
  assert.equal(calls, 1);
});

test('recovers a hung SSH parent while preserving session children and other SSH servers', async () => {
  let calls = 0;
  const killed = [];
  const recover = sshRecovery({
    fs: {
      existsSync: () => true,
      readFileSync: file => file.endsWith('tcp6') ? '' : '0: 00000000:0016 00000000:0000 0A 0 0 0 0 0 123',
      readdirSync: file => file === '/proc' ? ['25', '26', '27'] : ['3'],
      readlinkSync: file => file.endsWith('/exe') ? file.includes('/27/') ? '/usr/sbin/sshd' :
        '/media/developer/apps/usr/palm/services/org.webosbrew.hbchannel.service/bin/dropbear' :
        file.includes('/25/') ? 'socket:[123]' : 'socket:[456]'
    },
    probe: async () => false,
    kill: (pid, signal) => killed.push([pid, signal]),
    run: async () => { calls++; }, log() {}
  });
  await recover(); await recover();
  assert.equal(calls, 0);
  await recover();
  assert.deepEqual(killed, [[25, 'SIGTERM']]);
  assert.equal(calls, 1);
});

test('the default route is read from /proc/net/route (little-endian gateway)', () => {
  const table = 'Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\n' +
    'wlan0\t0000000A\t00000000\t0001\t0\t0\t0\t00FFFFFF\n' +
    'wlan0\t00000000\t8A00000A\t0003\t0\t0\t0\t00000000\n';
  assert.deepEqual(sshRecovery.defaultRoute(table), { iface: 'wlan0', gateway: '10.0.0.138' });
  assert.equal(sshRecovery.defaultRoute('Iface\tDestination\tGateway\n'), null);
});

test('LAN presence pings the router and announces the address every tick, and logs only a change', async () => {
  const calls = [], lines = [];
  let routerAnswers = true;
  const route = 'Iface\tDestination\tGateway\nwlan0\t00000000\t8A00000A\t0003\n';
  const tick = sshRecovery.lanPresence({
    fs: { existsSync: () => true, readFileSync: () => route },
    run: async (command, args) => {
      calls.push(command.replace(/.*\//, '') + ' ' + args.join(' '));
      if (/ping/.test(command) && !routerAnswers) throw new Error('no reply');
    },
    log: (...parts) => lines.push(parts.join(' '))
  });
  await tick('10.0.0.6');
  assert.deepEqual(calls, ['arping -U -c 1 -w 1 -I wlan0 10.0.0.6', 'ping -c 1 -W 2 -I wlan0 10.0.0.138']);
  await tick('10.0.0.6');
  routerAnswers = false;
  await tick('10.0.0.6');
  await tick('10.0.0.6');
  routerAnswers = true;
  await tick('10.0.0.6');
  assert.deepEqual(lines, ['LAN: router 10.0.0.138 answers', 'LAN: router 10.0.0.138 does not answer',
    'LAN: router 10.0.0.138 answers']);
  calls.length = 0;
  await tick('');
  await tick('fe80::1');
  assert.equal(calls.length, 0, 'no address, or not IPv4: nothing is sent');
});

test('the computers that came over SSH are read from /proc/net/tcp and pinged too, remembered for a week', async () => {
  const tcp = '  sl  local_address rem_address   st tx_queue rx_queue\n' +
    '   0: 0600000A:0016 0400000A:D2F1 01 00000000:00000000\n' +        // 10.0.0.4 -> our SSH, established
    '   1: 0600000A:0016 0500000A:D2F2 06 00000000:00000000\n' +        // time-wait: not counted
    '   2: 0100007F:1E61 0100007F:8F01 01 00000000:00000000\n' +        // aurorad on 127.0.0.1: not SSH
    '   3: 0600000A:0016 08080808:D2F3 01 00000000:00000000\n';         // 8.8.8.8: not a LAN address
  assert.deepEqual(sshRecovery.sshPeers(tcp, '10.0.0.6'), ['10.0.0.4']);
  const files = { '/proc/net/route': 'Iface\tDestination\tGateway\nwlan0\t00000000\t8A00000A\t0003\n', '/proc/net/tcp': tcp };
  const calls = [], lines = [];
  let clock = 1000;
  const tick = sshRecovery.lanPresence({
    fs: { existsSync: () => true, readFileSync: name => { if (!(name in files)) throw new Error('missing'); return files[name]; },
      writeFileSync: (name, text) => { files[name] = text; } },
    run: async (command, args) => { calls.push(command.replace(/.*\//, '') + ' ' + args.join(' ')); },
    log: (...parts) => lines.push(parts.join(' ')), peersFile: '/data/lan-peers.json', now: () => clock
  });
  await tick('10.0.0.6');
  assert.ok(calls.includes('ping -c 1 -W 1 -I wlan0 10.0.0.4'), calls.join(' | '));
  assert.deepEqual(JSON.parse(files['/data/lan-peers.json']), { '10.0.0.4': 1000 });
  assert.ok(lines.includes('LAN: SSH computers 10.0.0.4'));
  files['/proc/net/tcp'] = '  sl  local_address rem_address   st\n';
  clock += 8 * 24 * 3600 * 1000;
  calls.length = 0;
  await tick('10.0.0.6');
  assert.ok(!calls.some(c => c.endsWith('10.0.0.4')), 'forgotten after a week');
});
