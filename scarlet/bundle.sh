#!/bin/sh
# Build an isolated kit with the exact bridge and launcher pages it requires.
# Never stage a preview in the production dist/ or contact the TV.
set -eu
cd "$(dirname "$0")/.."
case "$*" in
  "") profile=shared ;;
  --native-preview) profile=native-preview ;;
  *) echo "Usage: sh scarlet/bundle.sh [--native-preview]" >&2; exit 2 ;;
esac
VER=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' scarlet/appinfo.json)
mkdir -p scarlet/dist
node scarlet/icons.cjs --check
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
git ls-files -z -- app tv tvplayer scarlet/player scarlet/appinfo.json build.sh deploy.ps1 tools/wake-tv.ps1 tools/upload-reports.ps1 tools/home-launcher.ps1 THIRD_PARTY_NOTICES.md > "$W/files"
tar -cf "$W/source.tar" --null -T "$W/files"
(cd "$W" && tar xf source.tar)
(cd "$W" && sh build.sh)
if [ "$profile" = native-preview ]; then
  cp "scarlet/dist/com.aurora.scarlet_${VER}_arm.ipk" "$W/dist/"
  mkdir "$W/optional"
  cp "scarlet/dist/com.aurora.scarlet.panel_${VER}_arm.ipk" "$W/optional/"
fi
cp scarlet/README.md "$W/SCARLET.md"
(cd "$W" && { set -- tv app dist tools deploy.ps1 THIRD_PARTY_NOTICES.md SCARLET.md; if [ -d optional ]; then set -- "$@" optional; fi; tar -czf kit.tar.gz "$@"; })
out="scarlet/dist/Scarlet-$VER-$profile-webOS.tar.gz"
mv "$W/kit.tar.gz" "$out"
echo "Built $out"
