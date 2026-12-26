#!/bin/bash
# Installs the build in dist/ into /Applications. A running HouseLights is closed first (it saves and quits without
# asking) and opened again afterwards. The lights hold their last look during the few seconds in between, but do not
# run this during a service: cues, fades and remote buttons pause meanwhile.
#
#   bash scripts/install.sh            (build first with scripts/package.sh)
set -euo pipefail
cd "$(dirname "$0")/.."
APP=/Applications/HouseLights.app
NEW=dist/HouseLights/HouseLights.app
[ -d "$NEW" ] || { echo "No build in dist/. Run: bash scripts/package.sh"; exit 1; }

running="$(pgrep -f "^$APP/Contents/MacOS/houselights" || true)"
if [ -n "$running" ]; then
  echo "Closing HouseLights..."
  kill -TERM $running
  for _ in $(seq 50); do
    pgrep -f "^$APP/Contents/MacOS/houselights" >/dev/null || break
    sleep 0.2
  done
  if pgrep -f "^$APP/Contents/MacOS/houselights" >/dev/null; then
    echo "HouseLights did not close. Quit it by hand, then run this again."
    exit 1
  fi
fi

ditto "$NEW" "$APP"
echo "Installed $(defaults read "$APP/Contents/Info" CFBundleShortVersionString 2>/dev/null || echo HouseLights)."
if [ -n "$running" ]; then
  open "$APP"
  echo "HouseLights is open again."
fi
