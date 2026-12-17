'use strict';
/* Aurora TV Player guard (2.6.3). Aurora TV Player (com.aurora.tvplayer) shows watched.cx's own player as a top-level
 * page, so Aurora's code cannot run there as part of the app. While the player is in front, aurorad attaches to its page
 * over WebAppMgr's DevTools port (it connects to 127.0.0.1:9998) and installs tv/tvplayer-page.js, which
 *   - stops the false "ended" the C4's media pipeline reports after some seeks (it made the site open the next episode),
 *   - asks "Leave this episode?" on BACK, like Aurora's own players, and
 *   - reports where the viewer is (route, progress, leave) through one binding.
 * Nothing of the launcher (its key, its API) reaches the page. If the port does not answer, the player works as in
 * 2.6.2 and BACK closes it (aurorad's fallback). */
const http = require('http');
const net = require('net');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const PORT = 9998;
const BINDING = 'auroraTvPlayer';
const PAGE_URL = /^https:\/\/(?:www\.)?watched\.cx\//;
const SOURCE = fs.readFileSync(path.join(__dirname, 'tvplayer-page.js'), 'utf8');

function targets() {
  return new Promise((resolve, reject) => {
    const req = http.get({ host: '127.0.0.1', port: PORT, path: '/json/list', timeout: 2000 }, res => {
      let body = '';
      res.setEncoding('utf8');
      res.on('data', chunk => { if ((body += chunk).length > 2e6) req.destroy(Error('Too large')); });
      res.on('end', () => { try { resolve(JSON.parse(body)); } catch (err) { reject(err); } });
    });
    req.on('timeout', () => req.destroy(Error('DevTools timed out')));
    req.on('error', reject);
  });
}

/* A small DevTools client: one page, text frames only, events to a callback. */
function connect(wsUrl, onEvent, onClose) {
  const { pathname } = new URL(wsUrl);
  return new Promise((resolve, reject) => {
    const socket = net.connect(PORT, '127.0.0.1');
    const waiting = new Map();
    let buffer = Buffer.alloc(0), open = false, id = 0, closed = false;
    socket.setNoDelay(true);
    socket.setTimeout(5000, () => { if (!open) socket.destroy(Error('DevTools handshake timed out')); });
    function finish(err) {
      if (closed) return;
      closed = true;
      for (const wait of waiting.values()) { clearTimeout(wait.timer); wait.fail(err || Error('DevTools closed')); }
      waiting.clear();
      if (!open) reject(err || Error('DevTools closed'));
      else onClose && onClose();
    }
    socket.on('error', finish);
    socket.on('close', () => finish());
    socket.write('GET ' + pathname + ' HTTP/1.1\r\nHost: 127.0.0.1:' + PORT + '\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n' +
      'Sec-WebSocket-Key: ' + crypto.randomBytes(16).toString('base64') + '\r\nSec-WebSocket-Version: 13\r\n\r\n');
    function frame(opcode, payload) {
      const mask = crypto.randomBytes(4), n = payload.length;
      const head = n < 126 ? Buffer.from([0x80 | opcode, 0x80 | n]) :
        n < 65536 ? Buffer.from([0x80 | opcode, 0xfe, n >> 8, n & 255]) :
          Buffer.concat([Buffer.from([0x80 | opcode, 0xff, 0, 0, 0, 0]), (() => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; })()]);
      const body = Buffer.alloc(n);
      for (let i = 0; i < n; i++) body[i] = payload[i] ^ mask[i & 3];
      socket.write(Buffer.concat([head, mask, body]));
    }
    function send(method, params, ms = 4000) {
      if (closed) return Promise.reject(Error('DevTools closed'));
      const current = ++id;
      frame(1, Buffer.from(JSON.stringify({ id: current, method, params: params || {} })));
      return new Promise((done, fail) => {
        const timer = setTimeout(() => { waiting.delete(current); fail(Error(method + ' timed out')); }, ms);
        waiting.set(current, { done, fail, timer });
      });
    }
    let parts = [];
    socket.on('data', chunk => {
      buffer = Buffer.concat([buffer, chunk]);
      if (!open) {
        const end = buffer.indexOf('\r\n\r\n');
        if (end < 0) return;
        if (!/^HTTP\/1\.1 101/.test(buffer.slice(0, end).toString())) { socket.destroy(Error('Upgrade refused')); return; }
        buffer = buffer.slice(end + 4); open = true; socket.setTimeout(0);
        resolve({ send, close: () => socket.destroy() });
      }
      while (buffer.length >= 2) {
        const fin = buffer[0] & 0x80, opcode = buffer[0] & 15;
        let length = buffer[1] & 127, offset = 2;
        if (length === 126) { if (buffer.length < 4) return; length = buffer.readUInt16BE(2); offset = 4; }
        else if (length === 127) { if (buffer.length < 10) return; length = Number(buffer.readBigUInt64BE(2)); offset = 10; }
        if (length > 16e6) { socket.destroy(Error('Frame too large')); return; }
        if (buffer.length < offset + length) return;
        const payload = buffer.slice(offset, offset + length);
        buffer = buffer.slice(offset + length);
        if (opcode === 8) { socket.destroy(); return; }
        if (opcode === 9) { frame(10, payload); continue; }
        if (opcode !== 0 && opcode !== 1) continue;
        parts.push(payload);
        if (!fin) continue;
        const text = Buffer.concat(parts).toString(); parts = [];
        let message;
        try { message = JSON.parse(text); } catch (_) { continue; }
        if (message.id && waiting.has(message.id)) {
          const wait = waiting.get(message.id); waiting.delete(message.id); clearTimeout(wait.timer);
          if (message.error) wait.fail(Error(message.error.message)); else wait.done(message.result);
        } else if (message.method) {
          try { onEvent(message); } catch (_) { /* one bad event must not end the session */ }
        }
      }
    });
  });
}

