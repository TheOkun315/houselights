#!/bin/bash
# Ready for service? A quick look at the church Mac before people arrive. It only looks: it changes nothing, opens no
# device and sends nothing to the lights.   bash scripts/ready-for-service.sh
# The download has it as "Ready for service.command": double-click it (the first time, Control-click › Open).
set -uo pipefail
ok=0; warn=0
good() { printf '  \033[32m✓\033[0m %s\n' "$1"; ok=$((ok + 1)); }
bad() { printf '  \033[33m!\033[0m %s\n' "$1"; warn=$((warn + 1)); }

echo "Ready for service?"

# LightUsher itself.
app=/Applications/LightUsher.app
if [ -d "$app" ]; then
  version=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$app/Contents/Info.plist" 2>/dev/null)
  if pgrep -xq houselights; then good "LightUsher $version is running"; else bad "LightUsher $version is installed but not open: open it"; fi
else
  bad "LightUsher is not in Applications"
fi

# Nothing else may hold the DMX interface or the panels.
if pgrep -xq Lightkey || pgrep -xq qlcplus; then bad "Another lighting app is open: quit it, since only one app can use the DMXking"; else good "No other lighting app is open"; fi
if pgrep -xq olad; then bad "A DMX service (olad) from another lighting app is still running: restart the Mac to clear it"; else good "No other app's DMX service (olad) is running"; fi
if launchctl list 2>/dev/null | grep -q lightkeypanel; then
  bad "A separate touch panel helper is installed and may take the USB panels: stop it (see the service checklist, step 2)"
else
  good "No separate touch panel helper is running"
fi

# The DMX interface, from the Mac's list of USB devices (only read).
usb=$(system_profiler SPUSBDataType 2>/dev/null)
if grep -qiE "dmxking|ultradmx|enttec|dmx usb pro" <<<"$usb"; then good "A DMX interface is plugged in"; else bad "No DMXking found on USB: check its cable"; fi

# Power and room to save.
if pmset -g batt 2>/dev/null | grep -q "AC Power"; then good "The Mac is on power"; else bad "The Mac is on battery: plug in its charger"; fi
free=$(df -g / 2>/dev/null | awk 'NR == 2 {print $4}')
if [ -n "$free" ] && [ "$free" -ge 2 ]; then good "${free} GB free on the disk"; else bad "Less than 2 GB free on the disk: LightUsher may not be able to save"; fi

# The phone remote and OSC, if they are on.
if curl -s -o /dev/null -m 2 http://127.0.0.1:7701/; then good "The phone remote is answering on port 7701"; else bad "The phone remote is not answering on port 7701 (fine if it is off)"; fi
if lsof -nP -iUDP:7700 2>/dev/null | grep -qi "^housel"; then good "OSC is listening on port 7700"; else bad "OSC is not listening on port 7700 (fine if it is off)"; fi

echo
if [ "$warn" = 0 ]; then echo "All $ok checks look good."; else echo "$ok good, $warn to look at (marked !)."; fi
echo "Then try each scene, GO through the cues, and check that Panic brings up the house lights."
