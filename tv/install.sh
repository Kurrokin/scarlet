#!/bin/sh
# Runs ON THE TV (as root). Called by deploy.ps1.
set -e
SRC=${AURORA_INSTALL_SOURCE:-/tmp/aurora-dl}
case "$SRC" in /tmp/aurora-dl|/media/developer/aurora/update-stage.*) ;; *) exit 1 ;; esac
BASE=/media/developer/aurora
mkdir -p "$BASE" /var/lib/webosbrew/init.d
INDEPENDENT=0 SKIPPED=
if [ "${AURORA_BLOCK_STOCK_HOME:-0}" = 1 ] || [ -f "$BASE/home-independent" ]; then INDEPENDENT=1; fi

foreground_app() {
  node -e '
    require("child_process").execFile("luna-send",
      ["-n", "1", "-w", "3000", "luna://com.webos.applicationManager/getForegroundAppInfo", "{}"],
      { timeout: 5000 }, function (err, stdout) {
        if (err) return;
        try {
          const reply = JSON.parse(stdout);
          if (reply.returnValue && /^[\w.-]+$/.test(reply.appId || "")) process.stdout.write(reply.appId);
        } catch (_) {}
      });
  '
}

close_background_aurora() {
  FRONT=$(foreground_app)
  if [ -n "$FRONT" ] && [ "$FRONT" != "$1" ]; then
    luna-send -n 1 -w 3000 luna://com.palm.webappmanager/killApp "{\"appId\":\"$1\"}" >/dev/null 2>&1 </dev/null || true
  fi
}

BEFORE=$(foreground_app)
# A background-only update must never close or reopen a visible app.
background_guard() {
  [ "$AURORA_BACKGROUND_ONLY" = 1 ] || return 0
  case "$1" in
    ''|com.aurora.*|com.webos.app.home) echo "Visible app needs to stay open. Update deferred."; exit 1 ;;
  esac
}
background_guard "$BEFORE"
SELF_UPDATE=${AURORA_SELF_UPDATE:-0}
# Aurora on screen (the owner, 2026-12-12: "deploy even if screen is on aurora"): the deploy goes ahead; Aurora's pages
# are replaced and Aurora is opened again at the end (REOPEN_AURORA). Other apps and inputs are still left in place.
REOPEN_AURORA=0
case "$BEFORE" in
  com.aurora.launcher|com.webos.app.home)
    echo "Aurora is on screen: it reloads after the update."
    REOPEN_AURORA=1 ;;
  com.aurora.cc) echo "Aurora's panel or screensaver is on screen: it closes for the update, what is below it stays." ;;
  ''|com.webos.app.livetv|com.beb.plxnative|airplay|miracast|com.webos.app.miracast)
    [ "$SELF_UPDATE" = 1 ] || {
    echo "Aurora deployment is waiting for a confirmed foreground it can leave in place."
    exit 1; } ;;
esac

if [ "$INDEPENDENT" = 1 ] && [ ! -f "$BASE/home-independent" ]; then
  echo "Stock Home can be detached in the background."
