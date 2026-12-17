'use strict';
const assert = require('node:assert/strict');
const test = require('node:test');
const createPlex = require('../tv/plex');

function fixture({ relay = false, englishFirst = true, subtitles = false, text = false, dolbyVision = false } = {}) {
  const requests = [];
  const english = { id: 2, streamType: 2, languageCode: 'eng', label: 'English' };
  const japanese = { id: 3, streamType: 2, languageCode: 'jpn', label: 'Japanese' };
  const first = englishFirst ? english : japanese;
  first.selected = true;
  const streams = [first, englishFirst ? japanese : english,
    { id: 4, streamType: 3, displayTitle: 'English SDH', selected: subtitles,
      codec: text ? 'srt' : 'pgs', key: text ? '/library/streams/4' : undefined }];
  if (dolbyVision) streams.push({ id: 1, streamType: 1, DOVIPresent: true, DOVIProfile: 8, codec: 'hevc' });
  const plex = createPlex({
    fs: { readFileSync: () => JSON.stringify({
      clientId: 'test', token: 'test', server: { id: 'test-server', uri: 'https://plex.example', token: 'test', local: !relay, relay }
    }) },
    fetch: async (url, options) => {
      const parsed = new URL(url);
      if (options.method === 'PUT') requests.push(parsed);
      else if (parsed.pathname === '/library/streams/4.srt') {
        return new Response('1\n00:00:01,000 --> 00:00:02,000\nHello');
      }
      else {
        assert.equal(parsed.pathname, '/library/metadata/10');
        return new Response(JSON.stringify({ MediaContainer: { Metadata: [{
          ratingKey: '10', title: 'Example', duration: 600000, viewOffset: 33000,
          Media: [{ container: dolbyVision ? 'mkv' : 'mp4', videoCodec: dolbyVision ? 'hevc' : 'h264', audioCodec: 'aac', Part: [{
            id: 25, key: '/library/parts/25/file.mp4', Stream: streams
          }] }]
        }] } }));
      }
      return new Response(null, { status: 204 });
    },
    log: () => {}
  });
  return { requests, play: options => plex.handle('play', { key: '10' }, options),
    subtitle: id => plex.handle('subtitle', { key: '10' }, { id }) };
}

test('Original uses the file and keeps Plex resume position', async () => {
  const p = fixture();
  const [status, play] = await p.play();
  assert.equal(status, 200);
  assert.equal(play.offset, 33);
  assert.equal(play.settings.audioId, '2');
  assert.equal(new URL(play.direct).pathname, '/library/parts/25/file.mp4');
  assert.equal(new URL(play.hls).searchParams.has('maxVideoBitrate'), false);
  assert.equal(p.requests.length, 0);
});

test('prefers English on a secondary track and keeps an explicit audio choice', async () => {
  const p = fixture({ englishFirst: false });
  const [, selected] = await p.play();
  assert.equal(selected.direct, null);
  assert.equal(selected.settings.audioId, '2');
  assert.equal(p.requests[0].searchParams.get('audioStreamID'), '2');
  assert.equal(new URL(selected.hls).searchParams.get('directStream'), '1');
  const [, manual] = await p.play({ audioId: '3' });
  assert.equal(manual.settings.audioId, '3');
});

test('passes track, subtitle size and quality choices to Plex', async () => {
  const p = fixture();
  const [status, play] = await p.play({ audioId: '3', subtitleId: '4', subtitleSize: 150, quality: '480p' });
  assert.equal(status, 200);
  assert.equal(p.requests[0].searchParams.get('audioStreamID'), '3');
  assert.equal(p.requests[0].searchParams.get('subtitleStreamID'), '4');
  assert.equal(play.direct, null);
  const params = new URL(play.hls).searchParams;
  assert.equal(params.get('subtitleSize'), '150');
  assert.equal(params.get('subtitles'), 'burn');
  assert.equal(params.get('videoResolution'), '720x480');
});

test('turns off a selected subtitle and rejects tracks from outside the file', async () => {
  const p = fixture({ subtitles: true });
  const [, play] = await p.play({ subtitleId: '0' });
  assert.equal(p.requests[0].searchParams.get('subtitleStreamID'), '0');
  assert.equal(new URL(play.hls).searchParams.get('subtitles'), 'none');
  assert.equal((await p.play({ audioId: '999' }))[0], 400);
  assert.equal(p.requests.length, 1);
});

test('text subtitles and small sizes keep Original playback without burning', async () => {
  const p = fixture({ text: true });
  const [status, play] = await p.play({ subtitleId: '4', subtitleSize: 25 });
  assert.equal(status, 200);
  assert.ok(play.direct);
  assert.equal(play.settings.subtitleSize, 25);
  assert.equal(play.subtitles[0].text, true);
  assert.equal(new URL(play.hls).searchParams.get('subtitleStreamID'), '0');
  assert.equal(p.requests.length, 0);
  assert.match((await p.subtitle('4'))[1].text, /Hello/);
  assert.equal((await p.subtitle('999'))[0], 404);
});

test('Plex Relay offers lower-bandwidth modes', async () => {
  const [, play] = await fixture({ relay: true }).play({ quality: 'original' });
  assert.deepEqual(play.qualities.map(item => item.id), ['720p', '480p']);
  assert.equal(play.settings.quality, '720p');
  assert.equal(play.direct, null);
  assert.equal(new URL(play.hls).searchParams.get('maxVideoBitrate'), '2000');
});

test('Dolby Vision at original quality uses the authorized native link before switching tracks', async () => {
  const p = fixture({ dolbyVision: true, englishFirst: false });
  const [status, play] = await p.play({ preferNativeDolbyVision: true, quality: 'original' });
  assert.equal(status, 200);
  assert.deepEqual(play, {
    native: { plex: { server: 'test-server', ratingKey: '10', action: 'play' } },
    dolbyVision: { profile: 8 }
  });
  assert.equal(p.requests.length, 0);
  const [, converted] = await p.play({ preferNativeDolbyVision: true, quality: '480p' });
  assert.equal(converted.native, undefined);
  assert.equal(converted.dolbyVision.profile, 8);
  assert.equal(converted.direct, null);
});

test('Torrent poster pagination groups episodes before slicing and preserves episode order', async () => {
  const entries = [
    { ratingKey: '12', type: 'episode', title: 'Second', grandparentTitle: 'Example', parentIndex: 1, index: 2 },
    { ratingKey: '20', type: 'movie', title: 'Separate movie' },
    { ratingKey: '11', type: 'episode', title: 'First', grandparentTitle: 'Example', parentIndex: 1, index: 1 }
  ];
  const plex = createPlex({
    fs: { readFileSync: () => JSON.stringify({ clientId: 'test', token: 'test', server: { uri: 'https://plex.example', token: 'test' } }) },
    fetch: async (url) => {
      const path = new URL(url).pathname;
      assert.ok(path === '/library/sections' || path === '/library/sections/1/all');
      return Response.json({ MediaContainer: path === '/library/sections'
        ? { Directory: [{ key: '1', title: 'Torrent', type: 'movie' }] } : { Metadata: entries } });
    },
    log: () => {}
  });
  const [status, first] = await plex.handle('items', { section: '1', size: '1' });
  assert.equal(status, 200);
  assert.equal(first.total, 2);
  assert.equal(first.items[0].title, 'Example');
  const [, second] = await plex.handle('items', { section: '1', start: '1', size: '1' });
  assert.equal(second.items[0].title, 'Separate movie');
  const [, group] = await plex.handle('episodes', { section: '1', group: first.items[0].key });
  assert.deepEqual(group.items.map(item => item.key), ['11', '12']);
});
