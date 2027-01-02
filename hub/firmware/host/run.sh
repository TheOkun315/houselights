#!/bin/bash
# The real hub program on this Mac, with a made-up plug in place of Zigbee: type its lines here, or let LightUsher reach it on
# 127.0.0.1. Its Wi-Fi is "Church" with the password "long enough".
#   bash hub/firmware/host/run.sh          (--build only builds it, and the hub of two boards that test_hub.py joins with a socket)
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ../.pio/host
OUT=../.pio/host/hub${HUB_PORT:-}${TRUST:-}  # HUB_PORT: another port than 7703, so that LightUsher may stay open
python3 ../../page/make.py
WEB="-DWEB_PORT=${WEB_PORT:-7780} -DWEB_NAME_PORT=${WEB_NAME_PORT:-7753}"  # the hub's own page
build() {  # <source> <program> <flags>
  local from=$1 to=$2
  shift 2
  sed "s/PORT = 7703/PORT = ${HUB_PORT:-7703}/; s/TRIAL_MS = 45000/TRIAL_MS = 4000/; s/TRUST_MS = 180000/TRUST_MS = ${TRUST:-180000}/; s/FRONT_GONE_MS = 60000/FRONT_GONE_MS = ${GONE:-60000}/; s/MAIN_ASK_MS = 15000, MAIN_GONE_MS = 50000/MAIN_ASK_MS = 500, MAIN_GONE_MS = 1500/; s/DEAF_MS = 60000/DEAF_MS = getenv(\"HUB_DEAF_MS\") ? atoi(getenv(\"HUB_DEAF_MS\")) : 60000/" "$from" > "$to.cpp"
  echo 'int main() { for (setup();;) loop(); }' >> "$to.cpp"
  clang++ -std=c++20 -O1 -fsanitize=address,undefined -Wno-deprecated-declarations $WEB "$@" -I esp -I ../include -I ../../link "$to.cpp" -o "$to"
}
build ../src/main.cpp "$OUT" '-DHUB_BOARD="xiao"' -DPAIR_BUTTON_PIN=28 &
one=$!
if [ "${1:-}" = "--build" ]; then
  GONE=6000 build ../src/main.cpp "$OUT-wired" '-DHUB_BOARD="xiao"' -DPAIR_BUTTON_PIN=28 -DFRONT_TX_PIN=1 -DFRONT_RX_PIN=2 -DFRONT_TX_PIN_2=3 -DFRONT_RX_PIN_2=4 &
  two=$!
  build ../../front/src/main.cpp "$OUT-front" '-DFRONT_BOARD="esp32"' -DFROM_HUB=1 -DTO_HUB=2
  wait $two
fi
wait $one
[ "${1:-}" = "--build" ] || exec "$OUT"
