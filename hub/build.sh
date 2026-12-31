#!/bin/bash
# Builds the hub program for the XIAO ESP32-C5 and puts it where LightUsher takes it from (hub/prebuilt).
# After changing the program, raise VERSION in main.cpp and HUB_PROGRAM in src-tauri/engine/src/hubs.rs first.
set -euo pipefail
cd "$(dirname "$0")"
"${PIO:-$HOME/.platformio/penv/bin/pio}" run -d firmware -e xiao
BUILT=firmware/.pio/build/xiao
cp $BUILT/firmware.bin prebuilt/xiao-update.bin
# For a new board: the loader (0x2000), the memory layout (0x8000) and the start note (0xe000), up to where the program begins.
tail -c +$((0x2000 + 1)) $BUILT/firmware.factory.bin | head -c $((0x10000 - 0x2000)) > prebuilt/xiao-start.bin
