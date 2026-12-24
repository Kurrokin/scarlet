#!/bin/sh
# Builds the IPKs from app/ (needs tar + ar; Git Bash/MSYS/Linux):
#   dist/com.aurora.launcher_<version>_all.ipk  the launcher
#   dist/com.aurora.cc_<version>_all.ipk        transparent overlay for Quick Settings, recents and the screensaver
set -e
cd "$(dirname "$0")"
VER=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' app/appinfo.json)
mkdir -p dist
rm -f dist/com.aurora.launcher_*_all.ipk dist/com.aurora.cc_*_all.ipk dist/com.aurora.watched_*_all.ipk dist/com.aurora.tvplayer_*_all.ipk dist/com.aurora.scarlet.player_*_all.ipk

build() {   # build <id> <name>; the app's appinfo.json must already be in $W/data/usr/palm/applications/<id>/
  ID=$1; NAME=$2
  SERVICES=""
  if [ -d "$W/data/usr/palm/services/$ID.service" ]; then SERVICES=",\"services\":[\"$ID.service\"]"; fi
  printf '{"app":"%s","id":"%s","loc_name":"%s","package_format_version":2,"vendor":"Aurora","version":"%s"%s}\n' "$ID" "$ID" "$NAME" "$VER" "$SERVICES" \
    > "$W/data/usr/palm/packages/$ID/packageinfo.json"
  SIZE=$(du -sk "$W/data" | cut -f1)
  cat > "$W/control/control" <<CTL
Package: $ID
Version: $VER
Section: misc
Priority: optional
Architecture: all
Installed-Size: $SIZE
Maintainer: Aurora <noreply@localhost>
Description: $NAME
webOS-Package-Format-Version: 2
webOS-Packager-Version: 1.0.0
CTL
  printf '2.0\n' > "$W/debian-binary"
  (cd "$W/data" && tar --owner=0 --group=0 --numeric-owner -czf ../data.tar.gz .)
  (cd "$W/control" && tar --owner=0 --group=0 --numeric-owner -czf ../control.tar.gz .)
  OUT="dist/${ID}_${VER}_all.ipk"
  (cd "$W" && ar rc out.ipk debian-binary control.tar.gz data.tar.gz)
  mv "$W/out.ipk" "$OUT"
  echo "built $OUT"
}

# the launcher
ID=com.aurora.launcher
W=$(mktemp -d)
mkdir -p "$W/data/usr/palm/applications/$ID" "$W/data/usr/palm/packages/$ID" "$W/control"
cp -r app/. "$W/data/usr/palm/applications/$ID/"
build $ID Aurora
rm -rf "$W"

# the control-center overlay: the same files, an overlay window with a see-through background (like LG's own overlays)
ID=com.aurora.cc
W=$(mktemp -d)
mkdir -p "$W/data/usr/palm/applications/$ID" "$W/data/usr/palm/packages/$ID" "$W/control"
cp -r app/. "$W/data/usr/palm/applications/$ID/"
# The overlay never opens either catalog. Keep the UI and font out of that package.
rm -rf "$W/data/usr/palm/applications/$ID/catalog"
rm -f "$W/data/usr/palm/applications/$ID/catalog.js"
sed -e 's/<html lang="en">/<html lang="en" class="overlay">/' \
  -e '/wallpaper-local.css/d' app/index.html \
  > "$W/data/usr/palm/applications/$ID/overlay.html"
cat > "$W/data/usr/palm/applications/$ID/appinfo.json" <<JSON
{
  "id": "$ID",
  "version": "$VER",
  "vendor": "Aurora",
  "type": "web",
  "main": "overlay.html",
  "title": "Aurora quick settings",
  "icon": "icon.png",
  "largeIcon": "largeIcon.png",
  "resolution": "1920x1080",
  "visible": false,
  "defaultWindowType": "overlay",
  "transparent": true,
  "noSplashOnLaunch": true,
  "spinnerOnLaunch": false,
  "handlesRelaunch": true,
  "disableBackHistoryAPI": true
}
JSON
build $ID "Aurora quick settings"
rm -rf "$W"