fi
node --check "$SRC/tv/aurorad.js" || { echo "aurorad.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/media.js" || { echo "media.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/privacy.js" || { echo "privacy.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/services.js" || { echo "services.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/connectivity.js" || exit 1
node --check "$SRC/tv/ssh.js" || exit 1
node --check "$SRC/tv/picture-presets.js" || exit 1
node --check "$SRC/tv/updater.js" || exit 1
node --check "$SRC/tv/updater-worker.js" || exit 1
sh -n "$SRC/tv/apply-update.sh" || exit 1
node --check "$SRC/tv/pixel-cleaning.js" || exit 1
node --check "$SRC/tv/plex.js" || { echo "plex.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/plex-route.js" || exit 1
node --check "$SRC/tv/home.js" || { echo "home.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/first-app.js" || { echo "first-app.js has a syntax error - nothing changed"; exit 1; }
for file in scarlet.js scarlet-panel.js catalog-worker.js catalog-list.js catalog-tv.js catalog-tv-api.js catalog-anime.js tvplayer-guard.js anime-wheel.js tvplayer-page.js stream-relay.js youtube.js youtube-page.js; do node --check "$SRC/tv/$file" || exit 1; done
node --check "$SRC/tv/broadcast.js" || exit 1
node --check "$SRC/tv/idle.js" || { echo "idle.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/wallpapers.js" || { echo "wallpapers.js has a syntax error - nothing changed"; exit 1; }
node --check "$SRC/tv/tv-settings.js" && node --check "$SRC/tv/bluetooth.js" && node --check "$SRC/tv/steady-picture.js" && node --check "$SRC/tv/first-look.js" && node --check "$SRC/tv/private-files.js" || exit 1
node --check "$SRC/tv/remote.js" || exit 1
node --check "$SRC/tv/report.js" || exit 1
cp "$SRC/tv/aurorad.js" "$SRC/tv/media.js" "$SRC/tv/tvctl.sh" "$SRC/tv/hosts-block.txt" "$SRC/tv/plex.js" "$SRC/tv/plex-route.js" "$SRC/tv/home.js" "$SRC/tv/first-app.js" "$BASE/"
cp "$SRC/tv/scarlet.js" "$SRC/tv/scarlet-panel.js" "$SRC/tv/catalog-worker.js" "$SRC/tv/catalog-list.js" "$SRC/tv/catalog-tv.js" "$SRC/tv/catalog-tv-api.js" "$SRC/tv/catalog-anime.js" "$BASE/"
# Aurora TV Player guard (2.6.3): attaches to the player page over the local DevTools port
cp "$SRC/tv/tvplayer-guard.js" "$SRC/tv/anime-wheel.js" "$SRC/tv/tvplayer-page.js" "$SRC/tv/stream-relay.js" "$SRC/tv/youtube.js" "$SRC/tv/youtube-page.js" "$BASE/"
cp "$SRC/tv/idle.js" "$SRC/tv/wallpapers.js" "$SRC/tv/broadcast.js" "$BASE/"
cp "$SRC/tv/wallpaper.py" "$BASE/"
# Privacy: ad & telemetry blocker, privacy switches, background services (ported from Glasshouse, MIT)
cp "$SRC/tv/privacy.js" "$SRC/tv/services.js" "$SRC/tv/privacyctl.sh" "$BASE/"
cp "$SRC/tv/connectivity.js" "$SRC/tv/ssh.js" "$SRC/tv/pixel-cleaning.js" "$BASE/"
cp "$SRC/tv/picture-presets.js" "$SRC/tv/tv-settings.js" "$SRC/tv/bluetooth.js" "$SRC/tv/steady-picture.js" "$SRC/tv/first-look.js" "$SRC/tv/private-files.js" "$SRC/tv/dynamic-default.json" "$BASE/"
# The Liquid Glass look for LG's settings screens is gone: give LG's own stylesheets back if a copy is still mounted over them.
for sheet in $(grep -o " /usr/palm/applications/com\.\(palm\.app\.settings\|webos\.app\.[a-z]*settings\)/[^ ]*\.css " /proc/mounts); do umount "$sheet" || umount -l "$sheet" || echo "Left mounted: $sheet"; done
rm -rf "$BASE/tv-settings-glass" "$BASE/tv-settings-glass.js" "$BASE/tv-settings-glass.css"
OLD_RELEASE=$(cat "$BASE/release.json" 2>/dev/null || true)
cp "$SRC/tv/updater.js" "$SRC/tv/updater-worker.js" "$BASE/"
# A self-update runs this file right now: a new file beside it, or its shell would read on in the new text.
cp "$SRC/tv/apply-update.sh" "$BASE/apply-update.sh.new" && mv "$BASE/apply-update.sh.new" "$BASE/apply-update.sh"
# Remote buttons (Launcher settings > Remote buttons) and bug reports (2.5.3)
cp "$SRC/tv/remote.js" "$SRC/tv/report.js" "$BASE/"
cp "$SRC/tv/keybinds.json" "$BASE/keybinds-aurora.json"
RECOVERY=/var/lib/webosbrew/aurora-backend
mkdir -p -m 700 "$RECOVERY"
# A first install has no version yet; an update gets its new one at the end.
[ -f "$BASE/release.json" ] || cp "$SRC/tv/release.json" "$BASE/"
for file in aurorad.js idle.js media.js wallpapers.js plex.js plex-route.js home.js first-app.js broadcast.js scarlet.js scarlet-panel.js catalog-worker.js catalog-list.js catalog-tv.js catalog-tv-api.js catalog-anime.js tvplayer-guard.js anime-wheel.js tvplayer-page.js stream-relay.js youtube.js youtube-page.js privacy.js services.js connectivity.js ssh.js pixel-cleaning.js picture-presets.js tv-settings.js bluetooth.js steady-picture.js first-look.js private-files.js dynamic-default.json updater.js updater-worker.js apply-update.sh release.json remote.js report.js; do
  cp "$BASE/$file" "$RECOVERY/$file.new"
  mv "$RECOVERY/$file.new" "$RECOVERY/$file"
done
chmod +x "$BASE/privacyctl.sh"
# Scarlet's service: checked before it takes the old one's place. A file that runs right now is replaced by another one, not written over.
if [ -f "$SRC/dist/service/scarletd" ]; then
  cp "$SRC/dist/service/scarletd" "$BASE/scarletd.new"
  chmod 755 "$BASE/scarletd.new"
  if "$BASE/scarletd.new" version >/dev/null 2>&1 </dev/null; then
    mv "$BASE/scarletd.new" "$BASE/scarletd"
    cp "$SRC/dist/service/SERVICE-DEPENDENCIES.txt" "$BASE/" 2>/dev/null || true
    rm -f /tmp/scarletd-failed
  else
    rm -f "$BASE/scarletd.new"
    SKIPPED="$SKIPPED scarletd"
  fi
fi
# Static fallback table for the boot script, used only if node fails there
if node "$BASE/privacy.js" block > "$BASE/hosts-block.txt.new" 2>/dev/null && [ -s "$BASE/hosts-block.txt.new" ]; then
  mv "$BASE/hosts-block.txt.new" "$BASE/hosts-block.txt"
else
  rm -f "$BASE/hosts-block.txt.new"
fi
# Your own TMDB key for search and Cinema Mode (optional, never committed)
if [ -f "$SRC/tv/tmdb.key" ]; then tr -d '\r\n' < "$SRC/tv/tmdb.key" > "$BASE/tmdb.key"; chmod 600 "$BASE/tmdb.key"; fi
# A GitHub token for bug reports (fine-grained, this repository only, Issues: read and write), never committed (2.5.3)
if [ -f "$SRC/tv/github-report-token" ]; then
  (umask 077; tr -d "\r\n" < "$SRC/tv/github-report-token" > "$BASE/github-report-token.new")
  mv "$BASE/github-report-token.new" "$BASE/github-report-token"
fi
# Copied only, never run from here: debloating is a separate, manual step
cp "$SRC/tv/debloat.sh" "$SRC/tv/debloat.conf" "$BASE/"
[ -f "$BASE/config.json" ] && cp "$BASE/config.json" "$BASE/config.json.bak"
cp "$SRC/tv/config.json" "$BASE/"
if [ -n "${AURORA_PLEX_HOST:-}" ] && [ -n "${AURORA_PLEX_GATEWAY:-}" ]; then
  printf '%s %s\n' "$AURORA_PLEX_HOST" "$AURORA_PLEX_GATEWAY" > "$BASE/plex-lan-route.new"
  mv "$BASE/plex-lan-route.new" "$BASE/plex-lan-route"
fi
chmod +x "$BASE/tvctl.sh" "$BASE/debloat.sh"
for file in config.json tvctl.sh; do
  cp -p "$BASE/$file" "$RECOVERY/$file.new"
  mv "$RECOVERY/$file.new" "$RECOVERY/$file"
done
# Your own HDMI shortcut images, if you added any to tv/logos/
mkdir -p "$BASE/logos"
for f in "$SRC"/tv/logos/*.png; do [ -f "$f" ] && cp "$f" "$BASE/logos/"; done
# Remote button bindings for lginputhook (it reloads the file on change)
if [ "${AURORA_REMOTE_BUTTONS:-0}" = 1 ]; then
  mkdir -p /home/root/.config/lginputhook
  if [ -f /home/root/.config/lginputhook/keybinds.json ] && [ ! -f "$BASE/keybinds-before-aurora.json" ]; then
    cp /home/root/.config/lginputhook/keybinds.json "$BASE/keybinds-before-aurora.json"
  fi
  cp "$SRC/tv/keybinds.json" /home/root/.config/lginputhook/keybinds.json
elif [ "${AURORA_SOUNDBAR_BUTTON:-0}" = 1 ]; then
  mkdir -p /home/root/.config/lginputhook
  node - "$SRC/tv/keybinds.json" "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
const backup = process.argv[3] + '/keybinds-before-soundbar.json';
const red = { action: 'exec', command: '/media/developer/aurora/tvctl.sh soundbar' };
const bindings = fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
if (fs.existsSync(file) && !fs.existsSync(backup)) fs.copyFileSync(file, backup);
bindings['398'] = red;
fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
fs.renameSync(file + '.tmp', file);
NODE
fi
if [ "${AURORA_MIC_BUTTON:-0}" = 1 ]; then
  mkdir -p /home/root/.config/lginputhook
  node - "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
const backup = process.argv[2] + '/keybinds-before-microphone.json';
const exists = fs.existsSync(file);
const bindings = exists ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
if (exists && !fs.existsSync(backup)) fs.copyFileSync(file, backup);
bindings['428'] = { action: 'ignore' };
fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
fs.renameSync(file + '.tmp', file);
NODE
fi
if [ "${AURORA_INPUT_BUTTON:-0}" = 1 ] && [ "${AURORA_REMOTE_BUTTONS:-0}" != 1 ]; then
  mkdir -p /home/root/.config/lginputhook
  node - "$SRC/tv/keybinds.json" "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
const backup = process.argv[3] + '/keybinds-before-input-picker.json';
const input = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))['241'];
const exists = fs.existsSync(file);
const bindings = exists ? JSON.parse(fs.readFileSync(file, 'utf8')) : {};
if (exists && !fs.existsSync(backup)) fs.copyFileSync(file, backup);
bindings['241'] = input;
fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
fs.renameSync(file + '.tmp', file);
NODE
fi
# The Guide button (LIST, left of 0) was switched off until 2.7.1. Once: it gets the menu brightness, unless it does something else.
if [ -f /home/root/.config/lginputhook/keybinds.json ] && [ ! -f "$BASE/keybinds-before-guide.json" ]; then
  node - "$SRC/tv/keybinds.json" "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
let bindings;
try { bindings = JSON.parse(fs.readFileSync(file, 'utf8')) || {}; } catch (e) { console.log('Remote buttons not readable: Guide unchanged'); process.exit(0); }
if (Object.values(bindings).some(b => /aurora\/tvctl\.sh/.test(b && b.command || ''))) {
  fs.copyFileSync(file, process.argv[3] + '/keybinds-before-guide.json');
  if (bindings['362'] && bindings['362'].action === 'ignore') {
    bindings['362'] = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))['362'];
    fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
    fs.renameSync(file + '.tmp', file);
  }
}
NODE
fi
# The ••• button (right of 0) was the TV's own until 2.8.2. Once: it opens TV settings, unless it does something already.
if [ -f /home/root/.config/lginputhook/keybinds.json ] && [ ! -f "$BASE/keybinds-before-dots.json" ]; then
  node - "$SRC/tv/keybinds.json" "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
let bindings;
try { bindings = JSON.parse(fs.readFileSync(file, 'utf8')) || {}; } catch (e) { console.log('Remote buttons not readable: ••• unchanged'); process.exit(0); }
if (Object.values(bindings).some(b => /aurora\/tvctl\.sh/.test(b && b.command || ''))) {
  fs.copyFileSync(file, process.argv[3] + '/keybinds-before-dots.json');
  if (!bindings['994']) {
    bindings['994'] = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))['994'];
    fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
    fs.renameSync(file + '.tmp', file);
  }
}
NODE
fi
# The coloured buttons (the owner, 2026-12-24): the bar, subtitles, their list and the playback settings in every player. Once, where they were
# the TV's own or the earlier preset.
if [ -f /home/root/.config/lginputhook/keybinds.json ] && [ ! -f "$BASE/keybinds-before-colours.json" ]; then
  node - "$SRC/tv/keybinds.json" "$BASE" <<'NODE'
const fs = require('fs');
const file = '/home/root/.config/lginputhook/keybinds.json';
let bindings;
try { bindings = JSON.parse(fs.readFileSync(file, 'utf8')) || {}; } catch (e) { console.log('Remote buttons not readable: coloured buttons unchanged'); process.exit(0); }
if (Object.values(bindings).some(b => /aurora\/tvctl\.sh/.test(b && b.command || ''))) {
  fs.copyFileSync(file, process.argv[3] + '/keybinds-before-colours.json');
  const preset = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
  for (const code of ['398', '399', '400', '401'])
    if (!bindings[code] || code === '398' && process.env.AURORA_SOUNDBAR_BUTTON !== '1' && /tvctl\.sh soundbar\s*$/.test(bindings[code].command || '')) bindings[code] = preset[code];
  fs.writeFileSync(file + '.tmp', JSON.stringify(bindings, null, 2) + '\n', { mode: 0o600 });
  fs.renameSync(file + '.tmp', file);
}
NODE
fi
cp "$SRC/tv/init.d/aurora" /var/lib/webosbrew/init.d/aurora
chmod +x /var/lib/webosbrew/init.d/aurora
# The TV submenu's backend was removed in 2.5.5 (its watchlist, watched-library.json, is kept for the new TV submenu).
# Removed only now that the boot script above no longer restores these files.
for file in watched.js watched-media.js watched-hls.js watched-library.js; do
  rm -f "$BASE/$file" "$RECOVERY/$file"
done

# Install the launcher and the overlay.
# A consolidated installation keeps Aurora directly under the Home identity.
if [ -f "$BASE/home-standalone" ]; then
  cp -r "$SRC/app/." "$BASE/home-app/"
  node - "$BASE" <<'NODE'
const fs = require('fs'), base = process.argv[2];
const home = require(base + '/home');
const instance = home();
fs.writeFileSync(base + '/home-app/appinfo.json', JSON.stringify(instance.manifest(), null, 2) + '\n');
NODE
fi
# Scarlet's panel (2026-12-22): Quick Settings, inputs and Recently opened over HDMI and other apps. aurorad runs it as its own
# process (tv/aurorad.js startPanel), so it is copied, not installed as an app. Launcher settings can turn it off.
if [ -f "$SRC/dist/panel/scarlet-panel" ]; then
  mkdir -p "$BASE/panel"
  for FILE in "$SRC"/dist/panel/*; do
    cp "$FILE" "$BASE/panel/.new" && chmod 755 "$BASE/panel/.new" && mv "$BASE/panel/.new" "$BASE/panel/$(basename "$FILE")"
  done
  chmod 755 "$BASE/panel"
fi
# Scarlet is kept, not installed: making it Home (tools/home-launcher.ps1 on the PC) installs it.
mkdir -p "$BASE/kits"
for KIT in "$SRC"/dist/optional/com.aurora.scarlet_*_arm.ipk; do
  [ -f "$KIT" ] || continue
  rm -f "$BASE"/kits/com.aurora.scarlet_*_arm.ipk
  cp "$KIT" "$BASE/kits/" && echo "Kept $(basename "$KIT") for the Home launcher switch."
done
# YouTube comes with a first Scarlet (extras/youtube/README.md): scarletd/src/first.rs installs it, not this deploy.
for KIT in "$SRC"/dist/first/youtube.leanback.v4_*_all.ipk; do
  [ -f "$KIT" ] || continue
  rm -f "$BASE"/kits/youtube.leanback.v4_*_all.ipk
  cp "$KIT" "$BASE/kits/"
done
# A package that cannot be installed now is skipped and the rest goes on (2026-12-23): the service's files are replaced already, so
# the local key and the restart below must always follow. The install then ends with an error, at the very end.
CLOSED_AURORA=0 UNCOVERED=''
skip() { echo "Skipped $APPID: $1."; SKIPPED="$SKIPPED $APPID"; }
# Installs one package and waits for the TV's answer.
put_ipk() {
  DONE=2
  cp "$1" /tmp/aurora.ipk || { rm -f /tmp/aurora.ipk; skip "its package could not be copied to /tmp"; return 1; }
  rm -f /tmp/aurora-install.log
  # Keep the subscription alive through "installed", then close it explicitly.
  luna-send -i luna://com.webos.appInstallService/dev/install "{\"id\":\"$APPID\",\"ipkUrl\":\"/tmp/aurora.ipk\",\"subscribe\":true}" > /tmp/aurora-install.log 2>&1 </dev/null &
  INSTALL_PID=$!
  WAITED=0
  while kill -0 "$INSTALL_PID" 2>/dev/null && [ "$WAITED" -lt 180 ]; do
    grep -Eq '"installed"|failed|errorText' /tmp/aurora-install.log 2>/dev/null && break
    sleep 1
    WAITED=$((WAITED + 1))
  done
  kill "$INSTALL_PID" 2>/dev/null || true
  wait "$INSTALL_PID" 2>/dev/null || true
  rm -f /tmp/aurora.ipk
  if grep -q '"installed"' /tmp/aurora-install.log 2>/dev/null; then echo "$APPID installed."; DONE=0
  else tail -n 5 /tmp/aurora-install.log || true; skip "its install failed (above)"; DONE=1; fi
  rm -f /tmp/aurora-install.log
  return $DONE
}
APPS=/media/developer/apps/usr/palm/applications
for IPK in "$SRC"/dist/*.ipk; do
  APPID=$(basename "$IPK" | sed 's/_.*//')
  # Aurora went when Scarlet came to this TV for the first time: a deploy does not bring it back.
  if [ "$APPID" = com.aurora.launcher ] && [ -f "$APPS/com.aurora.scarlet/appinfo.json" ] && [ ! -f "$APPS/com.aurora.launcher/appinfo.json" ]; then continue; fi
  FRONT=$(foreground_app)
  if ! (background_guard "$FRONT"); then skip "a background update never touches it now"; continue; fi
  # Aurora's own launcher and overlay are installed even while they are on screen (the owner, 2026-12-12: "deploy even if
  # screen is on aurora"): the page is closed, installed and Aurora is opened again at the end. Other apps (the PC player
  # with a film) still wait.
  case "$APPID" in
    com.aurora.launcher|com.aurora.cc)
      if [ "$FRONT" = "$APPID" ]; then
        luna-send -n 1 -w 3000 luna://com.palm.webappmanager/killApp "{\"appId\":\"$APPID\"}" >/dev/null 2>&1 </dev/null || true
        sleep 1
        CLOSED_AURORA=1
        # The launcher comes back at the end; a panel does not. What webOS itself shows in between is not the viewer's choice.
        if [ "$APPID" = com.aurora.launcher ]; then
          REOPEN_AURORA=1
          for i in 1 2 3; do
            UNCOVERED=$(foreground_app)
            case "$UNCOVERED" in ''|"$APPID") sleep 1 ;; *) break ;; esac
          done
        fi
      fi
      FRONT=${FRONT:-none} ;;
  esac
  # Nothing in front because this run closed Aurora itself (above) is not a TV in use (2.6.3: the PC player package after
  # the launcher was deferred then, and the whole install stopped there).
  if [ -z "$FRONT" ] && [ "$REOPEN_AURORA" != 1 ] && [ "$CLOSED_AURORA" != 1 ]; then skip "the TV did not say what is on screen"; continue; fi
  case "$APPID" in
    com.aurora.launcher|com.aurora.cc) ;;
    *) case "$FRONT" in
         "$APPID") skip "it is on screen and stays open"; continue ;;
         com.aurora.cc|com.aurora.scarlet.panel)     # a panel or the screensaver: the app below it is on screen too
           case "$(luna-send -n 1 -w 3000 luna://com.webos.applicationManager/running '{}' 2>/dev/null </dev/null || true)" in
             ''|*"\"$APPID\""*) skip "it may be on screen, below a panel"; continue ;;
           esac ;;
       esac ;;
  esac
  if [ -f "$BASE/home-standalone" ] && [ "$INDEPENDENT" = 0 ] && [ "$APPID" = com.aurora.launcher ]; then continue; fi
  if [ "$APPID" = com.beb.plxnative ]; then
    NATIVE_INFO=/media/developer/apps/usr/palm/applications/com.beb.plxnative/appinfo.json
    if [ "$(basename "$IPK")" = com.beb.plxnative_0.10.1_arm.ipk ] && [ -r "$NATIVE_INFO" ]; then
      NATIVE_STATE=$(node -e '
        const app = require(process.argv[1]);
        if (app.version !== "0.10.1") console.log("different version");
        else if (app.noSplashOnLaunch === true && app.spinnerOnLaunch === false && !app.splashBackground)
          console.log("launch flags already applied");
      ' "$NATIVE_INFO" 2>/dev/null) || NATIVE_STATE=
      if [ -n "$NATIVE_STATE" ]; then
        echo "Keeping installed PlxNative ($NATIVE_STATE)."
        continue
      fi
    fi
  fi
  echo "Installing $APPID ..."
  # When the package cannot be copied nothing was replaced.
  put_ipk "$IPK" || [ "$DONE" = 1 ] || continue
  # Close the background copies of the page that was replaced.
  case "$APPID" in
    com.aurora.launcher|com.aurora.cc) close_background_aurora "$APPID" ;;
  esac
