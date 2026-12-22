'use strict';

// Empty foreground media replies occur during YouTube playback on the C4.
// Require both media queries to succeed before allowing Aurora's idle screen.
const inactive = /^(pause[ds]?|stopp?(?:ed)?|idle|ended|endOfStream|suspended|closed|unloaded|ready)$/i;
const active = /^(play(?:ing)?|buffering|seeking|loading|preroll)$/i;
function playbackState(item) {
  return String(item.playState || item.playbackState || item.mediaState || item.pipelineState || item.state || '')
    .replace(/^playstate_/i, '');
}
function pipelineId(item) { return String(item.mediaId || item.id || ''); }
/* The pipelines as a list. The C4 answers a bare array; a wrapped {pipelines: [...]} is unwrapped; and a successful reply
   that says there is none ({"returnValue": true, "data": "pipeline empty"}, webOS OSE, and a TV with nothing decoding)
   is an empty list (2.5.3: before, that reply read as "busy" and no screensaver could start). null when the read failed. */
function pipelineList(pipelines) {
  if (Array.isArray(pipelines)) return pipelines;
  if (pipelines && pipelines.returnValue === true && Array.isArray(pipelines.pipelines)) return pipelines.pipelines;
  if (pipelines && pipelines.returnValue === true && /pipeline empty/i.test(String(pipelines.data || ''))) return [];
  return null;
}

function isInput(id) {
  return /^com\.webos\.app\.(?:(?:ad|fooddelivery|nais|overlaycontainer)?hdmi|externalinput|tvpassthrough|livetv|camera)/i.test(id);
}

function hasForegroundState(media, pipelines, foreground) {
  return !!media?.foregroundAppInfo?.some(item => item &&
    (typeof item.playing === 'boolean' || inactive.test(playbackState(item)) || active.test(playbackState(item)))) ||
    (pipelineList(pipelines) || []).some(item => item?.currentAppId === foreground &&
      (typeof item.playing === 'boolean' || inactive.test(playbackState(item)) || active.test(playbackState(item))));
}

function mediaIdle(media, pipelines, foreground) {
  if (isInput(foreground || '')) return false;
  pipelines = pipelineList(pipelines);
  if (!media || media.returnValue !== true || !Array.isArray(media.foregroundAppInfo) || !Array.isArray(pipelines)) return false;
  const idleMedia = new Set();
  if (media.foregroundAppInfo.some(function (item) {
    if (!item) return true;
    const state = playbackState(item);
    if (item.playing === true || active.test(state)) return true;
    if (item.playing === false || inactive.test(state)) {
      if (pipelineId(item)) idleMedia.add(pipelineId(item));
      return false;
    }
    const id = pipelineId(item);
    // Netflix can keep reporting "starting" after a media attempt stops.
    // A matching pipeline with an explicit idle state resolves that ambiguity.
    if (id && pipelines.some(p => p && pipelineId(p) === id && inactive.test(playbackState(p)))) return false;
    return !!(state || id);
  })) return false;
  return pipelines.every(function (item) {
    if (!item) return false;
    const state = playbackState(item);
    if (item.playing === true || active.test(state)) return false;
    if (item.playing === false || inactive.test(state) || idleMedia.has(pipelineId(item))) return true;
    if (!Array.isArray(item.resource)) return false;
    if (!item.resource.length) return true;
    // Applications such as Netflix can keep a prepared pipeline while browsing.
    // Explicitly inactive or unrelated background pipelines do not mean playback.
    if (foreground && item.currentAppId && item.currentAppId !== foreground &&
        item.is_foreground === false && item.is_focus === false) return true;
    // An HDMI receiver can keep its resources behind the foreground app.
    return item.type === 'tv' && item.is_foreground === false && item.is_focus === false &&
      /^com\.webos\.app\.hdmi[1-4]$/.test(item.currentAppId) && item.resource.some(function (r) {
        return r && r.resource === 'HDMI_INPUT';
      });
  });
}

