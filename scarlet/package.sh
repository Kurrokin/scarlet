#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$*" in
  '') ID=com.aurora.scarlet; MAIN=scarlet; META=appinfo.json ;;
  --panel) ID=com.aurora.scarlet.panel; MAIN=scarlet-panel; META=panel.json ;;
  *) exit 2 ;;
esac
VER=$(sed -n 's/.*"version": *"\([^"]*\)".*/\1/p' "$META")
mkdir -p dist
rm -f "dist/${ID}"_*_arm.ipk
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT
APP="$W/data/usr/palm/applications/$ID"
PKG="$W/data/usr/palm/packages/$ID"
mkdir -p "$APP" "$PKG" "$W/control"
cp target/armv7-unknown-linux-gnueabi/release/scarlet "$APP/$MAIN"
cp target/aarch64-unknown-linux-musl/release/scarlet-images "$APP/"
cp "$META" "$APP/appinfo.json"
cp ../app/icon.png ../app/largeIcon.png assets/OFL.txt ../app/catalog/Outfit-LICENSE.txt "$APP/"
cp -R target/notices "$APP/"
chmod 755 "$APP/$MAIN" "$APP/scarlet-images"
printf '{"app":"%s","id":"%s","loc_name":"Scarlet","package_format_version":2,"vendor":"Aurora","version":"%s"}\n' "$ID" "$ID" "$VER" > "$PKG/packageinfo.json"
cat > "$W/control/control" <<CTL
Package: $ID
Version: $VER
Section: misc
Priority: optional
Architecture: arm
Installed-Size: $(du -sk "$W/data" | cut -f1)
Maintainer: Aurora <noreply@localhost>
Description: Scarlet native launcher
webOS-Package-Format-Version: 2
webOS-Packager-Version: 1.0.0
CTL
printf '2.0\n' > "$W/debian-binary"
(cd "$W/data" && find . -type d -print0 | tar --null --no-recursion --mode=755 --owner=0 --group=0 --numeric-owner -cf ../data.tar -T - &&
 find . -type f ! -name "$MAIN" ! -name scarlet-images -print0 | tar --null --mode=644 --owner=0 --group=0 --numeric-owner -rf ../data.tar -T - &&
 tar --mode=755 --owner=0 --group=0 --numeric-owner -rf ../data.tar "./usr/palm/applications/$ID/$MAIN" "./usr/palm/applications/$ID/scarlet-images" && gzip -n ../data.tar)
(cd "$W/control" && tar --owner=0 --group=0 --numeric-owner -czf ../control.tar.gz .)
(cd "$W" && ar rc out.ipk debian-binary control.tar.gz data.tar.gz)
out="dist/${ID}_${VER}_arm.ipk"
mv "$W/out.ipk" "$out"
echo "Built $out"
