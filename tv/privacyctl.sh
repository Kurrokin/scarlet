#!/bin/sh
# privacyctl.sh - control Aurora's privacy features from the TV's shell (over ssh, as root).
#   privacyctl.sh status                  everything, as JSON
#   privacyctl.sh adblock ads|off         ad & telemetry blocker
#   privacyctl.sh acr off|on              screen recognition: Live Plus and the consent flags the ACR client reads
#   privacyctl.sh limit-ads on|off        limit ad tracking
#   privacyctl.sh lg-setting <id> on|off  one of LG's ad / upload settings (ids are in "status")
#   privacyctl.sh service <id> on|off     a background service (list them: node /media/developer/aurora/services.js list)
#   privacyctl.sh lockdown --yes          switch off everything that tracks you, leaving voice and the Content Store alone
URL=http://127.0.0.1:7777/privacy
post() { curl -s -m 60 -X POST -H 'Content-Type: application/json' -d "$1" "$URL"; echo; }
bool() { [ "$1" = "on" ] && echo true || echo false; }
case "$1" in
  status)     curl -s -m 30 "$URL"; echo ;;
  adblock)    post "{\"action\":\"adblock\",\"mode\":\"$2\"}" ;;
  acr)        post "{\"action\":\"acr\",\"on\":$(bool "$2")}" ;;
  limit-ads)  post "{\"action\":\"limitAdTracking\",\"on\":$(bool "$2")}" ;;
  lg-setting) post "{\"action\":\"lgSetting\",\"id\":\"$2\",\"on\":$(bool "$3")}" ;;
  service)    post "{\"action\":\"service\",\"id\":\"$2\",\"on\":$(bool "$3")}" ;;
  lockdown)
    if [ "$2" != "--yes" ]; then
      echo "This turns the ad & telemetry blocker on and switches off screen recognition, personalised ads,"
      echo "ad tracking, LG's on-screen ads, diagnostics uploads and the telemetry services."
      echo "It changes LG's agreement records on the TV. Run: privacyctl.sh lockdown --yes"
      exit 1
    fi
    post '{"action":"lockdown"}' ;;
  *) sed -n '2,10p' "$0"; exit 1 ;;
esac
