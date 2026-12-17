'use strict';
const net = require('node:net');

const MARKER = '/var/luna/preferences/webosbrew_sshd_enabled';
const DROPBEAR = '/media/developer/apps/usr/palm/services/org.webosbrew.hbchannel.service/bin/dropbear';
const HOST_KEY = '/var/lib/webosbrew/sshd/dropbear_ed25519_host_key';

function banner(host) {
  return new Promise(resolve => {
    const socket = net.createConnection({ host, port: 22 });
    let text = '', settled = false;
    const done = ok => { if (settled) return; settled = true; socket.destroy(); resolve(ok); };
    socket.setTimeout(1800, () => done(false));
    socket.on('error', () => done(false));
    socket.on('close', () => done(false));
    socket.on('data', chunk => {
      text += chunk.toString('ascii');
      if (/(?:^|\n)SSH-2\.0-/.test(text)) done(true);
      else if (text.length > 2048) done(false);
    });
  });
}

module.exports = function sshRecovery({ fs, run, log, probe = async () => await banner('127.0.0.1') || await banner('::1'),
  kill = (pid, signal) => process.kill(pid, signal) }) {
  let checking = false, failures = 0;
  return async function ensureSsh() {
    if (checking || !fs.existsSync(MARKER) || !fs.existsSync(DROPBEAR) || !fs.existsSync(HOST_KEY)) return;
    const tables = ['/proc/net/tcp', '/proc/net/tcp6'].flatMap(file => {
      try { return [fs.readFileSync(file, 'utf8')]; } catch (_) { return []; }
    });
    if (!tables.length) return;
    const listeners = tables.flatMap(table => table.split('\n').filter(line => {
      const [, local, , state] = line.trim().split(/\s+/);
      return state === '0A' && local?.endsWith(':0016');
    }).map(line => line.trim().split(/\s+/)[9]));
    checking = true;
    try {
      if (listeners.length) {
        if (await probe()) { failures = 0; return; }
        if (++failures < 3) return;
        // A listening socket can outlive a responsive SSH service. Restart only the
        // configured Homebrew parent that owns it, retaining active session children.
        const owners = fs.readdirSync('/proc').filter(pid => /^\d+$/.test(pid)).filter(pid => {
          try {
            if (fs.readlinkSync('/proc/' + pid + '/exe').replace(/ \(deleted\)$/, '') !== DROPBEAR) return false;
            return fs.readdirSync('/proc/' + pid + '/fd').some(fd => {
              try { return listeners.some(inode => fs.readlinkSync('/proc/' + pid + '/fd/' + fd) === 'socket:[' + inode + ']'); }
              catch (_) { return false; }
            });
          } catch (_) { return false; }
        });
        if (owners.length !== 1) { log('SSH listener did not answer; owner is not the configured Homebrew parent'); return; }
        if (!fs.existsSync(MARKER)) return;
        kill(Number(owners[0]), 'SIGTERM');
        log('Restarting unresponsive Homebrew SSH listener after three failed banner checks');
      }
      if (!fs.existsSync(MARKER)) return;
      await run(DROPBEAR, ['-r', HOST_KEY]);
      failures = 0;
      log('Restored the configured Homebrew SSH listener');
    } catch (error) {
      log('Homebrew SSH recovery:', error.message);
    } finally {
      checking = false;
    }
  };
};
module.exports.banner = banner;

/* LAN presence (2.5.5), for "SSH not reachable" while the TV is on Wi-Fi. Reproduced on the C4 on 2026-12-12 (about 07:44 to
   07:49 UTC): the TV was on and still associated to its access point (no disconnect, no channel switch in the kernel log), its
   own SSH check kept answering, yet the PC on the router's wired side got no answer to ping or ARP (its entry for the TV sat
   in "Probe"). Broadcast ARP from the TV gets no reply from anyone on this network (busybox arping, 2026-12-12), while a
   unicast ping to the router does. So every 15 s the TV sends the router a ping, which keeps the router's and the access
   point's tables for the TV fresh, and announces its address with an unsolicited ARP for whatever does hear broadcasts. A
   change in the router's answer is logged ("LAN: router 10.0.0.138 answers" / "does not answer"). */
