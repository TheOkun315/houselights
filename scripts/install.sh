#!/bin/bash
# Installs the build in dist/ into /Applications. A running LightUsher is closed first (it saves and quits without
# asking) and opened again afterwards. The lights hold their last look during the few seconds in between, but do not
# run this during a service: cues, fades and remote buttons pause meanwhile.
#
#   bash scripts/install.sh            (build first with scripts/package.sh)
set -euo pipefail
cd "$(dirname "$0")/.."
APP=/Applications/LightUsher.app
OLD=/Applications/HouseLights.app  # its name until 0.73.1
RUNS="^/Applications/(LightUsher|HouseLights)\.app/Contents/MacOS/houselights"
NEW=dist/LightUsher/LightUsher.app
[ -d "$NEW" ] || { echo "No build in dist/. Run: bash scripts/package.sh"; exit 1; }

running="$(pgrep -f "$RUNS" || true)"
if [ -n "$running" ]; then
  echo "Closing LightUsher..."
  kill -TERM $running
  for _ in $(seq 50); do
    pgrep -f "$RUNS" >/dev/null || break
    sleep 0.2
  done
  if pgrep -f "$RUNS" >/dev/null; then
    echo "LightUsher did not close. Quit it by hand, then run this again."
    exit 1
  fi
fi

ditto "$NEW" "$APP"
# There is one copy: the one from before the new name goes to the Trash.
if [ -d "$OLD" ]; then mv "$OLD" "$HOME/.Trash/HouseLights $(date +%Y%m%d-%H%M%S).app" && echo "The old HouseLights.app is in the Trash."; fi
echo "Installed $(defaults read "$APP/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo LightUsher)."
if [ -n "$running" ]; then
  open "$APP"
  echo "LightUsher is open again."
fi
