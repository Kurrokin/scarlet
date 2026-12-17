#!/bin/sh
# Build an isolated kit with the exact bridge and launcher pages it requires.
# Never stage a preview in the production dist/ or contact the TV.
set -eu
cd "$(dirname "$0")/.."
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
git ls-files -z -- app tv tvplayer build.sh deploy.ps1 tools/wake-tv.ps1 tools/upload-reports.ps1 THIRD_PARTY_NOTICES.md > "$W/files"
tar -cf "$W/source.tar" --null -T "$W/files"
(cd "$W" && tar xf source.tar && sh build.sh)
cp scarlet/dist/com.aurora.scarlet_0.1.0_arm.ipk "$W/dist/"
cp scarlet/README.md "$W/SCARLET.md"
(cd "$W" && tar -czf kit.tar.gz tv app dist tools deploy.ps1 THIRD_PARTY_NOTICES.md SCARLET.md)
mv "$W/kit.tar.gz" scarlet/dist/Scarlet-0.1-webOS.tar.gz
echo "Built scarlet/dist/Scarlet-0.1-webOS.tar.gz"
