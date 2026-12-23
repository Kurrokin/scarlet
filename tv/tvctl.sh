#!/bin/sh
# tvctl.sh <command>  - called by lginputhook "Execute" keybinds
# commands: bright-up bright-down bright-zero screen-off eco game dashboard screensaver launcher inputs control-center recents
#           back soundbar wallpaper-next ui-light tv-settings (any of these can be put on a remote button: Launcher settings > Remote buttons)
CMD="$1"
URL="http://127.0.0.1:7777/cmd/$CMD"
# BACK is kept from the TV by the hook (see "back" in tv/aurorad.js): aurorad gets 1 s to answer, otherwise BACK is sent
# from here at once, so the button keeps working even while aurorad is restarting or not running
T=5; [ "$CMD" = back ] && T=1
[ "$CMD" = launcher ] && T=4
[ "$CMD" = soundbar ] && T=15
[ "$CMD" = eco ] && T=15        # right after a start a change takes seconds; the way without aurorad must not land on top of it
if command -v curl >/dev/null 2>&1; then
  curl -sf -m $T "$URL" >/dev/null && exit 0          # -f: an older aurorad without the command counts as not answering
elif command -v wget >/dev/null 2>&1; then
  wget -q -O /dev/null -T $T "$URL" && exit 0
fi
# Fallback if aurorad is not running
L="luna-send -n 1"
HOME_APP=com.aurora.launcher
if [ -f /media/developer/aurora/home-standalone ] && [ ! -f /media/developer/aurora/home-independent ]; then
  HOME_APP=com.webos.app.home
fi
# Scarlet, when it is Home (tools/home-launcher.ps1 on the PC) and still installed
if grep -q '"scarletHome": *true' /media/developer/aurora/settings.json 2>/dev/null &&
   [ -f /media/developer/apps/usr/palm/applications/com.aurora.scarlet/appinfo.json ]; then
  HOME_APP=com.aurora.scarlet
fi
case "$CMD" in
  back)        $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"BACK"}' ;;
  screen-off)  $L luna://com.webos.service.tvpower/power/turnOffScreen '{}' ;;
  eco)         $L luna://com.webos.settingsservice/setSystemSettings '{"category":"picture","settings":{"pictureMode":"eco"}}' ;;
  bright-zero) $L luna://com.webos.settingsservice/setSystemSettings '{"category":"picture","settings":{"backlight":0}}' ;;
  screensaver) $L luna://com.webos.applicationManager/launch '{"id":"com.webos.app.screensaver"}' ;;
  launcher)
    if [ -r /var/lib/webosbrew/init.d/aurora ]; then
      sh /var/lib/webosbrew/init.d/aurora --recover </dev/null >/dev/null 2>&1 &
    fi
    $L -w 2000 luna://com.webos.applicationManager/launch "{\"id\":\"$HOME_APP\",\"keepAlive\":true,\"params\":{\"home\":true}}" ;;
  # Panels open in the overlay, over whatever is on screen: opening Home for them would leave the viewer's app.
  recents)     $L luna://com.webos.applicationManager/launch '{"id":"com.aurora.cc","params":{"recents":true}}' ;;
  inputs)      $L luna://com.webos.applicationManager/launch '{"id":"com.aurora.cc","params":{"inputs":true}}' ;;
  control-center) $L luna://com.webos.applicationManager/launch '{"id":"com.aurora.cc","params":{"controlCenter":true}}' ;;
  tv-settings) $L luna://com.webos.applicationManager/launch '{"id":"com.palm.app.settings"}' ;;
  *) echo "aurorad not running and no fallback for '$CMD'" >&2; exit 1 ;;
esac
