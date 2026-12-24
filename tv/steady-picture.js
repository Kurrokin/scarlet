'use strict';
/* No flash between a game input and Home (owner, 2026-12-23). When an input in game mode (ALLM) closes, the TV shows what comes next as
   "default input, game signal" for some 0.2 s before it notices that the game signal is gone. That moment has a picture mode of its own,
   Game by LG's default, so Home came up in Game Optimizer's brightness and fell back to its own. Its values belong to the input and
   the mode, not to the signal: with Home's mode there too nothing is left to see. Measured on the C4: before, Game (backlight 60)
   for 170 ms, then Cinema (45); after, Cinema at once.
   Only that one stored mode changes, never an input's. Home's mode is read again each time it comes after an input. */
const GET = 'luna://com.webos.settingsservice/getSystemSettings', SET = 'luna://com.webos.settingsservice/setSystemSettings';
const HOME = { input: 'default', dynamicRange: 'sdr' }, MOMENT = { input: 'default', dynamicRange: 'sdrALLM' };
module.exports = function steadyPicture({ luna, log, first = () => {} }) {
  let busy = false;
  const mode = async dimension => {
    const r = await luna(GET, { category: 'picture', keys: ['pictureMode'], dimension }, 4000);
    return r.returnValue !== false && typeof r.settings?.pictureMode === 'string' ? r.settings.pictureMode : '';
  };
  /* "Undo all changes made here": the moment has its own picture mode again, and keeps it. */
  keep.restore = async was => {
    const r = await luna(SET, { category: 'picture', dimension: MOMENT, settings: { pictureMode: was } }, 4000);
    log('picture between a game input and Home: back to', was, r.returnValue === false ? 'refused' : '');
    return r.returnValue !== false;
  };
  return keep;
  async function keep() {
    if (busy) return false;
    busy = true;
    try {
      const [home, moment] = [await mode(HOME), await mode(MOMENT)];
      if (!home || !moment || home === moment) return false;
      first(moment);                       // what it was before is kept (RULES 8)
      const r = await luna(SET, { category: 'picture', dimension: MOMENT, settings: { pictureMode: home } }, 4000);
      log('picture between a game input and Home:', moment, '->', home, r.returnValue === false ? 'refused' : '');
      return r.returnValue !== false;
    } catch (err) { log('picture between inputs:', err.message); return false; }
    finally { busy = false; }
  }
};