// Recheck the foreground after the media requests, which can outlive an app switch or a remote press.
async function readyToStart(expected, readForeground, readMedia, stillIdle, requireForegroundState = false, confirmEmpty, refused) {
  if (!expected || !stillIdle() || await readForeground() !== expected || !stillIdle()) return false;
  const [power, foregroundMedia, pipelines] = await readMedia();
  if (!power || power.returnValue !== true || power.state !== 'Active' || !mediaIdle(foregroundMedia, pipelines, expected)) return false;
  if (requireForegroundState && !hasForegroundState(foregroundMedia, pipelines, expected) &&
      !confirmEmpty?.(foregroundMedia, pipelines, expected)) {
    refused?.('no media state yet', foregroundMedia, pipelines);
    return false;
  }
  return stillIdle() && await readForeground() === expected && stillIdle();
}

// Browsing apps often report no foreground media at all. Confirm an empty, successful
// media snapshot twice instead of requiring a paused track that may never exist.
function emptyConfirmation(clock = () => performance.now()) {
  let previous = null;
  return (media, pipelines, foreground, revision) => {
    const list = pipelineList(pipelines);
    if (!mediaIdle(media, pipelines, foreground) || media.foregroundAppInfo.length ||
        !Array.isArray(list) || list.some(item => item.currentAppId === foreground)) {
      previous = null; return false;
    }
    const now = clock();
    if (!previous || previous.foreground !== foreground || previous.revision !== revision) {
      previous = { foreground, revision, at: now }; return false;
    }
    return now - previous.at >= 2000;
  };
}

/* Paused media in the app in front (2.5.2): the TV's own media report names the app and says "paused" (or playing:
   false), and nothing anywhere says playing. Used for the shorter screensaver delay after a pause (aurorad
   pausedIdleSeconds, 15 s). The pipelines are not asked: a paused player keeps its decoders, which made mediaIdle() see
   playback, so a paused title (the PC player, an app, the TV submenu's player) never got the screensaver. */
const paused = /^pause[ds]?$/i;
function mediaPaused(media, foreground) {
  if (!foreground || isInput(foreground) || !media || media.returnValue !== true || !Array.isArray(media.foregroundAppInfo)) return false;
  const list = media.foregroundAppInfo.filter(Boolean);
  if (list.some(item => item.playing === true || active.test(playbackState(item)))) return false;
  return list.some(item => (!item.appId || item.appId === foreground) &&
    (paused.test(playbackState(item)) || (item.playing === false && !playbackState(item))));
}
function mediaActive(media) {
  return !!media && media.returnValue === true && Array.isArray(media.foregroundAppInfo) &&
    media.foregroundAppInfo.some(item => item && (item.playing === true || active.test(playbackState(item))));
}

/* YouTube can leave a preview "loaded" that never starts (C4, 2026-12-22: 10 s and longer in its menus, its decoders held), and
   no screensaver came. The same loaded media 8 s later is not playing. A preview or video that plays says "playing" and keeps
   the screensaver away until it ends (the owner's rule). */
function loadedConfirmation(clock = () => performance.now()) {
  let seen = null;
  return (media, foreground) => {
    const list = media?.returnValue === true && Array.isArray(media.foregroundAppInfo) ? media.foregroundAppInfo.filter(Boolean) : [];
    const item = list.length === 1 && /^youtube\./.test(foreground || '') ? list[0] : null;
    if (!item || item.appId !== foreground || item.playing === true || !/^loaded$/i.test(playbackState(item))) { seen = null; return false; }
    const id = foreground + ' ' + pipelineId(item), now = clock();
    if (!seen || seen.id !== id) { seen = { id, at: now }; return false; }
    return now - seen.at >= 8000;
  };
}

module.exports = mediaIdle;
module.exports.loadedConfirmation = loadedConfirmation;
module.exports.mediaPaused = mediaPaused;
module.exports.mediaActive = mediaActive;
module.exports.isInput = isInput;
module.exports.pipelineList = pipelineList;
module.exports.readyToStart = readyToStart;
module.exports.emptyConfirmation = emptyConfirmation;
