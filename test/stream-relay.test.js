'use strict';
// 2.6.3: the stream relay (seeks in progressive streams) and the TV menu's Watched API reader.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const relay = require('../tv/stream-relay');
const api = require('../tv/catalog-tv-api');

test('the relay takes only https addresses on named public hosts', () => {
  assert.ok(relay.target('https://manifest.casa/p/abc.png'));
  for (const bad of ['http://manifest.casa/x', 'https://10.0.0.1/x', 'https://user:pw@host.com/x', 'https://host.com:8443/x', 'https://localhost/x', 'file:///etc/passwd'])
    assert.equal(relay.target(bad), null, bad);
  for (const ip of ['10.0.0.6', '127.0.0.1', '192.168.1.1', '172.20.0.1', '169.254.1.1', '100.64.0.1', '0.0.0.0']) assert.ok(relay.privateAddress(ip), ip);
  assert.equal(relay.privateAddress('104.21.3.4'), false);
});

test('ranges: open, closed and refused forms', () => {
  assert.deepEqual(relay.parseRange(undefined), { start: 0, end: null, open: true });
  assert.deepEqual(relay.parseRange('bytes=832310907-'), { start: 832310907, end: null, open: false });
  assert.deepEqual(relay.parseRange('bytes=0-1023'), { start: 0, end: 1023, open: false });
  for (const bad of ['bytes=5-1', 'bytes=-500', 'items=0-1', 'bytes=0-1,5-9']) assert.equal(relay.parseRange(bad), null, bad);
});