const ARPING = '/usr/bin/arping';
const PING = '/bin/ping';
// The default route from /proc/net/route: { iface, gateway } (gateway as a dotted address), or null.
function defaultRoute(text) {
  for (const line of String(text || '').split('\n').slice(1)) {
    const f = line.trim().split(/\s+/);
    if (f.length < 3 || f[1] !== '00000000' || !/^[0-9A-Fa-f]{8}$/.test(f[2]) || f[2] === '00000000') continue;
    const n = parseInt(f[2], 16);       // little-endian on the TV's ARM
    return { iface: f[0], gateway: [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, n >>> 24].join('.') };
  }
  return null;
}
/* The LAN computers that came to this TV over SSH (2.5.5): the second dropout of 2026-12-12 (about 08:00 to 08:12 UTC)
   had the router answering the TV every 15 s while the PC still reached nothing, so the TV also sends each such computer
   a ping every 15 s (the PC's firewall may not answer; the packets still keep the way back in use). Learned from the
   established connections to port 22 in /proc/net/tcp, kept in peersFile for a week, at most four. */
function sshPeers(text, own) {
  const found = [];
  for (const line of String(text || '').split('\n').slice(1)) {
    const f = line.trim().split(/\s+/);
    if (f.length < 4 || !/:0016$/.test(f[1]) || f[3] !== '01') continue;
    const hex = (f[2].split(':')[0] || '');
    if (!/^[0-9A-Fa-f]{8}$/.test(hex)) continue;
    const n = parseInt(hex, 16), ip = [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, n >>> 24].join('.');
    if (ip !== own && /^(10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(ip) && !found.includes(ip)) found.push(ip);
  }
  return found;
}
const WEEK = 7 * 24 * 3600 * 1000;
function lanPresence({ fs, run, log, peersFile, now = () => Date.now() }) {
  let answer = '', busy = false, peers = null;
  function loadPeers() {
    if (peers) return peers;
    try { peers = JSON.parse(fs.readFileSync(peersFile, 'utf8')) || {}; } catch (_) { peers = {}; }
    return peers;
  }
  function learn(address) {
    let text = '';
    try { text = fs.readFileSync('/proc/net/tcp', 'utf8'); } catch (_) { return; }
    const known = loadPeers(), t = now();
    let changed = false;
    for (const ip of sshPeers(text, address)) { if (!known[ip]) changed = true; known[ip] = t; }
    for (const ip of Object.keys(known)) if (t - known[ip] > WEEK) { delete known[ip]; changed = true; }
    const keep = Object.keys(known).sort((a, b) => known[b] - known[a]).slice(0, 4);
    for (const ip of Object.keys(known)) if (!keep.includes(ip)) { delete known[ip]; changed = true; }
    if (changed && peersFile) {
      try { fs.writeFileSync(peersFile, JSON.stringify(known) + '\n'); } catch (_) { /* kept in memory */ }
      log('LAN: SSH computers', Object.keys(known).join(', ') || 'none');
    }
  }
  return async function tick(address) {
    if (busy || !address || !/^\d+\.\d+\.\d+\.\d+$/.test(address)) return;
    let route;
    try { route = defaultRoute(fs.readFileSync('/proc/net/route', 'utf8')); } catch (_) { route = null; }
    if (!route || !/^[\w.-]+$/.test(route.iface)) return;
    busy = true;
    try {
      if (fs.existsSync(ARPING)) await run(ARPING, ['-U', '-c', '1', '-w', '1', '-I', route.iface, address]).catch(() => {});
      const ping = fs.existsSync(PING) ? PING : 'ping';
      const ok = await run(ping, ['-c', '1', '-W', '2', '-I', route.iface, route.gateway]).then(() => true, () => false);
      const state = 'router ' + route.gateway + (ok ? ' answers' : ' does not answer');
      if (state !== answer) { answer = state; log('LAN:', state); }
      learn(address);
      for (const ip of Object.keys(loadPeers())) {
        if (/^\d+\.\d+\.\d+\.\d+$/.test(ip)) await run(ping, ['-c', '1', '-W', '1', '-I', route.iface, ip]).catch(() => {});
      }
    } finally {
      busy = false;
    }
  };
}
module.exports.defaultRoute = defaultRoute;
module.exports.lanPresence = lanPresence;
module.exports.sshPeers = sshPeers;
