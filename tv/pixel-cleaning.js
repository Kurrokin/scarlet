'use strict';

const REFRESHER = 'luna://com.webos.service.oledepl/';
const START = /^(?:pnwashStart|compensationStart|commerPnwashStart)$/i;
const FINISH = /^(?:pnwashDoneOff|pnwashDoneOn|compensationEnd|commerOffRSDone)$/i;

module.exports = function createPixelCleaning({ base, luna, log, now = Date.now, panelDir = '/mnt/lg/cmn_data/pnwash' }) {
  const fs = require('node:fs'), path = require('node:path');
  const file = path.join(base, 'pixel-cleaning.json');
  const completedCounters = ['completedOffRsCount', 'completedJbCount'];
  let history = {}, inFlight = null, lastReason = '';
  try {
    const saved = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (saved && typeof saved === 'object') history = saved;
  } catch (_) {}

  function timestamp(value) {
    return Number.isFinite(value) && value > 0 && value <= now() + 60000 ? value : 0;
  }
  function record(field) {
    history[field] = now();
    try {
      fs.writeFileSync(file + '.tmp', JSON.stringify(history), { mode: 0o600 });
      fs.renameSync(file + '.tmp', file);
    } catch (error) { log('Pixel Cleaning history:', error.message); }
  }
  function status() {
    let finishedAt = timestamp(history.finishedAt);
    for (const name of completedCounters) {
      const source = path.join(panelDir, name);
      try {
        if (Number(fs.readFileSync(source, 'utf8').trim()) > 0)
          finishedAt = Math.max(finishedAt, timestamp(fs.statSync(source).mtimeMs));
      } catch (_) {}
    }
    return { activatedAt: Math.max(timestamp(history.requestedAt), timestamp(history.startedAt)) || null,
      finishedAt: finishedAt || null };
  }
  function observe(reply) {
    const reason = reply?.PowerOffReason || reply?.powerOffReason || reply?.reason;
    if (typeof reason !== 'string' || reason === lastReason) return;
    if (START.test(reason)) record('startedAt');
    else if (FINISH.test(reason)) record('finishedAt');
    else return;
    lastReason = reason;
  }
  function start() {
    if (inFlight) return inFlight;
    inFlight = luna(REFRESHER + 'setPixelRefresherMode', { mode: 'start_now' }, 5000).then(reply => {
      if (reply?.returnValue === true) record('requestedAt');
      return { ok: reply?.returnValue === true, ...status() };
    }).finally(() => { inFlight = null; });
    return inFlight;
  }
  return { status, observe, start };
};
