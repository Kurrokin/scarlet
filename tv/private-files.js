'use strict';
/* LG's developer mode opens everything under /media/developer to every app at each boot (/etc/init/devmode.conf: chmod -R 777), this
   folder too: the Plex sign-in could be read, and the service's own files, which run as root, could be changed by any app. LG's
   script stays as it is. The service takes the right to write from others again in its own folder, and what is private from view.
   Links are never followed. Scarlet's panel, which does not run as root, only reads its programs. */
const fs = require('node:fs'), path = require('node:path');
const FILES = /^(?:plex\.json|tmdb\.key|github-report-token|app-local-key|settings.*\.json|tv-settings.*\.json|state\.json|watched-library\.json|lan-peers\.json|scarlet-(?:titles|list-|shelves-).*\.json)(?:\.bak|\.tmp)?$/;
const FOLDERS = /^(?:backups|reports|logs|rollback-.*|\.verify.*)$/;
const PICTURES = new Set(['plex-cache', 'wallpaper']);
module.exports = function privateFiles({ base, log }) {
  let busy = null;
  async function walk(dir, top, all) {
    let changed = 0;
    for (const entry of await fs.promises.readdir(dir, { withFileTypes: true })) {
      const file = path.join(dir, entry.name), folder = entry.isDirectory();
      if (!folder && !entry.isFile()) continue;
      let handle = null;
      try {
        handle = await fs.promises.open(file, fs.constants.O_RDONLY | (fs.constants.O_NOFOLLOW || 0));
        const mode = (await handle.stat()).mode & 0o777;
        const hidden = top && (folder ? FOLDERS : FILES).test(entry.name);
        const next = mode & (hidden ? 0o700 : 0o755);
        if (next !== mode) { await handle.chmod(next); changed++; }
      } catch (err) { if (!['ENOENT', 'ELOOP', 'EACCES'].includes(err.code)) throw err; }
      finally { await handle?.close(); }
      // Thousands of pictures, at the busiest moment of a start: they have time.
      if (folder && (all || !top || !PICTURES.has(entry.name))) changed += await walk(file, false, all);
    }
    return changed;
  }
  function close(all = true) {
    return busy ||= (async () => {
      try {
        const mode = (await fs.promises.lstat(base)).mode & 0o777;
        if (mode & 0o022) await fs.promises.chmod(base, mode & 0o755);
        const changed = await walk(base, true, all);
        if (changed) log('own files closed to other apps:', changed);
        return changed;
      } catch (err) { log('own files:', err.message); return 0; }
      finally { busy = null; }
    })();
  }
  // LG's script may run after this service: twice more in the first minutes after a boot.
  close.start = uptime => {
    close(false);
    for (const s of uptime < 600 ? [60, 300] : [60]) setTimeout(close, s * 1000).unref();
  };
  return close;
};
