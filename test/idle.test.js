'use strict';
const assert = require('assert');
const { test } = require('node:test');
const mediaIdle = require('../tv/idle');

const empty = { returnValue: true, foregroundAppInfo: [] };
assert.strictEqual(mediaIdle(empty, []), true);
assert.strictEqual(mediaIdle({ returnValue: true, foregroundAppInfo: [{ playing: true }] }, []), false);
assert.strictEqual(mediaIdle({ returnValue: true, foregroundAppInfo: [{ playState: 'playing' }] }, []), false);
assert.strictEqual(mediaIdle({ returnValue: true, foregroundAppInfo: [{ playState: 'buffering' }] }, []), false);
// The C4 can report no foreground media while a decoder pipeline holds resources.
assert.strictEqual(mediaIdle(empty, [{ type: 'media', resource: [{ resource: 'VDEC', index: 0 }] }]), false);
assert.strictEqual(mediaIdle(empty, [{ type: 'tv', resource: [{ resource: 'HDMI_INPUT', index: 2 }] }]), false);
const backgroundHdmi = { type: 'tv', is_foreground: false, is_focus: false, currentAppId: 'com.webos.app.hdmi3',
  resource: [{ resource: 'HDMI_INPUT', index: 2 }, { resource: 'VHDMIRX', index: 0 }] };
assert.strictEqual(mediaIdle(empty, [backgroundHdmi]), true);
assert.strictEqual(mediaIdle(empty, [Object.assign({}, backgroundHdmi, { is_foreground: true })]), false);
assert.strictEqual(mediaIdle(empty, [Object.assign({}, backgroundHdmi, { is_focus: true })]), false);
assert.strictEqual(mediaIdle(empty, [backgroundHdmi, { type: 'media', resource: [{ resource: 'VDEC' }] }]), false);
assert.strictEqual(mediaIdle(empty, [{ type: 'vtclient', resource: [] }]), true);
assert.strictEqual(mediaIdle({ returnValue: false }, []), false);
assert.strictEqual(mediaIdle(empty, { returnValue: false, errorText: 'timeout' }), false);
assert.strictEqual(mediaIdle(empty, [{ id: 'unknown-pipeline' }]), false);
assert.strictEqual(mediaIdle({ returnValue: true }, []), false);
const netflix = { id: 'netflix-player', currentAppId: 'netflix', type: 'netflix', resource: [{ resource: 'VDEC' }] };
assert.strictEqual(mediaIdle(empty, [Object.assign({}, netflix, { playbackState: 'paused' })], 'netflix'), true);
assert.strictEqual(mediaIdle(empty, [Object.assign({}, netflix, { playbackState: 'playing' })], 'netflix'), false);
assert.strictEqual(mediaIdle(empty, [netflix], 'netflix'), false);
assert.strictEqual(mediaIdle({ returnValue: true, foregroundAppInfo: [{ playing: false, mediaId: netflix.id }] },
  [netflix], 'netflix'), true);
const netflixStarting = { returnValue: true, foregroundAppInfo: [{ playState: 'starting', mediaId: netflix.id }] };
assert.strictEqual(mediaIdle(netflixStarting, [Object.assign({}, netflix, { mediaState: 'pause' })], 'netflix'), true);
assert.strictEqual(mediaIdle(netflixStarting, [Object.assign({}, netflix, { mediaState: 'play' })], 'netflix'), false);
console.log('21 idle media safety checks passed');

test('only explicit inactive or empty playback data allows the saver', () => {
  assert.equal(mediaIdle(empty, { returnValue: true, pipelines: [{ state: 'stopped' }] }, 'netflix'), true);
  assert.equal(mediaIdle(empty, [{ resource: [], state: 'buffering' }], 'netflix'), false);
  assert.equal(mediaIdle(empty, [], 'com.webos.app.livetv'), false);
  assert.equal(mediaIdle(empty, [], 'com.webos.app.hdmi3'), false);
  for (const prefix of ['ad', 'fooddelivery', 'nais', 'overlaycontainer'])
    assert.equal(mediaIdle(empty, [], 'com.webos.app.' + prefix + 'hdmi3'), false);
});

test('the idle check requires the same foreground and activity before and after slow media probes', async () => {
  const activePower = { returnValue: true, state: 'Active' };
  const media = () => [activePower, empty, []];
  assert.equal(await mediaIdle.readyToStart('netflix', () => 'netflix', media, () => true), true);
  assert.equal(await mediaIdle.readyToStart('netflix', () => 'netflix', media, () => true, true), false);
  assert.equal(await mediaIdle.readyToStart('netflix', () => 'netflix',
    () => [activePower, empty, [{ playbackState: 'paused', currentAppId: 'netflix' }]], () => true, true), true);
  assert.equal(await mediaIdle.readyToStart('netflix', () => 'netflix',
    () => [activePower, empty, [{ playbackState: 'paused', currentAppId: 'youtube' }]], () => true, true), false);
  let front = 'netflix';
  assert.equal(await mediaIdle.readyToStart('netflix', () => front, () => {
    front = 'com.webos.app.hdmi3';
    return media();
  }, () => true), false);
  let idle = true;
  assert.equal(await mediaIdle.readyToStart('netflix', () => 'netflix', () => {
    idle = false;
    return media();
  }, () => idle), false);
});