done

# The version comes last: an update that broke off (no power, no room) keeps the old one here and is offered again.
cp "$SRC/tv/release.json" "$BASE/release.json"
cp "$BASE/release.json" "$RECOVERY/release.json"
# The updater offers what is newer than release.json. With a package missing the old version stays there, so it offers this one again.
if [ -n "$SKIPPED" ] && [ -n "$OLD_RELEASE" ]; then
  printf '%s\n' "$OLD_RELEASE" > "$BASE/release.json"
  cp "$BASE/release.json" "$RECOVERY/release.json"
fi

# Give the installed launcher (and its staged Home copy) access to privileged local actions.
node - "$BASE" "$INDEPENDENT" <<'NODE' || SKIPPED="$SKIPPED local-key"
const fs = require('fs');
const path = require('path');
const keyFile = path.join(process.argv[2], 'app-local-key');
let key;
try { key = fs.readFileSync(keyFile, 'utf8').trim(); } catch (_) {}
if (!/^[a-f0-9]{64}$/.test(key || '')) {
  key = require('crypto').randomBytes(32).toString('hex');
  fs.writeFileSync(keyFile, key, { mode: 0o600 });
}
fs.chmodSync(keyFile, 0o600);
const keySource = 'window.auroraLocalKey = ' + JSON.stringify(key) + ';\n';
const apps = ['/media/developer/apps/usr/palm/applications/com.aurora.launcher',
  '/media/developer/apps/usr/palm/applications/com.aurora.cc', path.join(process.argv[2], 'home-app')];
