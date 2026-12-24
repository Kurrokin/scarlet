#!/bin/sh
# tvctl.sh <command> [hold]  - called by lginputhook "Execute" keybinds
# commands: bright-up bright-down bright-zero screen-off eco game dashboard screensaver launcher inputs control-center recents
#           back soundbar wallpaper-next ui-light tv-settings player-* own-* (any of these can be put on a remote button: Launcher settings > Remote buttons)
CMD="$1"
URL="http://127.0.0.1:7777/cmd/$CMD"
# "hold": this button also has a long press. The service sees the release and decides; here it only says that it is there.
[ "$2" = hold ] && URL="$URL?hold=1"
# BACK is kept from the TV by the hook (see "back" in tv/aurorad.js): aurorad gets 1 s to answer, otherwise BACK is sent
# from here at once, so the button keeps working even while aurorad is restarting or not running
T=5; [ "$CMD" = back ] && T=1
[ "$CMD" = launcher ] && T=4
[ "$CMD" = soundbar ] && T=15
[ "$CMD" = eco ] && T=15        # right after a start a change takes seconds; the way without aurorad must not land on top of it
C=7                                                    # what curl says when nobody listens
if command -v curl >/dev/null 2>&1; then
  curl -sf -m $T "$URL" >/dev/null; C=$?              # -f: an older aurorad without the command counts as not answering
  [ "$C" = 0 ] && exit 0
elif command -v wget >/dev/null 2>&1; then
  wget -q -O /dev/null -T $T "$URL" && exit 0
fi
# Fallback if aurorad is not running
L="luna-send -n 1"
# luna-send says nothing while its input is open and not a terminal: none of the calls below gets one.
exec </dev/null
# First and by the shortest way: while the TV starts this is the only BACK there is.
[ "$CMD" = back ] && exec $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"BACK"}'
HOME_APP=com.aurora.launcher
if [ -f /media/developer/aurora/home-standalone ] && [ ! -f /media/developer/aurora/home-independent ]; then
  HOME_APP=com.webos.app.home
fi
# Aurora is gone where Scarlet came to a TV for the first time.
[ -f "/media/developer/apps/usr/palm/applications/$HOME_APP/appinfo.json" ] || HOME_APP=com.webos.app.home
# Scarlet, when it is Home (tools/home-launcher.ps1 on the PC) and still installed
if grep -q '"scarletHome": *true' /media/developer/aurora/settings.json 2>/dev/null &&
   [ -f /media/developer/apps/usr/palm/applications/com.aurora.scarlet/appinfo.json ]; then
  HOME_APP=com.aurora.scarlet
fi
# Right after power-on Scarlet is there some 20 s before its service (scarlet/src/early.rs has the buttons hooked by then). In front it
# takes the button itself. Over anything else a panel waits for the service: once, however often the button is pressed.
UP=$(cut -d. -f1 "${AURORA_UPTIME:-/proc/uptime}" 2>/dev/null); UP=${UP:-999}
EARLY=${AURORA_EARLY:-/tmp/aurora-key}
# Only when nobody listens: a service that is slow has the button already.
if [ "$UP" -lt 60 ] && [ "$C" = 7 ] && [ "$HOME_APP" = com.aurora.scarlet ]; then
  case "$CMD" in control-center|inputs|recents|tv-settings|launcher)
    FRONT=$($L -w 2000 luna://com.webos.applicationManager/getForegroundAppInfo '{}' </dev/null 2>/dev/null | sed -n 's/.*"appId": *"\([^"]*\)".*/\1/p')
    if [ "$FRONT" = com.aurora.scarlet ]; then
      # A new file moved into place: /tmp belongs to everybody, and what lies there under this name is not written to.
      F=$(mktemp "$EARLY.XXXXXX") && echo "$CMD $(cut -d' ' -f1 "${AURORA_UPTIME:-/proc/uptime}")" > "$F" && chmod 644 "$F" && mv -f "$F" "$EARLY" && exit 0
    elif [ "$CMD" != launcher ]; then
      mkdir "$EARLY.wait" 2>/dev/null || exit 0
      (
        N=0
        while [ "$N" -lt 30 ]; do
          sleep 1; N=$((N + 1))
          # Sent once: a panel can take longer to open than curl waits, and the same button again closes it.
          curl -sf -m 2 http://127.0.0.1:7777/settings >/dev/null && { curl -s -m 15 "${URL%\?*}" >/dev/null; break; }
        done
        rmdir "$EARLY.wait"
      ) </dev/null >/dev/null 2>&1 &
      exit 0
    fi ;;
  esac
fi
case "$CMD" in
  # Without the service a coloured button is the app's own again.
  own-red|player-bar)       $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"RED"}' ;;
  own-green|player-subs)    $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"GREEN"}' ;;
  own-yellow|player-list)   $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"YELLOW"}' ;;
  own-blue|player-settings) $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"BLUE"}' ;;
  own-channel-up)   $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"CHANNELUP"}' ;;
  own-channel-down) $L luna://com.webos.service.networkinput/sendSpecialKey '{"key":"CHANNELDOWN"}' ;;
  screen-off)  $L luna://com.webos.service.tvpower/power/turnOffScreen '{}' ;;
  eco)         $L luna://com.webos.settingsservice/setSystemSettings '{"category":"picture","settings":{"pictureMode":"eco"}}' ;;
  bright-zero) $L luna://com.webos.settingsservice/setSystemSettings '{"category":"picture","settings":{"backlight":0}}' ;;
  screensaver) $L luna://com.webos.applicationManager/launch '{"id":"com.webos.app.screensaver"}' ;;
  launcher)
    # Not while the TV starts: Homebrew's own start of it follows and would find it half done.
    if [ "$UP" -ge 60 ] && [ -r /var/lib/webosbrew/init.d/aurora ]; then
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
