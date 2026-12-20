'use strict';
/* Stream relay (2.6.3): the real fix for "the TV episode jumps to the next one after a seek".
 *
 * Some providers' video servers answer a range request that has no end ("bytes=N-") with only part of it (measured on
 * 2026-12-16: 2.35 MB of a 1.55 GB MP4, "206, Content-Range: bytes 832310907-834666495/1554271848"). That is legal
 * HTTP, and desktop browsers ask again for the rest. The C4's media pipeline does not: it plays the few seconds it got,
 * takes the end of that answer for the end of the file and reports "ended" at the full duration, and watched.cx then
 * opens the next episode. The first request (no range) is answered in full, which is why playback from the start
 * worked and every seek (or reconnect) failed.
 *
 * The relay serves such a stream to the pipeline from 127.0.0.1 and asks the server again, piece after piece, until the
 * whole requested range has been sent, so the pipeline gets one complete answer. It only relays https addresses on
 * public hosts, only with the per-start token that aurorad hands to its own pages (the TV player guard and the TV
 * menu), and only GET with a byte range. */
const https = require('https');
const dns = require('dns');
const net = require('net');
const crypto = require('crypto');

const TOKEN = crypto.randomBytes(18).toString('hex');
const PATH = '/relay/';
// The address goes in the path and ends in .mp4: the C4's media stack did not even open a relay address with a query
// string and no extension (2026-12-16), while /relay/.../video.mp4 plays.
const encode = url => Buffer.from(url).toString('base64url');

function privateAddress(ip) {
  if (net.isIPv4(ip)) {
    const [a, b, c] = ip.split('.').map(Number);
    return a === 10 || a === 127 || a === 0 || (a === 169 && b === 254) || (a === 172 && b >= 16 && b <= 31) ||
      (a === 192 && b === 168) || (a === 100 && b >= 64 && b <= 127) || (a === 198 && (b === 18 || b === 19)) ||
      (a === 192 && b === 0 && (c === 0 || c === 2)) || (a === 198 && b === 51 && c === 100) || (a === 203 && b === 0 && c === 113) ||
      a >= 224;
  }
  return /^(::1|::|fc|fd|fe80|::ffff:(10|127|192\.168|172\.(1[6-9]|2\d|3[01]))\.)/i.test(ip);
}
// Resolves the host and refuses local and private networks (the relay must never reach the router or the LAN).
function publicLookup(host, options, callback) {
  if (typeof options === 'function') { callback = options; options = {}; }
  // Node 20 asks for every address at once (options.all) when it tries several in turn.
  dns.lookup(host, { family: 4, all: true }, (err, list) => {
    if (err) return callback(err);
    const ok = (list || []).filter(a => !privateAddress(a.address));
    if (!ok.length) return callback(Object.assign(Error('Private address refused'), { code: 'EACCES' }));
    if (options && options.all) callback(null, ok);
    else callback(null, ok[0].address, ok[0].family);
  });
}
function target(raw) {
  let u;
  try { u = new URL(raw); } catch (_) { return null; }
  if (u.protocol !== 'https:' || u.username || u.password || (u.port && u.port !== '443') || net.isIP(u.hostname)) return null;
  if (!/^[a-z0-9.-]+\.[a-z]{2,}$/i.test(u.hostname) || raw.length > 4096) return null;
  return u;
}
function parseRange(header) {
  const m = /^bytes=(\d{1,15})-(\d{0,15})$/.exec(String(header || '').trim());
  if (!m) return header ? null : { start: 0, end: null, open: true };
  const start = +m[1], end = m[2] === '' ? null : +m[2];
  return end !== null && end < start ? null : { start, end, open: false };
}
// One request to the video server. The 15 s limit covers only the wait for its answer: while the body comes, copy()
// keeps its own idle limit, which stops while the player is not reading (a pause must not cut the stream).
function upstream(u, from, to, req, get, onRequest) {
  return new Promise((resolve, reject) => {
    const r = (get || https.get)({ host: u.hostname, path: u.pathname + u.search, lookup: publicLookup, timeout: 15000, headers: {
      'User-Agent': req.headers['user-agent'] || 'Mozilla/5.0 (Web0S; Linux/SmartTV)', 'Accept': '*/*',
      'Referer': 'https://watched.cx/', 'Range': 'bytes=' + from + '-' + (to === null ? '' : to) } }, piece => {
      r.setTimeout(0);
      piece.on('error', () => {});   // copy() reports a broken piece by what it delivered
      resolve(piece);
    });
    if (onRequest) onRequest(r);
    r.on('timeout', () => r.destroy(Error('Upstream timed out')));
    r.on('error', reject);
  });
}
// Writes at most `room` bytes of a piece; resolves with the bytes written, also when the piece breaks off part-way.
function copy(piece, res, room) {
  return new Promise(done => {
    let got = 0, idle = null, over = false;
    const finish = () => {
      if (over) return;
      over = true; clearTimeout(idle); piece.removeListener('data', onData); res.removeListener('drain', onDrain);
      done(got);
    };
    const arm = () => { clearTimeout(idle); idle = setTimeout(() => piece.destroy(), 20000); };   // only while flowing
    const onDrain = () => { if (!over) { arm(); piece.resume(); } };
    const onData = chunk => {
      if (chunk.length >= room - got) { res.write(chunk.subarray(0, room - got)); got = room; piece.destroy(); return finish(); }
      got += chunk.length;
      if (res.write(chunk)) return arm();
      clearTimeout(idle); piece.pause(); res.once('drain', onDrain);
    };
    piece.on('data', onData); piece.once('end', finish); piece.once('error', finish); piece.once('close', finish);
    arm();
  });
}
const wait = ms => new Promise(r => setTimeout(r, ms));
/* handle(req, res, url, log) → true when the request was a relay request (answered here), false otherwise.
 * get: https.get, or a stand-in in the tests. */
