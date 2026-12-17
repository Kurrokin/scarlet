#!/bin/sh
set -eu
ARCHIVE=$1
[ "$ARCHIVE" = /media/developer/aurora/update-verified.tar.gz ] || exit 1
STAGE=$(mktemp -d /media/developer/aurora/update-stage.XXXXXXXX)
trap 'rm -rf "$STAGE"' EXIT
tar -xzf "$ARCHIVE" -C "$STAGE"
# install.sh is shared with SSH deployments, with an explicit self-update foreground allowance.
AURORA_SELF_UPDATE=1 AURORA_INSTALL_SOURCE="$STAGE" sh "$STAGE/tv/install.sh"
rm -f "$ARCHIVE"
luna-send -n 1 -w 3000 luna://com.webos.applicationManager/launch '{"id":"com.aurora.launcher","params":{},"keepAlive":true}' >/dev/null