# Fixed app identity for first-party Watched storage, separate from privileged launcher code.
ID=com.aurora.tvplayer
W=$(mktemp -d)
DIR="$W/data/usr/palm/applications/$ID"
mkdir -p "$DIR" "$W/data/usr/palm/packages/$ID" "$W/control"
cp tvplayer/index.html tvplayer/player.js app/icon.png app/largeIcon.png "$DIR/"
cat > "$DIR/appinfo.json" <<JSON
{
  "id":"$ID", "version":"$VER", "vendor":"Aurora", "type":"web",
  "main":"index.html", "title":"Aurora TV Player", "resolution":"1920x1080",
  "icon":"icon.png", "largeIcon":"largeIcon.png", "visible":false,
  "noSplashOnLaunch":true, "spinnerOnLaunch":false,
  "disableBackHistoryAPI":false, "handlesRelaunch":false
}
JSON
build $ID "Aurora TV Player"
rm -rf "$W"

# Scarlet's web player (2026-12-23): only the shared players, for episodes that must play in a page of their own.
ID=com.aurora.scarlet.player
W=$(mktemp -d)
DIR="$W/data/usr/palm/applications/$ID"
mkdir -p "$DIR/catalog" "$W/data/usr/palm/packages/$ID" "$W/control"
cp scarlet/player/index.html scarlet/player/host.js "$DIR/"
cp -r app/catalog/. "$DIR/catalog/"
cp app/icon.png app/largeIcon.png "$DIR/"
cat > "$DIR/appinfo.json" <<JSON
{
  "id":"$ID", "version":"$VER", "vendor":"Scarlet", "type":"web",
  "main":"index.html", "title":"Scarlet Player", "resolution":"1920x1080",
  "icon":"icon.png", "largeIcon":"largeIcon.png", "visible":false,
  "noSplashOnLaunch":true, "spinnerOnLaunch":false,
  "disableBackHistoryAPI":true, "handlesRelaunch":true
}
JSON
build $ID "Scarlet Player"
rm -rf "$W"

# YouTube, for a TV that gets Scarlet for the first time (extras/youtube/README.md). Not in dist/ itself: every deploy installs what lies there.
rm -rf dist/first
mkdir -p dist/first
cp extras/youtube/youtube.leanback.v4_*_all.ipk dist/first/

# Scarlet's service (scarletd/, 64-bit): it runs on the TV while Scarlet is Home.
rm -rf dist/service
SERVICE=scarletd/target/aarch64-unknown-linux-musl/release/scarletd
if [ -f "$SERVICE" ]; then
  if [ -n "$(find scarletd/src scarletd/Cargo.toml scarletd/tables.json scarlet/src/ports_state.rs tv/dynamic-default.json tv/youtube-page.js tv/tvplayer-page.js tv/anime-wheel.js -newer "$SERVICE" -print -quit)" ]; then
    echo "$SERVICE is older than its source: run sh scarletd/build.sh first" >&2; exit 1
  fi
  mkdir -p dist/service
  cp "$SERVICE" scarletd/target/notices/SERVICE-DEPENDENCIES.txt dist/service/
  echo "kept scarletd"
fi

# Scarlet (2026-12-21): the native launcher is not installed by a deploy. Its package rides along in dist/optional and
# install.sh keeps it in kits/; making Scarlet Home (tools/home-launcher.ps1) installs it from there.
rm -rf dist/optional dist/panel
NATIVE=scarlet/dist/com.aurora.scarlet_$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' scarlet/appinfo.json)_arm.ipk
if [ -f "$NATIVE" ]; then
  if [ -n "$(find scarlet/src scarlet/Cargo.toml scarlet/appinfo.json scarlet/assets -newer "$NATIVE" -print -quit)" ]; then
    echo "$NATIVE is older than scarlet/src: run node scarlet/build.cjs first" >&2; exit 1
  fi
  mkdir -p dist/optional
  cp "$NATIVE" dist/optional/
  echo "kept $(basename "$NATIVE") for the Home launcher switch"
  # The panel over HDMI and other apps is the same binary under another name (tv/aurorad.js startPanel).
  mkdir -p dist/panel
  R=scarlet/target
  cp "$R/armv7-unknown-linux-gnueabi/release/scarlet" dist/panel/scarlet-panel
  cp "$R/aarch64-unknown-linux-musl/release/scarlet-images" scarlet/assets/OFL.txt app/catalog/Outfit-LICENSE.txt dist/panel/
  cp "$R/notices/DEPENDENCIES.txt" dist/panel/
fi