function handle(req, res, url, log, get) {
  if (!url.pathname.startsWith(PATH)) return false;
  const parts = url.pathname.slice(PATH.length).split('/');   // <token>/<address in base64url>/video.mp4
  const fail = (code, why) => { if (!res.headersSent) { res.writeHead(code, { 'Content-Type': 'text/plain' }); res.end(why); } else res.destroy(); };
  if (req.method === 'OPTIONS') {   // Chromium's private-network preflight from the https player page
    res.writeHead(204, { 'Access-Control-Allow-Origin': req.headers.origin || '*', 'Access-Control-Allow-Private-Network': 'true',
      'Access-Control-Allow-Headers': 'range', 'Access-Control-Allow-Methods': 'GET' });
    res.end();
    return true;
  }
  const token = parts[0] || '';
  if (req.method !== 'GET' || token.length !== TOKEN.length || !crypto.timingSafeEqual(Buffer.from(token), Buffer.from(TOKEN))) { fail(403, 'forbidden'); return true; }
  let raw = '';
  try { raw = parts.length === 3 && parts[2] === 'video.mp4' ? Buffer.from(parts[1], 'base64url').toString() : ''; } catch (_) { raw = ''; }
  const u = target(raw);
  const range = parseRange(req.headers.range);
  if (!u || !range) { fail(400, 'bad request'); return true; }
  // The player hangs up when it seeks or stops: drop the request in flight and the piece being copied.
  let closed = false, pending = null, active = null;
  res.on('close', () => { closed = true; if (pending) pending.destroy(); if (active) active.destroy(); });
  res.on('error', () => {});      // a write after the player hung up
  (async () => {
    let from = u, at = range.start, last = range.end, total = null, rounds = 0, misses = 0, hops = 0;
    while (!closed) {
      let piece;
      try { piece = await upstream(from, at, last, req, get, r => { pending = r; }); }
      catch (err) {
        pending = null;
        if (closed) return;
        if (!res.headersSent || ++misses > 3) throw err;
        await wait(400 * misses);     // a dropped connection mid-stream: ask again from where it broke off
        continue;
      }
      pending = null;
      if (closed) { piece.destroy(); return; }
      const status = piece.statusCode;
      // The provider may send the file from another server: follow up to 3 hops, each checked like the first address.
      if (status >= 301 && status <= 308 && status !== 304 && piece.headers.location && hops < 3) {
        piece.resume();
        let next = null;
        try { next = target(new URL(piece.headers.location, from.href).href); } catch (_) { next = null; }
        if (!next) return fail(502, 'redirect refused');
        from = next; hops++;
        continue;
      }
      if (status >= 500 && res.headersSent && ++misses <= 3) { piece.resume(); await wait(400 * misses); continue; }
      let m = /^bytes (\d+)-(\d+)\/(\d+)$/.exec(piece.headers['content-range'] || '');
      const length = +piece.headers['content-length'];
      if (status === 200 && at === 0) {
        if (length > 0) m = [null, '0', String(length - 1), String(length)];
        else if (range.open && !res.headersSent) {   // the whole file, length unknown: pass it through as it comes
          res.writeHead(200, { 'Content-Type': 'video/mp4', 'Access-Control-Allow-Origin': '*', 'Cache-Control': 'no-store' });
          active = piece;
          await copy(piece, res, Infinity);
          if (!closed) res.end();
          return;
        }
      } else if (status !== 206) m = null;
      if (!m || +m[1] !== at || +m[2] < at || (total !== null && +m[3] !== total)) {
        piece.resume();
        return fail(status === 416 ? 416 : 502, 'upstream ' + status);
      }
      if (total === null) {
        total = +m[3];
        if (last === null || last >= total) last = total - 1;
        if (at > last) { piece.resume(); return fail(416, 'range not satisfiable'); }
        res.writeHead(range.open ? 200 : 206, Object.assign({ 'Content-Type': 'video/mp4', 'Accept-Ranges': 'bytes',
          'Access-Control-Allow-Origin': '*', 'Cache-Control': 'no-store', 'Content-Length': last - at + 1 },
          range.open ? {} : { 'Content-Range': 'bytes ' + at + '-' + last + '/' + total }));
      }
      active = piece;
      const got = await copy(piece, res, last - at + 1);
      active = null;
      if (closed) return;
      at += got;                       // what really arrived (a piece that broke off is asked again from there)
      if (at > last) { res.end(); return; }
      if (got) misses = 0;
      else if (++misses > 3) return fail(502, 'upstream stalled');
      if (++rounds > 20000) return fail(502, 'too many pieces');
    }
  })().catch(err => { if (!closed) { if (log) log('stream relay:', err.message); fail(502, 'relay failed'); } });
  return true;
}
const address = (port, url) => 'http://127.0.0.1:' + port + PATH + TOKEN + '/' + encode(url) + '/video.mp4';
module.exports = { handle, address, parseRange, target, privateAddress, TOKEN };