/* createGuard({ log, onMessage }) → { start(), stop(), back(), attached() }
 * start(): attaches to the player's watched.cx page (looks for up to 40 s while the player opens), installs the page
 * script for this and every later document of that page. back(): what BACK did in the page ('dialog', 'stay', 'leave')
 * or null when the guard is not attached. */
function createGuard({ log, onMessage, inFront, relayBase }) {
  // The page script with the stream relay's address of this start (or none).
  const script = SOURCE.split("'__AURORA_RELAY__'").join(JSON.stringify(relayBase || ''));
  let session = null, looking = 0, generation = 0;
  async function attach(gen) {
    const list = await targets().catch(() => []);
    const page = list.find(t => t.type === 'page' && PAGE_URL.test(t.url || '') && t.webSocketDebuggerUrl);
    if (!page || gen !== generation) return false;
    // Messages count only from the player page's own document (its main frame's default context), never from the
    // site's ad or embed frames, which get the binding function too.
    const s = { id: page.id, cdp: null, contexts: new Set() };
    s.cdp = await connect(page.webSocketDebuggerUrl, message => {
      const p = message.params || {};
      if (message.method === 'Runtime.executionContextCreated') {
        const aux = p.context?.auxData || {};
        if (aux.isDefault && aux.frameId === s.id) s.contexts.add(p.context.id);
      } else if (message.method === 'Runtime.executionContextDestroyed') s.contexts.delete(p.executionContextId);
      else if (message.method === 'Runtime.executionContextsCleared') s.contexts.clear();
      else if (message.method === 'Runtime.bindingCalled' && p.name === BINDING && s.contexts.has(p.executionContextId)) {
        let data;
        try { data = JSON.parse(String(p.payload).slice(0, 4000)); } catch (_) { return; }
        if (data && typeof data.type === 'string') onMessage(data);
      }
    }, () => {
      if (session !== s) return;
      session = null;
      log('TV player guard: page closed');
      // The player is still in front (the page reloaded, or the connection dropped): attach again.
      if (inFront && inFront()) setTimeout(() => { if (!session && inFront()) guard.start(); }, 1000);
    });
    try {
      if (gen !== generation) throw Error('superseded');
      await s.cdp.send('Runtime.enable');
      await s.cdp.send('Runtime.addBinding', { name: BINDING });
      await s.cdp.send('Page.addScriptToEvaluateOnNewDocument', { source: script }).catch(err => log('TV player guard: no script for new pages:', err.message));
      // A page that already has the script (aurorad restarted while the player stayed open) gets this start's relay
      // address: the old one's token is no longer accepted.
      const r = await s.cdp.send('Runtime.evaluate', { expression: script + '\n;if (window.__auroraTv && window.__auroraTv.setRelay) ' +
        'window.__auroraTv.setRelay(' + JSON.stringify(relayBase || '') + ');typeof window.__auroraTv', returnByValue: true });
      if (r.exceptionDetails || r.result?.value !== 'object') throw Error('page script refused');
      if (gen !== generation) throw Error('superseded');
    } catch (err) {
      s.cdp.close();                                     // never leave a half-attached connection behind
      if (err.message === 'superseded') return false;
      throw err;
    }
    session = s;
    log('TV player guard: attached to', page.url.replace(/[?#].*$/, '').slice(0, 80));
    return true;
  }
  const guard = {
    attached: () => !!session,
    start() {
      if (session || looking) return;
      const gen = ++generation, until = Date.now() + 40000;
      looking = gen;
      const done = () => { if (looking === gen) looking = 0; };
      const tick = () => {
        if (gen !== generation) return done();
        attach(gen).then(ok => {
          if (ok || gen !== generation || Date.now() > until) {
            done();
            if (!ok && gen === generation && !session) log('TV player guard: no player page to attach to');
          } else setTimeout(tick, 500);
        }, err => {
          log('TV player guard:', err.message);
          if (gen === generation && Date.now() < until) setTimeout(tick, 1000); else done();
        });
      };
      tick();
    },
    stop() {
      generation++; looking = 0;
      if (session) { const s = session; session = null; s.cdp.close(); }
    },
    async back() {
      if (!session) return null;
      try {
        const r = await session.cdp.send('Runtime.evaluate', {
          expression: 'window.__auroraTv ? window.__auroraTv.back() : "none"', returnByValue: true }, 1500);
        const value = r.result?.value;
        return ['dialog', 'stay', 'leave'].includes(value) ? value : null;
      } catch (err) { log('TV player guard: BACK not delivered:', err.message); return null; }
    }
  };
  return guard;
}

// '/tv/100001?s=6&e=5' or '/movie/42' → the catalog's title key, season and episode; null for anything else.
function parsePath(p) {
  const m = /^\/(tv|movie)\/([1-9]\d{0,9})(?:\?s=(\d{1,4})&e=([1-9]\d{0,5}))?$/.exec(String(p || ''));
  if (!m || (m[1] === 'tv') !== (m[3] !== undefined)) return null;
  return { path: m[0], key: m[1] + '-' + m[2], season: m[3] === undefined ? null : +m[3], n: m[4] === undefined ? 1 : +m[4] };
}

module.exports = { createGuard, parsePath, connect, targets };
