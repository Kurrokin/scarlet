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

/* LAN presence (2.5.5), for "SSH not reachable" while the TV is on Wi-Fi. Reproduced on the C4 on 2026-12-12 (about 07:44 to
   07:49 UTC): the TV was on and still associated to its access point (no disconnect, no channel switch in the kernel log), its
   own SSH check kept answering, yet the PC on the router's wired side got no answer to ping or ARP (its entry for the TV sat
   in "Probe"). Nobody answered a broadcast ARP request from the TV then (busybox arping), while the router answered a ping;
   over a working Wi-Fi the router does answer one (2026-12-23), so that silence belongs to the dropout. Every 15 s the TV sends
   the router a ping, which keeps the router's and the access point's tables for the TV fresh, and announces its address with an
   unsolicited ARP for whatever does hear broadcasts. A change in the router's answer is logged ("LAN: router 10.0.0.138
   answers" / "does not answer"). */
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
/* The way back to the wired side (Scarlet, 2026-12-23). The log of the dropout of 2026-12-22, 22:54 UTC: the TV's Wi-Fi link was
   up, frames kept arriving, the router answered every ping, yet the PC on the router's wired side got nothing back until the
   Wi-Fi was joined again at 22:55:23 (the owner switched it off and on). On 2026-12-12 the same: the router answered a ping, but
   nobody answered an ARP request the TV sent to everyone. Pings and announcements do not repair that; joining again does.
   So the TV asks its SSH computers with ARP, which no firewall drops. When one that answered is gone for two rounds:
   - nobody answers a request sent to everyone, not even the router: the way is cut. Join again at once.
   - the router answers it: the computer may only be switched off. Join again once, while nothing plays.
   A router that answers nothing for three rounds counts as cut too. First the short way (wpa_cli reattach, the same access
   point, well under a second), then Wi-Fi off and on. At most once in two minutes, and after three attempts that changed
   nothing, once in half an hour. */
const REST = 2 * 60000, LONG_REST = 30 * 60000;
function lanPresence({ fs, run, log, peersFile, rejoin, playing = () => false, now = () => Date.now() }) {
  let answer = '', busy = false, peers = null;
  let routerMisses = 0, tries = 0, triedAt = -Infinity, joined = false;
  const heard = new Map();          // address -> rounds without an answer, for computers that answered since the last start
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
  const asks = (command, args) => run(command, args).then(() => true, () => false);
  async function repair(route, router, lost, someone) {
    if (!rejoin || !/^wl/.test(route.iface)) return;
    const cut = !await asks(ARPING, ['-b', '-c', '3', '-w', '3', '-I', route.iface, route.gateway]);
    if (!router && (someone || !cut)) return;                            // a router that only ignores pings
    // While something plays: one short try when the way is cut, which takes 0.3 s. Off and on waits for the end.
    if (playing() && (!cut || tries)) return;
    if (now() - triedAt < (tries < 3 ? REST : LONG_REST)) return;
    triedAt = now(); tries++; joined = true;
    const how = cut && tries > 1 ? 'switch' : 'reattach';
    log('LAN:', router ? lost.join(', ') + ' cannot be reached' + (cut ? ', nor anyone else on the network' : '') : 'the router is silent',
      '-> joining the Wi-Fi again (' + (how === 'switch' ? 'off and on' : 'same access point') + ')');
    await Promise.resolve(rejoin(how, route.iface)).catch(err => log('LAN: could not join again:', err.message));
    // A computer that is only switched off is not missed a second time.
    if (!cut) for (const ip of lost) heard.delete(ip);
    routerMisses = 0;
  }
  return async function tick(address) {
    if (busy || !address || !/^\d+\.\d+\.\d+\.\d+$/.test(address)) return;
    let route;
    try { route = defaultRoute(fs.readFileSync('/proc/net/route', 'utf8')); } catch (_) { route = null; }
    if (!route || !/^[\w.-]+$/.test(route.iface)) return;
    busy = true;
    try {
      const arping = fs.existsSync(ARPING);
      if (arping) await asks(ARPING, ['-U', '-c', '1', '-w', '1', '-I', route.iface, address]);
      const ping = fs.existsSync(PING) ? PING : 'ping';
      const ok = await asks(ping, ['-c', '1', '-W', '2', '-I', route.iface, route.gateway]);
      const state = 'router ' + route.gateway + (ok ? ' answers' : ' does not answer');
      if (state !== answer) { answer = state; log('LAN:', state); }
      routerMisses = ok ? 0 : routerMisses + 1;
      learn(address);
      const lost = [];
      for (const ip of Object.keys(loadPeers())) {
        if (!/^\d+\.\d+\.\d+\.\d+$/.test(ip)) continue;
        if (!arping) { await asks(ping, ['-c', '1', '-W', '1', '-I', route.iface, ip]); continue; }
        if (await asks(ARPING, ['-c', '1', '-w', '1', '-I', route.iface, ip])) {
          if (joined && heard.get(ip) !== 0) { joined = false; tries = 0; log('LAN:', ip, 'answers again'); }
          heard.set(ip, 0);
        } else if (heard.has(ip)) {
          heard.set(ip, heard.get(ip) + 1);
          if (heard.get(ip) >= 2) lost.push(ip);
        }
      }
      if (lost.length || routerMisses >= 3) await repair(route, ok, lost, [...heard.values()].includes(0));
    } finally {
      busy = false;
    }
  };
}
module.exports.defaultRoute = defaultRoute;
module.exports.lanPresence = lanPresence;
module.exports.sshPeers = sshPeers;