// Keep provider URLs out of the native downloader. Short lived opaque handles
// resolve only to the tracks returned by a recent local playback request.
const tracks = new Map();
const captionLimit = 2 * 1024 * 1024;
function captionAddress(url) {
  if (typeof url !== 'string' || !target(url)) return null;
  const id = crypto.randomBytes(18).toString('hex');
  while (tracks.size >= 80) tracks.delete(tracks.keys().next().value);
  tracks.set(id, {url, until:Date.now()+6*3600*1000});
  return '/scarlet/caption/' + id;
}
function caption(path, res, get=https.get) {
  const entry = tracks.get(path.slice('/scarlet/caption/'.length));
  let active, pending, timer, done=false;
  function finish(code, body) {
    if (done) return;
    done=true;
    clearTimeout(timer);
    active?.destroy();
    pending?.destroy();
    if (res.destroyed || !code) return;
    res.writeHead(code, {'Content-Type':'text/plain; charset=utf-8','Cache-Control':'no-store'});
    res.end(body);
  }
  if (!entry || entry.until<Date.now()) return finish(404);
  res.once('close',()=>finish(0));
  res.once('error',()=>finish(0));
  timer=setTimeout(()=>finish(504),10000);
  function read(url,hops) {
    const u=target(url);
    if (!u || hops>3) return finish(502);
    const request=get({host:u.hostname,path:u.pathname+u.search,lookup:publicLookup,agent:false,
      headers:{Accept:'text/vtt,text/plain,*/*','Accept-Encoding':'identity'}}, response=>{
      if(done || request!==pending) return response.destroy();
      active=response;
      response.once('error',()=>{if(active===response)finish(502);});
      if ([301,302,303,307,308].includes(response.statusCode) && response.headers.location) {
        active=null;
        response.destroy();
        try { read(new URL(response.headers.location,u).href,hops+1); } catch (_) {finish(502);}
        return;
      }
      if(response.statusCode!==200) return finish(502);
      if(Number(response.headers['content-length'])>captionLimit) return finish(413);
      let length=0;
      const chunks=[];
      response.on('data',chunk=>{
        if(done)return;
        length+=chunk.length;
        if(length>captionLimit)return finish(413);
        chunks.push(chunk);
      });
      response.once('end',()=>{if(!done)finish(200,Buffer.concat(chunks,length));});
      response.once('close',()=>{if(!done)finish(502);});
    });
    pending=request;
    request.once('error',()=>{if(request===pending)finish(502);});
  }
  try {read(entry.url,0);} catch(_){finish(502);}
}
module.exports.captionAddress=captionAddress;
module.exports.caption=caption;
