'use strict';
/* Dynamic Default (owner, 2026-12-23): the look and the settings a new installation starts with (dynamic-default.json, the owner's own
   at that time), and the theme of that name. Three parts: `look` is what choosing the theme brings back, `settings` the rest of the
   launcher's, `tv` the TV's own settings. They go to the TV once, when nothing was ever stored here, through tv-settings.js: what each
   one was before is kept there, so "Undo all changes made here" takes them back. */
const fs = require('fs'), path = require('path');
module.exports = function firstLook({ base, log, file = path.join(__dirname, 'dynamic-default.json') }) {
  let all = { look: {}, settings: {}, tv: {} };
  try { all = Object.assign(all, JSON.parse(fs.readFileSync(file, 'utf8'))); } catch (err) { log('Dynamic Default unavailable:', err.message); }
  const due = path.join(base, 'tv-defaults-due');
  // A catalog's choices are one object each: only those of the look change, the rest stays the viewer's.
  const over = (now, look) => {
    const out = { ...look };
    for (const k of ['scarletTvPrefs', 'scarletAnimePrefs']) if (look[k]) out[k] = { ...now[k], ...look[k] };
    return out;
  };
  return {
    look: now => over(now || {}, all.look),
    /** The settings of a TV on which nothing was ever stored. */
    first() {
      try { fs.writeFileSync(due, ''); } catch (err) { log('TV settings of the Dynamic Default:', err.message); }
      const dock = path.join(base, 'dock.json');
      try { if (all.dock && !fs.existsSync(dock)) fs.writeFileSync(dock, JSON.stringify(all.dock)); } catch (err) { log('Dock of the Dynamic Default:', err.message); }
      return { ...all.settings, ...over(all.settings, all.look) };
    },
    /** Whether the TV still waits for its settings. */
    waiting: () => fs.existsSync(due),
    /** Gives the TV its settings, one after the other, once. What this TV does not have or refuses stays as it is. */
    async tv(write) {
      if (!fs.existsSync(due)) return 0;
      let done = 0;
      for (const [id, value] of Object.entries(all.tv)) {
        try { await write(id, value); done++; } catch (err) { log('TV setting', id, 'not set:', err.message); }
      }
      // A TV that answered nothing gets them at the next start.
      if (done) try { fs.unlinkSync(due); } catch (_) { /* tried again at the next start: every value is there already */ }
      log('TV settings of the Dynamic Default:', done, 'of', Object.keys(all.tv).length);
      return done;
    }
  };
};
