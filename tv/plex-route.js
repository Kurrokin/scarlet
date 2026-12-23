'use strict';
const { isIPv4 } = require('net');

// Keep the installer-configured route attached to the interface that can reach its gateway.
// The TV may move between Ethernet and Wi-Fi without rebooting.
// The server's address can change too (DHCP): on the C4 the PC moved from 10.0.0.4 to 10.0.0.5 and the PC player fell back
// to Plex's relay, where a film stops after it starts. serverHost() gives the server's current home address (from Plex);
// when it is on the gateway's network, the route follows it (2.5.0) and the one to the old address goes.
// The route is only for the times the TV cannot reach the server directly (2026-12-23). Beside a working direct way it sends the
// TV's answers to that computer over the router, those of an SSH session too. So the server is asked with ARP on the default
// route's interface: when it answers, our own route (static, over the configured gateway) goes, and only after two checks in a
// row without an answer it comes back. answersDirectly(host, device) resolves to true or false.
function sameNetwork(a, b) { return a.split('.').slice(0, 3).join('.') === b.split('.').slice(0, 3).join('.'); }
module.exports = function createPlexRoute(readConfig, ip, log, serverHost, answersDirectly) {
  let checking = null, followed = '', silent = 0;
  async function ensure() {
    let [host, gateway, extra] = readConfig().trim().split(/\s+/);
    if (!isIPv4(host) || !isIPv4(gateway) || extra) return false;
    const moved = serverHost ? String(serverHost() || '') : '';
    const to = isIPv4(moved) && moved !== gateway && sameNetwork(moved, gateway) ? moved : host, before = followed || host;
    if (to !== before) {
      log('Plex server is at ' + to + ' now (configured ' + host + '): the route follows it');
      await ip(['-4', 'route', 'del', before + '/32', 'via', gateway, 'proto', 'static']);     // refused when there is none
      silent = 0;
    }
    followed = host = to;

    const defaults = await ip(['-4', 'route', 'show', 'default']);
    if (defaults === null) return false;
    const route = defaults.split('\n').map(line => line.trim().split(/\s+/)).find(fields =>
      fields[0] === 'default' && fields[fields.indexOf('via') + 1] === gateway && fields.includes('dev'));
    if (!route) return false;
    const device = route[route.indexOf('dev') + 1];
    if (!/^[\w.:-]+$/.test(device || '')) return false;

    const target = host + '/32';
    const existing = await ip(['-4', 'route', 'show', target]);
    if (existing === null) return false;
    const current = existing.trim().split('\n').filter(Boolean).map(line => line.trim().split(/\s+/));
    const ours = fields => fields[fields.indexOf('via') + 1] === gateway && fields[fields.indexOf('proto') + 1] === 'static';
    if (await answersDirectly(host, device)) {
      silent = 0;
      if (!current.some(ours) || await ip(['-4', 'route', 'del', target, 'via', gateway, 'proto', 'static']) === null) return false;
      log('Plex LAN route removed: ' + host + ' answers directly on ' + device);
      return true;
    }
    silent++;
    if (current.some(fields => fields[fields.indexOf('via') + 1] === gateway &&
      fields[fields.indexOf('dev') + 1] === device)) return false;
    if (current.length ? current.length !== 1 || !ours(current[0]) : silent < 2) return false;

    const result = await ip(['-4', 'route', current.length ? 'replace' : 'add', target,
      'via', gateway, 'dev', device, 'proto', 'static']);
    if (result === null) return false;
    log('Plex LAN route refreshed via ' + device);
    return true;
  }
  return function checkRoute() {
    if (!checking) checking = ensure().catch(err => { log('Plex LAN route:', err.message); return false; })
      .finally(() => { checking = null; });
    return checking;
  };
};
