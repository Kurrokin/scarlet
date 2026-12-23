#!/bin/sh
set -eu
ARCHIVE=$1
[ "$ARCHIVE" = /media/developer/aurora/update-verified.tar.gz ] || exit 1
# The app in front as [id], [] when nothing is, and empty when the TV did not say.
front() {
  luna-send -n 1 -w 3000 luna://com.webos.applicationManager/getForegroundAppInfo '{}' 2>/dev/null </dev/null |
    sed -n '/"returnValue": *true/s/.*"appId": *"\([^"]*\)".*/[\1]/p'
}
BEFORE=$(front)
STAGE=$(mktemp -d /media/developer/aurora/update-stage.XXXXXXXX)
trap 'rm -rf "$STAGE"' EXIT
tar -xzf "$ARCHIVE" -C "$STAGE"
# install.sh is shared with SSH deployments, with an explicit self-update foreground allowance.
RESULT=0
AURORA_SELF_UPDATE=1 AURORA_INSTALL_SOURCE="$STAGE" sh "$STAGE/tv/install.sh" || RESULT=$?
[ "$RESULT" != 0 ] || rm -f "$ARCHIVE"
# install.sh opens a launcher it closed again. Should the screen still be empty, the launcher that was in front before the update
# opens here: Scarlet when Scarlet is Home. Nothing opens over an input or another app (RULES.md 4).
case "$BEFORE" in
  '[com.aurora.launcher]'|'[com.webos.app.home]'|'[com.aurora.scarlet]') ;;
  *) exit "$RESULT" ;;
esac
HOME_APP=${BEFORE#?}; HOME_APP=${HOME_APP%?}
if grep -q '"scarletHome": *true' /media/developer/aurora/settings.json 2>/dev/null &&
   [ -f /media/developer/apps/usr/palm/applications/com.aurora.scarlet/appinfo.json ]; then
  HOME_APP=com.aurora.scarlet
fi
sleep 2
if [ "$(front)" = '[]' ]; then
  luna-send -n 1 -w 3000 luna://com.webos.applicationManager/launch "{\"id\":\"$HOME_APP\",\"params\":{},\"keepAlive\":true}" >/dev/null </dev/null || true
fi
exit "$RESULT"
