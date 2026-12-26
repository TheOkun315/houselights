#!/bin/bash
# Opens the made-up "Worship Service" show (examples/sample-service.json) in the installed HouseLights, for taking the
# download page's pictures, and puts your own show back afterwards, exactly as it was.
#
#   bash scripts/sample-show.sh load [show.json]   closes HouseLights, keeps your show aside, opens the sample show
#                                                  (or the show given, such as a light finder)
#   bash scripts/sample-show.sh restore            closes HouseLights, puts your show back, opens it again. A show
#                                                  other than the sample is first saved, with every change made while
#                                                  it was open, as "<its name> (arranged).json" beside it.
#
# Not during a service or a rehearsal: HouseLights closes for a few seconds each time, and touch panels show the
# sample show's buttons while it is open. Your show's backups are set aside too, so they come back as they were.
# Nothing is sent to the lights until someone presses something.
# The sample show keeps your web remote's PIN while it is open (so phones and panels keep working); the PIN is only
# ever in HouseLights' own folder, never in examples/.
set -euo pipefail
cd "$(dirname "$0")/.."
APP=/Applications/HouseLights.app
DATA="$HOME/Library/Application Support/com.houselights.desktop"
KEPT="$DATA/before-sample-show"
FILES=(show.json show.last-good.json files.json state.json)

close_app() {
  local running
  running="$(pgrep -f "^$APP/Contents/MacOS/houselights" || true)"
  [ -n "$running" ] || return 0
  echo "Closing HouseLights..."
  kill -TERM $running
  for _ in $(seq 50); do
    pgrep -f "^$APP/Contents/MacOS/houselights" >/dev/null || return 0
    sleep 0.2
  done
  echo "HouseLights did not close. Quit it by hand, then run this again."
  exit 1
}

case "${1:-}" in
  load)
    [ -e "$KEPT" ] && { echo "The sample show is already open (your show is in $KEPT). Run: $0 restore"; exit 1; }
    [ -f "$DATA/show.json" ] || { echo "No HouseLights show found in $DATA."; exit 1; }
    close_app
    mkdir "$KEPT"
    for f in "${FILES[@]}"; do [ -e "$DATA/$f" ] && cp -p "$DATA/$f" "$KEPT/"; done
    # Opening a show backs up the one it replaces, and only the newest 30 backups are kept: without this, a few
    # load/restore rounds push the real show's older backups out (found 23 Dec).
    [ -d "$DATA/backups" ] && cp -Rp "$DATA/backups" "$KEPT/backups"
    SOURCE="${2:-examples/sample-service.json}"
    [ -f "$SOURCE" ] || { rm -rf "$KEPT"; echo "No such show: $SOURCE"; exit 1; }
    python3 - "$DATA" "$SOURCE" <<'EOF'
import json, sys, os
data, source = sys.argv[1], sys.argv[2]
sample = json.load(open(source))
mine = json.load(open(os.path.join(data, "show.json")))
sample["web"] = mine.get("web", sample["web"])  # same PIN and port while it is open
name = os.path.splitext(os.path.basename(source))[0] if source != "examples/sample-service.json" else "Worship Service"
open(os.path.join(data, "before-sample-show", "source"), "w").write(os.path.abspath(source))
for path in (os.path.join(data, "show.json"), os.path.join(data, "before-sample-show", name + ".json")):
    json.dump(sample, open(path, "w"), indent=2, ensure_ascii=False)
files = json.load(open(os.path.join(data, "files.json"))) if os.path.exists(os.path.join(data, "files.json")) else {}
# Its file is a copy kept beside your show and removed by restore, so Save never writes the PIN into examples/.
files["path"] = os.path.join(data, "before-sample-show", name + ".json")
json.dump(files, open(os.path.join(data, "files.json"), "w"), indent=2)
EOF
    rm -f "$DATA/state.json" "$DATA/show.last-good.json"
    open "$APP"
    echo "Sample show open. When done: bash scripts/sample-show.sh restore"
    ;;
  restore)
    [ -d "$KEPT" ] || { echo "Nothing to restore: the sample show is not open."; exit 1; }
    close_app
    source="$(cat "$KEPT/source" 2>/dev/null || true)"
    if [ -n "$source" ] && [ "$source" != "$PWD/examples/sample-service.json" ]; then
      arranged="${source%.json} (arranged).json"
      cp "$DATA/show.json" "$arranged"
      echo "Kept what you changed in $(basename "$source") as: $arranged"
    fi
    rm -f "$DATA/state.json" "$DATA/show.last-good.json"
    for f in "${FILES[@]}"; do [ -e "$KEPT/$f" ] && cp -p "$KEPT/$f" "$DATA/"; done
    if [ -d "$KEPT/backups" ]; then rm -rf "$DATA/backups"; cp -Rp "$KEPT/backups" "$DATA/backups"; fi
    rm -rf "$KEPT"
    open "$APP"
    echo "Your show is back."
    ;;
  *) echo "Usage: bash scripts/sample-show.sh load | restore"; exit 1 ;;
esac
