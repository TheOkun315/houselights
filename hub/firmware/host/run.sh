#!/bin/bash
# The real hub program on this Mac, with a made-up plug in place of Zigbee: type its lines here, or let HouseLights reach it on
# 127.0.0.1. Its Wi-Fi is "Church" with the password "long enough".
#   bash hub/firmware/host/run.sh          (--build only builds it)
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../.pio/host
OUT=../.pio/host/hub${TRUST:-}
[ -n "${TRUST:-}" ] && sed "s/TRUST_MS = 180000/TRUST_MS = $TRUST/" ../src/main.cpp > "$OUT.cpp" || cp ../src/main.cpp "$OUT.cpp"
echo 'int main() { for (setup();;) loop(); }' >> "$OUT.cpp"
clang++ -std=c++20 -O1 -fsanitize=address,undefined -Wno-deprecated-declarations -DHUB_BOARD='"xiao"' -I esp -I ../include "$OUT.cpp" -o "$OUT"
[ "${1:-}" = "--build" ] || exec "$OUT"