for (const app of apps) {
  const manifest = path.join(app, 'appinfo.json');
  if (!fs.existsSync(manifest)) continue;
  try {
    const version = JSON.parse(fs.readFileSync(manifest, 'utf8')).version;
    fs.writeFileSync(path.join(app, 'app-local.js'), keySource + 'window.auroraVersion = ' + JSON.stringify(version) + ';\n');
  } catch (e) { console.log('No local key for ' + path.basename(app) + ': ' + e.message); process.exitCode = 1; }     // a failed package
}
NODE

# (re)start backend
if [ -r /tmp/aurora.loop ]; then
  read -r LOOP_PID < /tmp/aurora.loop || LOOP_PID=
  case "$LOOP_PID" in
    ''|*[!0-9]*) ;;
    *) if tr '\000' '\n' < "/proc/$LOOP_PID/cmdline" 2>/dev/null | grep -qx -- --supervise; then
         kill "$LOOP_PID" 2>/dev/null || true
       fi ;;
  esac
fi
rm -f /tmp/aurora.loop
DAEMONS=$(pgrep -f '^(node /media/developer/aurora/aurorad\.js|/media/developer/aurora/scarletd run)( |$)' || true)
for pid in $DAEMONS; do kill "$pid" 2>/dev/null || true; done
sleep 1
for pid in $DAEMONS; do
  if [ -r "/proc/$pid/cmdline" ] &&
     tr '\000' '\n' < "/proc/$pid/cmdline" 2>/dev/null | grep -Fxq -e "$BASE/aurorad.js" -e "$BASE/scarletd"; then
    kill -KILL "$pid" 2>/dev/null || true
  fi