test('a relay address needs this start token and the .mp4 form', async () => {
  const good = relay.address(7777, 'https://manifest.casa/p/abc.png');
  assert.match(good, /^http:\/\/127\.0\.0\.1:7777\/relay\/[0-9a-f]+\/[\w-]+\/video\.mp4$/);
  const answer = path => new Promise(resolve => {
    const res = { headersSent: false, writeHead(code) { this.code = code; this.headersSent = true; }, end() { resolve(this.code); }, destroy() { resolve('destroyed'); } };
    const req = { method: 'GET', headers: {}, on() {} };
    relay.handle(req, res, new URL(path, 'http://localhost'));
  });
  assert.equal(await answer(good.replace(/\/relay\/[0-9a-f]+\//, '/relay/' + '0'.repeat(36) + '/')), 403);
  assert.equal(await answer(good.replace('/video.mp4', '/other.mp4')), 400);
  assert.equal(relay.handle({}, {}, new URL('http://localhost/apps')), false);
});

test('Watched API titles become catalog cards; unknown shapes are dropped', () => {
  const a = api.card({ id: 100001, type: 'tv', title: 'A Quiet Series', poster: 'https://image.tmdb.org/p.jpg',
    backdrop: 'javascript:alert(1)', year: '2021', meta: ['Series', 'Comedy', '2021'], overview: 'Three strangers.' });
  assert.equal(a.key, 'tv-100001');
  assert.equal(a.format, 'Series');
  assert.equal(a.banner, '');
  assert.deepEqual(a.genres, ['Comedy']);
  assert.equal(api.card({ id: -1, type: 'tv', title: 'x' }), null);
  assert.equal(api.card({ id: 5, type: 'person', title: 'x' }), null);
});

test('Watched API detail and play answers keep the page reader shapes', async () => {
  const replies = {
    '/api/tvapp/v1/title/tv/9': { title: { id: 9, type: 'tv', title: 'Series' }, credits: ['Cast: A One, B Two', 'Creators: C'],
      seasons: [{ number: 1, count: 2 }, { number: 2, count: 1 }], similar: [{ id: 3, type: 'movie', title: 'Film' }], rating: 'TV-MA' },
    '/api/tvapp/v1/title/tv/9/season/2?page=1': { pages: 1, episodes: [{ number: 1, title: 'Back', runtime: 40, still: 'https://img/s.jpg' }] },
    '/api/tvapp/v1/play': { servers: [{ id: 'jycdn', online: true, resolver: 'api' }, { id: 'iris', online: true, resolver: 'box' }], stream: { sources: [], placeholder: true } },
    '/api/tvapp/v1/server': { stream: { kind: 'mp4', server: 'jycdn', sources: [{ url: 'https://cdn.example/p/x.png', quality: '1080p', name: 'Phoenix', kind: 'mp4' }],
      subtitles: [{ url: 'https://cdn.example/s.vtt', label: 'English', language: 'en' }] } }
  };
  const asked = [];
  const get = async (path, body) => { asked.push(path + (body ? ' ' + JSON.stringify(body) : '')); if (!replies[path]) throw Error('HTTP 404'); return replies[path]; };
  const d = await api.answer({ kind: 'detail', id: 'tv-9', season: 2 }, get);
  assert.equal(d.title.season, 2);
  assert.equal(d.title.episodeCount, 3);
  assert.deepEqual(d.title.cast, ['A One', 'B Two']);
  assert.equal(d.episodes[0].still, 'https://img/s.jpg');
  assert.equal(d.title.relations[0].key, 'movie-3');
  const p = await api.answer({ kind: 'play', id: 'tv-9', season: 2, ep: 1 }, get);
  assert.equal(p.sources[0].url, 'https://cdn.example/p/x.png');
  assert.equal(p.tracks[0].lang, 'en');
  assert.ok(asked.some(x => x.startsWith('/api/tvapp/v1/server') && x.includes('"server":"jycdn"')));
  assert.ok(!asked.some(x => x.includes('"server":"iris"')));
});

// A stand-in for the provider's server: answers any range with at most `piece` bytes, like the CDN measured on the C4.
const { EventEmitter } = require('node:events');
const { PassThrough } = require('node:stream');
const FILE = Buffer.from(Array.from({ length: 10000 }, (_, i) => i % 251));
function cdn({ piece = 3000, whole = false, breakFirst = false, hold = false } = {}) {
  const asked = [], requests = [];
  const get = (options, onResponse) => {
    const r = new EventEmitter();
    r.setTimeout = () => {};
    r.destroy = err => { r.destroyed = true; if (err) r.emit('error', err); };
    requests.push(r);
    const m = /^bytes=(\d+)-(\d*)$/.exec(options.headers.Range);
    const from = +m[1], to = m[2] === '' ? FILE.length - 1 : Math.min(+m[2], FILE.length - 1);
    asked.push(from + '-' + (m[2] || ''));
    if (hold) return r;
    setImmediate(() => {
      if (r.destroyed) return;
      const body = new PassThrough();
      if (whole) { body.statusCode = 200; body.headers = { 'content-length': String(FILE.length) }; onResponse(body); body.end(FILE); return; }
      const end = Math.min(to, from + piece - 1);
      body.statusCode = 206;
      body.headers = { 'content-range': 'bytes ' + from + '-' + end + '/' + FILE.length, 'content-length': String(end - from + 1) };
      onResponse(body);
      if (breakFirst && asked.length === 1) { body.write(FILE.subarray(from, from + 1000)); setImmediate(() => body.destroy(Error('ECONNRESET'))); return; }
      body.end(FILE.subarray(from, end + 1));
    });
    return r;
  };
  return { get, asked, requests };
}
function serve(range, server) {
  const res = new EventEmitter();
  const out = { res, chunks: [], code: 0, headers: null };
  out.done = new Promise(resolve => {
    Object.assign(res, {
      headersSent: false,
      writeHead(code, headers) { out.code = code; out.headers = headers; this.headersSent = true; },
      write(chunk) { out.chunks.push(Buffer.from(chunk)); return true; },
      end(text) { out.ended = true; resolve(out); },
      destroy() { out.destroyed = true; resolve(out); }
    });
  });
  const req = { method: 'GET', headers: range ? { range } : {} };
  relay.handle(req, res, new URL(relay.address(7777, 'https://cdn.example.com/p/file.png').replace('http://127.0.0.1:7777', ''), 'http://localhost'), null, server.get);
  return out;
}

test('the relay asks again piece after piece until the whole range is sent', async () => {
  const server = cdn();
  const out = await serve('bytes=100-', server).done;
  assert.equal(out.code, 206);
  assert.equal(out.headers['Content-Length'], 9900);
  assert.equal(out.headers['Content-Range'], 'bytes 100-9999/10000');
  assert.ok(Buffer.concat(out.chunks).equals(FILE.subarray(100)));
  assert.deepEqual(server.asked, ['100-', '3100-9999', '6100-9999', '9100-9999']);
});

test('a closed range answered with the whole file sends exactly the range', async () => {
  const out = await serve('bytes=0-4999', cdn({ whole: true })).done;
  assert.equal(out.code, 206);
  assert.equal(out.headers['Content-Length'], 5000);
  assert.ok(Buffer.concat(out.chunks).equals(FILE.subarray(0, 5000)));
  const all = await serve(null, cdn({ whole: true })).done;
  assert.equal(all.code, 200);
  assert.equal(all.headers['Content-Length'], 10000);
  assert.ok(Buffer.concat(all.chunks).equals(FILE));
});

test('a piece that breaks off is asked again from where it stopped', async () => {
  const server = cdn({ breakFirst: true });
  const out = await serve('bytes=2000-', server).done;
  assert.equal(out.ended, true);
  assert.ok(Buffer.concat(out.chunks).equals(FILE.subarray(2000)));
  assert.equal(server.asked[1], '3000-9999');
});

test('a player that hangs up while the server is still answering drops that request', async () => {
  const server = cdn({ hold: true });
  const out = serve('bytes=500-', server);
  await new Promise(r => setImmediate(r));
  out.res.emit('close');
  assert.equal(server.requests[0].destroyed, true);
  assert.equal(out.code, 0);
});

test('TV playback preserves Specials and rejects invalid seasons before contacting a server',async()=>{
  let reads=0;
  const play=season=>api.answer({kind:'play',id:'tv-13',season,ep:4},async(path,body)=>{
    reads++;
    assert.equal(body.season,0);
    return {};
  });
  await play(0);
  for(const n of [-1,1.5,10000])await assert.rejects(play(n),/Invalid season/);
  assert.equal(reads,1);
});

function captionResponse(path, replies) {
  return new Promise(resolve=>{
    const res=new PassThrough();
    res.writeHead=code=>{res.code=code;};
    const data=[];
    res.on('data',b=>data.push(b));
    res.on('end',()=>resolve({code:res.code,text:Buffer.concat(data).toString()}));
    relay.caption(path,res,(opts,callback)=>{
      assert.equal(opts.lookup.name,'publicLookup');
      assert.equal(opts.agent,false);
      const req=new PassThrough();
      process.nextTick(()=>{
        const reply=replies.shift();
        const response=Object.assign(new PassThrough(),{statusCode:reply.code,headers:reply.headers||{}});
        callback(response);
        if(!response.destroyed)response.end(reply.data);
      });
      return req;
    });
  });
}
test('subtitle relay accepts only known public tracks and caps bytes received',async()=>{
  assert.equal(relay.captionAddress('http://localhost/x'),null);
  const path=relay.captionAddress('https://video.example/track.vtt');
  assert.match(path,/^\/scarlet\/caption\/[a-f0-9]{36}$/);
  assert.equal((await captionResponse(path+'a',[])).code,404);
  assert.equal((await captionResponse(path,[{code:302,headers:{location:'https://127.0.0.1/example'}}])).code,502);
  assert.equal((await captionResponse(path,[{code:200,headers:{'content-length':'2097153'}}])).code,413);
  assert.equal((await captionResponse(path,[{code:200,data:Buffer.alloc(2097153)}])).code,413);
  assert.deepEqual(await captionResponse(path,[{code:302,headers:{location:'/other'}},{code:200,data:'WEBVTT'}]),{code:200,text:'WEBVTT'});
});