test('idle application browsing needs two empty snapshots and resets on foreground or activity changes', () => {
  let now = 0;
  const confirm = mediaIdle.emptyConfirmation(() => now);
  assert.equal(confirm(empty, [], 'com.aurora.pcplayer', 1), false);
  now = 2500;
  assert.equal(confirm(empty, [], 'com.aurora.pcplayer', 1), true);
  assert.equal(confirm(empty, [], 'netflix', 1), false);
  now = 5000;
  assert.equal(confirm(empty, [], 'netflix', 2), false);
  now = 7500;
  assert.equal(confirm(empty, [{ resource: [{ resource: 'VDEC' }] }], 'netflix', 2), false);
  assert.equal(confirm(empty, [], 'netflix', 2), false);
  now = 10000;
  assert.equal(confirm(empty, [], 'netflix', 2), true);
});

test('a paused title in the app in front gets the shorter screensaver delay; playback anywhere does not', () => {
  const { mediaPaused, mediaActive } = mediaIdle;
  const report = items => ({ returnValue: true, foregroundAppInfo: items });
  assert.strictEqual(mediaPaused(report([{ appId: 'youtube.leanback.v4', playState: 'paused', mediaId: 'a' }]), 'youtube.leanback.v4'), true);
  assert.strictEqual(mediaPaused(report([{ appId: 'com.aurora.pcplayer', playState: 'playstate_paused' }]), 'com.aurora.pcplayer'), true);
  assert.strictEqual(mediaPaused(report([{ appId: 'com.aurora.launcher', playing: false }]), 'com.aurora.launcher'), true);
  // another app's paused media, playback anywhere, an ended title, no media, an input or a failed reply: no
  assert.strictEqual(mediaPaused(report([{ appId: 'netflix', playState: 'paused' }]), 'youtube.leanback.v4'), false);
  assert.strictEqual(mediaPaused(report([{ appId: 'youtube.leanback.v4', playState: 'paused' },
    { appId: 'youtube.leanback.v4', playState: 'playing' }]), 'youtube.leanback.v4'), false);
  assert.strictEqual(mediaPaused(report([{ appId: 'youtube.leanback.v4', playState: 'ended' }]), 'youtube.leanback.v4'), false);
  assert.strictEqual(mediaPaused(report([]), 'youtube.leanback.v4'), false);
  assert.strictEqual(mediaPaused(report([{ appId: 'com.webos.app.hdmi3', playState: 'paused' }]), 'com.webos.app.hdmi3'), false);
  assert.strictEqual(mediaPaused({ returnValue: false }, 'youtube.leanback.v4'), false);
  assert.strictEqual(mediaActive(report([{ appId: 'netflix', playState: 'buffering' }])), true);
  assert.strictEqual(mediaActive(report([{ appId: 'netflix', playState: 'paused' }])), false);
});

test('a reply that says no pipeline exists is an empty list, a failed reply is not', () => {
  const empty = { returnValue: true, foregroundAppInfo: [] };
  assert.deepStrictEqual(mediaIdle.pipelineList({ returnValue: true, data: 'pipeline empty' }), []);
  assert.strictEqual(mediaIdle(empty, { returnValue: true, data: 'pipeline empty' }, 'com.apple.appletv'), true);
  assert.strictEqual(mediaIdle.pipelineList({ returnValue: false, errorText: 'timeout' }), null);
});

test('a YouTube preview that stays loaded without playing does not keep the screensaver away; a playing one does', () => {
  let now = 0;
  const check = mediaIdle.loadedConfirmation(() => now), yt = 'youtube.leanback.v4';
  const say = (playState, mediaId = 'a', appId = yt) => ({ returnValue: true, foregroundAppInfo: [{ appId, playState, mediaId }] });
  assert.equal(check(say('loaded'), yt), false);
  now = 4000; assert.equal(check(say('loaded'), yt), false);
  now = 8000; assert.equal(check(say('loaded'), yt), true);
  assert.equal(check(say('playing'), yt), false);                 // it started after all: the wait begins again
  now = 9000; assert.equal(check(say('loaded'), yt), false);
  now = 16000; assert.equal(check(say('loaded', 'b'), yt), false); // the next preview
  now = 24000; assert.equal(check(say('loaded', 'b'), yt), true);
  for (const app of ['netflix', 'com.webos.app.hdmi3']) {
    check(say('loaded', 'c', app), app); now += 9000;
    assert.equal(check(say('loaded', 'c', app), app), false);
  }
  assert.equal(check(null, yt), false);
  assert.equal(mediaIdle.mediaActive(say('playing')), true);
});
