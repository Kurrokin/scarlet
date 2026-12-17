#!/bin/sh
# debloat.sh - runs ON THE TV as root. See debloat.conf for the list.
#
#   debloat.sh plan          show what matches (default, changes nothing)
#   debloat.sh apply --yes   back up + uninstall "user" apps, hide "builtin" apps
#   debloat.sh restore       un-hide built-ins (uninstalled apps must be reinstalled, see below)
#   debloat.sh boot          re-hide built-ins after a reboot (called by the boot hook)
#
# Emergency off switch: create $BASE/debloat.off and reboot.
exec </dev/null    # luna-send would otherwise swallow a script fed over stdin

BASE="${AURORA_BASE:-/media/developer/aurora}"
ROOT="${AURORA_ROOT:-}"                       # only used for testing against a fake filesystem
CONF="${DEBLOAT_CONF:-$BASE/debloat.conf}"
BACKUP="$BASE/backup"
HIDDEN="$BASE/debloat-hidden.txt"
EMPTY="$BASE/empty"
HOOK="$ROOT/var/lib/webosbrew/init.d/aurora-debloat"

DEV_APPS="$ROOT/media/developer/apps/usr/palm/applications"
STORE_APPS="$ROOT/media/cryptofs/apps/usr/palm/applications"
SYS_APPS="$ROOT/usr/palm/applications $ROOT/mnt/otncabi/usr/palm/applications $ROOT/mnt/otycabi/usr/palm/applications"

# Never touched, whatever the list says. The core apps come from Glasshouse's PROTECTED_APP_IDS (MIT, see THIRD_PARTY_NOTICES.md):
# hiding the browser or AirPlay, for example, leaves launches that "succeed" and open nothing. The system shells are our additions.
protected() {
  case "$1" in
    com.aurora.*|org.webosbrew.*) return 0 ;;
    com.webos.app.home|com.palm.app.settings|com.webos.app.settings|com.webos.app.livetv) return 0 ;;
    com.webos.app.hdmi*|com.webos.app.externalinput*|com.webos.app.input*|inputcommon) return 0 ;;
    com.webos.app.container|container|com.webos.app.firstuse|firstuse|com.webos.app.eula|eula) return 0 ;;
    com.webos.app.webapphost|webapphost|airplay|com.webos.app.browser) return 0 ;;
    com.webos.app.screensaver|com.webos.app.notificationcenter|com.webos.app.starfish_flutter_systemui) return 0 ;;
  esac
  return 1
}
title_of() {
  node -e 'try{process.stdout.write(String(JSON.parse(require("fs").readFileSync(process.argv[1],"utf8")).title||""))}catch(e){}' "$1/appinfo.json"
}

# prints the folder of every installed (user) app whose id or title equals $1
find_user() {
  for parent in "$DEV_APPS" "$STORE_APPS"; do
    for dir in "$parent"/*; do
      [ -d "$dir" ] || continue
      id=${dir##*/}
      protected "$id" && continue
      if [ "$id" = "$1" ] || [ "$(title_of "$dir")" = "$1" ]; then echo "$dir"; fi
    done
  done
}
# prints the folder of every built-in app matching the name or pattern $1
find_builtin() {
  for parent in $SYS_APPS; do
    for dir in "$parent"/*; do
      [ -d "$dir" ] || continue
      id=${dir##*/}
      protected "$id" && continue
      case "$id" in
        $1|com.webos.app.$1|com.webos.$1) echo "$dir" ;;
      esac
    done
  done
}

# calls "$1 <list type> <folder>" for every match of the config file
each_match() {
  [ -f "$CONF" ] || { echo "no list at $CONF" >&2; exit 1; }
  tr -d '\r' < "$CONF" > /tmp/aurora-debloat.$$
  while read -r type value <&3; do
    case "$type" in
      user)    found=$(find_user "$value") ;;
      builtin) found=$(find_builtin "$value") ;;
      *) continue ;;
    esac
    if [ -z "$found" ]; then echo "  (not found: $type $value)"; continue; fi
    printf '%s\n' "$found" > /tmp/aurora-debloat-found.$$
    while read -r dir <&4; do "$1" "$type" "$dir"; done 4< /tmp/aurora-debloat-found.$$
  done 3< /tmp/aurora-debloat.$$
  rm -f /tmp/aurora-debloat.$$ /tmp/aurora-debloat-found.$$
}

