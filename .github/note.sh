#!/bin/bash
# Runs a command. When it fails, what went wrong stands beside the run as a note, which everyone can read; the log needs a sign-in.
LOG=$(mktemp)
if "$@" > "$LOG" 2>&1; then tail -n 6 "$LOG"; exit 0; fi
cat "$LOG"
NOTE=$(grep -A14 -m3 -E '^error|panicked|FAILED|cannot|not found|No such file' "$LOG" | cut -c1-400 | tail -n 45)
[ -n "$NOTE" ] || NOTE=$(tail -n 25 "$LOG" | cut -c1-400)
printf '::error title=%s::%s\n' "$(printf '%s' "$*" | tr ':,\n' '   ' | cut -c1-80)" "$(printf '%s' "$NOTE" | sed 's/%/%25/g' | awk '{printf "%s%%0A", $0}')"
exit 1
