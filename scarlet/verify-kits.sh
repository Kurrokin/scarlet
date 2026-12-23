#!/bin/sh
# Compare the two finished archives with this checkout and its release binaries.
# Run after building both kits. This check never connects to a device.
set -eu
cd "$(dirname "$0")"
VER=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' appinfo.json)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
check_ipk() {
  archive=$1
  shift
  ar p "$archive" data.tar.gz > "$work/data.tar.gz"
  for file in "$@"; do
    tar -xOzf "$work/data.tar.gz" --wildcards "*/$file" > "$work/entry"
    cmp "$work/entry" "../app/$file"
  done
}
for profile in shared native-preview; do
  dest="$work/$profile"
  mkdir "$dest"
  tar xzf "dist/Scarlet-$VER-$profile-webOS.tar.gz" -C "$dest"
  cmp README.md "$dest/SCARLET.md"
  for file in tv/aurorad.js tv/catalog-list.js tv/catalog-tv-api.js tv/scarlet-panel.js tv/init.d/aurora tv/install.sh THIRD_PARTY_NOTICES.md; do
    cmp "../$file" "$dest/$file"
  done
  check_ipk "$dest"/dist/com.aurora.launcher_*.ipk midnight.css features.js main.js catalog.js catalog/anime.js catalog/tv.js
  check_ipk "$dest"/dist/com.aurora.cc_*.ipk midnight.css features.js main.js
  set -- "$dest"/dist/com.aurora.scarlet_*.ipk
  if [ "$profile" = shared ]; then
    if [ -e "$1" ] || [ -e "$dest/optional" ]; then echo "Unexpected native IPK in shared kit" >&2; exit 1; fi
    continue
  fi
  test "$#" -eq 1
  cmp "$1" "dist/$(basename "$1")"
  ar p "$1" data.tar.gz > "$work/data.tar.gz"
  tar xzf "$work/data.tar.gz" -C "$dest"
  app="$dest/usr/palm/applications/com.aurora.scarlet"
  cmp appinfo.json "$app/appinfo.json"
  cmp ../app/catalog/Outfit-LICENSE.txt "$app/Outfit-LICENSE.txt"
  cmp assets/OFL.txt "$app/OFL.txt"
  cmp target/notices/DEPENDENCIES.txt "$app/notices/DEPENDENCIES.txt"
  cmp target/armv7-unknown-linux-gnueabi/release/scarlet "$app/scarlet"
  cmp target/aarch64-unknown-linux-musl/release/scarlet-images "$app/scarlet-images"
  set -- "$dest"/optional/com.aurora.scarlet.panel_*.ipk
  test "$#" -eq 1
  cmp "$1" "dist/$(basename "$1")"
  ar p "$1" data.tar.gz > "$work/data.tar.gz"
  tar xzf "$work/data.tar.gz" -C "$dest"
  panel="$dest/usr/palm/applications/com.aurora.scarlet.panel"
  cmp panel.json "$panel/appinfo.json"
  cmp "$app/scarlet" "$panel/scarlet-panel"
  cmp "$app/scarlet-images" "$panel/scarlet-images"
done
echo "Both Scarlet kits match the checkout and release binaries"
