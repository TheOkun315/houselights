#!/bin/bash
# Tries the parts of the Android app that find HouseLights and read its QR code, on this Mac. With an address of this Mac it
# also times a whole network.
set -euo pipefail
cd "$(dirname "$0")"
home="${HOUSELIGHTS_ANDROID:-$HOME/.houselights-android}"
java="$home/jdk/Contents/Home/bin"
zxing="$home/zxing/core-3.5.4.jar"
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
"$java/javac" -cp "$zxing" -d "$out" src/com/theokun/houselights/Finder.java src/com/theokun/houselights/Code.java tests/*.java
"$java/java" -cp "$out" com.theokun.houselights.FinderTest "$@"
# The very codes that HouseLights draws, made as src/lib/screens/Remote.svelte makes them.
for address in http://192.168.1.20:7701 http://Sanctuary-Mac-mini.local:7701; do
  (cd .. && node -e 'const q = require("qrcode-generator")(0, "M"); q.addData(process.argv[1]); q.make();
    const n = q.getModuleCount(); for (let y = 0; y < n; y++) console.log([...Array(n).keys()].map((x) => +q.isDark(y, x)).join(""))' "$address") > "$out/code.txt"
  "$java/java" -Djava.awt.headless=true -cp "$out:$zxing" com.theokun.houselights.CodeTest "$out/code.txt" "$address"
done