done
if [ "$INDEPENDENT" = 1 ]; then
  if node "$BASE/home.js" block-stock; then
    touch "$BASE/home-independent"
  else
    echo "LG Home could not be blocked. The previous launcher mode remains configured."
    sh /var/lib/webosbrew/init.d/aurora --deploy
    exit 1
  fi
fi
sh /var/lib/webosbrew/init.d/aurora --deploy
i=0
while [ "$i" -lt 25 ] && ! curl -fsS -m 2 http://127.0.0.1:7777/config >/dev/null 2>&1; do
  sleep 1
  i=$((i+1))
done
curl -fsS -m 5 http://127.0.0.1:7777/config >/dev/null && echo "aurorad is running." ||
  { echo "aurorad not responding, log:"; tail -n 20 /tmp/aurorad.log; exit 1; }

# lginputhook's boot script can delete itself during a TV start. Load the hook and restore the script; the screen is unchanged.
sh /var/lib/webosbrew/init.d/aurora --inputhook || true

# Aurora's copy in LG Home's place is refreshed by aurorad a few seconds after it starts (tv/home.js). Wait for that, then
# close the running Aurora pages so the next Home press loads the new version. Nothing jumps in front of the user: if an
# input or another app is on screen, the pages are closed in the background and the screen does not change.
i=0
EXPECTED='"taken":true'
[ "$INDEPENDENT" = 1 ] && EXPECTED='"stockBlocked":true'
while [ $i -lt 25 ]; do curl -s -m 2 http://127.0.0.1:7777/home | grep -q -e "$EXPECTED" -e '"service":"scarletd"' && break; sleep 1; i=$((i+1)); done
FG=$(foreground_app)
# Someone who went to an input or another app while this ran stays there (RULES.md 4).
case "$FG" in
  ''|com.aurora.launcher|com.webos.app.home|"$UNCOVERED") ;;
  *) REOPEN_AURORA=0 ;;
esac
close_background_aurora com.aurora.launcher
if curl -s -m 2 http://127.0.0.1:7777/home | grep -q '"taken":true'; then
  close_background_aurora com.webos.app.home
fi
if [ "$REOPEN_AURORA" = 1 ]; then
  for id in com.aurora.launcher com.webos.app.home; do
    luna-send -n 1 -w 3000 luna://com.palm.webappmanager/killApp "{\"appId\":\"$id\"}" >/dev/null 2>&1 </dev/null || true
  done
  curl -fsS -m 6 http://127.0.0.1:7777/cmd/launcher >/dev/null 2>&1 && echo "Aurora reopened with the new version." ||
    echo "Aurora could not be reopened; press Home."
elif [ -n "$FG" ]; then echo "$FG is on screen: left alone."
else echo "The foreground app could not be confirmed. No app was opened." ; fi
rm -rf "$SRC"
if [ -n "$SKIPPED" ]; then
  echo "Not finished:$SKIPPED. Everything else is installed and running. Install again later for the rest."
  exit 1
fi
echo "Done."
