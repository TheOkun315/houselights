#!/bin/bash
# Builds the hub's programs and puts them where LightUsher takes them from (hub/prebuilt): for the XIAO ESP32-C5 and the ESP32-C6
# "Super Mini", and for the board that does the Wi-Fi of a hub of two boards.
# After changing one, raise VERSION in its main.cpp and HUB_PROGRAM or FRONT_PROGRAM in src-tauri/engine/src/hubs.rs first.
set -euo pipefail
cd "$(dirname "$0")"
PIO="${PIO:-$HOME/.platformio/penv/bin/pio}"
python3 page/make.py
"$PIO" run -d firmware -e xiao -e c6mini &
hub=$!
"$PIO" run -d front -e esp32 -e c3
wait $hub
BUILT=firmware/.pio/build/xiao
cp $BUILT/firmware.bin prebuilt/xiao-update.bin
# For a new board: the loader (0x2000), the memory layout (0x8000) and the start note (0xe000), up to where the program begins.
dd if=$BUILT/firmware.factory.bin of=prebuilt/xiao-start.bin bs=4096 skip=2 count=14 2>/dev/null
cp firmware/.pio/build/c6mini/firmware.bin prebuilt/c6mini-update.bin
dd if=firmware/.pio/build/c6mini/firmware.factory.bin of=prebuilt/c6mini-start.bin bs=4096 count=16 2>/dev/null  # a C6 begins at 0
for board in esp32 c3; do cp front/.pio/build/$board/firmware.bin prebuilt/front-$board-update.bin; done
# The same for theirs: an ESP32 begins at 0x1000, a C3 at 0.
dd if=front/.pio/build/esp32/firmware.factory.bin of=prebuilt/front-esp32-start.bin bs=4096 skip=1 count=15 2>/dev/null
dd if=front/.pio/build/c3/firmware.factory.bin of=prebuilt/front-c3-start.bin bs=4096 count=16 2>/dev/null