show() {
  id=${2##*/}
  if [ "$1" = user ]; then echo "  UNINSTALL  $id  \"$(title_of "$2")\"  $2"
  else echo "  hide       $id  $2"; fi
}

uninstall() {
  dir=$1; id=${dir##*/}
  mkdir -p "$BACKUP"
  out="$BACKUP/$id.tar.gz"
  [ -e "$out" ] && out="$BACKUP/$id.$(date +%Y%m%d-%H%M%S).tar.gz"
  if ! tar -czf "$out" -C "${dir%/*}" "$id" || ! tar -tzf "$out" >/dev/null; then
    echo "  BACKUP FAILED, keeping $id"; rm -f "$out"; FAILED=1; return
  fi
  case "$dir" in
    "$DEV_APPS"/*) method=dev/remove ;;
    *) method=remove ;;
  esac
  reply=$(luna-send -w 60000 -n 1 "luna://com.webos.appInstallService/$method" "{\"id\":\"$id\"}" 2>&1)
  i=0
  while [ -d "$dir" ] && [ $i -lt "${DEBLOAT_WAIT:-30}" ]; do sleep 1; i=$((i + 1)); done
  if [ -d "$dir" ]; then echo "  UNINSTALL FAILED for $id: $reply"; FAILED=1
  else echo "  uninstalled $id (backup: $out)"; fi
}

hide() {
  mkdir -p "$EMPTY"
  if grep -q " $1 " /proc/mounts 2>/dev/null; then return 0; fi
  mount --bind "$EMPTY" "$1"
}

do_apply() {
  id=${2##*/}
  if [ "$1" = user ]; then uninstall "$2"; return; fi
  if grep -qxF "$2" "$HIDDEN" 2>/dev/null; then echo "  already hidden $id"; return; fi
  if hide "$2"; then echo "$2" >> "$HIDDEN"; echo "  hidden $id"
  else echo "  HIDE FAILED for $id"; FAILED=1; fi
}

case "${1:-plan}" in
  plan)
    echo "Plan only, nothing is changed:"
    each_match show
    ;;
  apply)
    if [ "${2:-}" != "--yes" ]; then
      echo "This uninstalls apps. Run 'debloat.sh plan' first, then 'debloat.sh apply --yes'."; exit 1
    fi
    mkdir -p "$BASE"
    rm -f "$BASE/debloat.off"
    FAILED=0
    each_match do_apply
    if [ -s "$HIDDEN" ]; then
      mkdir -p "${HOOK%/*}"
      printf '#!/bin/sh\nsh %s/debloat.sh boot\n' "$BASE" > "$HOOK"
      chmod +x "$HOOK"
    fi
    echo "Done. Reboot the TV and check that everything you use still works."
    exit $FAILED
    ;;
  boot)
    [ -e "$BASE/debloat.off" ] && exit 0
    [ -f "$HIDDEN" ] || exit 0
    while read -r dir <&3; do [ -d "$dir" ] && hide "$dir"; done 3< "$HIDDEN"
    exit 0
    ;;
  restore)
    if [ -f "$HIDDEN" ]; then
      while read -r dir <&3; do umount "$dir" 2>/dev/null; done 3< "$HIDDEN"
    fi
    rm -f "$HIDDEN" "$HOOK"
    echo "Built-in apps are un-hidden (reboot the TV to refresh the app list)."
    echo "Uninstalled apps are not put back automatically: reinstall them from the LG Content Store or Homebrew Channel."
    echo "Their app files are saved in $BACKUP (logins and app data are NOT included)."
    ;;
  *) echo "usage: debloat.sh [plan | apply --yes | restore]" >&2; exit 1 ;;
esac
