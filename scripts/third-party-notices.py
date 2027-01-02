#!/usr/bin/env python3
"""Writes THIRD_PARTY_NOTICES.md: the open-source pieces LightUsher is built from, with their licences.
Run again after adding or updating a dependency:  python3 scripts/third-party-notices.py   (needs cargo and npm installed)"""
import collections, json, os, subprocess

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OWN = {"houselights", "houselights-engine"}

meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1"], cwd=os.path.join(ROOT, "src-tauri"),
                                 capture_output=True, text=True, check=True).stdout)
crates = collections.defaultdict(set)
for p in meta["packages"]:
    if p["name"] in OWN:
        continue
    licence = (p.get("license") or "see the crate").replace("/", " OR ")
    crates[licence].add(f"{p['name']} {p['version']}")


def npm(name):
    with open(os.path.join(ROOT, "node_modules", name, "package.json")) as f:
        j = json.load(f)
    return j["name"], j["version"], j.get("license", "see the package")


window = [npm(n) for n in ["@tauri-apps/api", "qrcode-generator", "svelte", "@sveltejs/kit"]]

out = ["# Third-party notices", "",
       "LightUsher is free software under the GNU GPL v3 or later (see `LICENSE`). It is built from the open-source work below, each under its own",
       "licence. Made by `scripts/third-party-notices.py`; run it again after changing a dependency.", "",
       "## Data and fonts", "",
       "- **Open Fixture Library** (open-fixture-library.org): the built-in fixture library "
       "(`src-tauri/engine/assets/open-fixture-library.zip`), MIT License.",
       "- **GeoNames** (www.geonames.org): the towns that Building's set times search (`src-tauri/engine/assets/towns.zip`, made smaller by `scripts/towns.ts`), Creative Commons Attribution 4.0 (creativecommons.org/licenses/by/4.0).
- **Inter** (rsms/inter), the touch panels' typeface: SIL Open Font License 1.1, "
       "see `panel/firmware/tools/fonts/Inter-LICENSE.txt`.",
       "- **Material Symbols Rounded** (Google), a subset for the panels' icons: Apache License 2.0, "
       "see `panel/firmware/tools/fonts/MaterialSymbols-LICENSE.txt`.", "",
       "## Touch panel program (panel/firmware)", "",
       "- **Arduino core for the ESP32** (espressif/arduino-esp32, through pioarduino's PlatformIO platform): "
       "LGPL 2.1 or later. The panel program is built from source in `panel/firmware` with PlatformIO, so anyone "
       "can rebuild it against a changed copy of the core, as the LGPL asks.",
       "- **ESP-IDF** (Espressif) libraries used by that core: Apache License 2.0.",
       "- **LovyanGFX 1.3.1** (lovyan03): MIT and BSD 2-Clause.",
       "- **Adafruit GFX** 5x7 letters (Adafruit Industries), on the building hub's screen: BSD.",
       "- **ZBOSS** (DSR Corporation and Espressif), the Zigbee stack in the building hub's program (`hub/firmware`, built the "
       "same way as the panels'): see `hub/ZBOSS-LICENSE.txt`.", "",
       "## The Android app (android)", "",
       "- **ZXing core 3.5.4** (github.com/zxing/zxing), which reads the QR code: Apache License 2.0, see `android/assets/ZXing-LICENSE.txt`.", "",
       "## The window (front end)", ""]
out += [f"- {n} {v}: {l}" for n, v, l in window]
out += ["", "Also used to build it, not shipped: Vite, TypeScript, svelte-check and the Tauri CLI (MIT or Apache 2.0).", "",
        "## The app and engine (Rust crates)", "",
        f"{sum(len(v) for v in crates.values())} crates, grouped by licence:", ""]
for licence in sorted(crates, key=lambda l: (-len(crates[l]), l)):
    out += [f"### {licence}", "", ", ".join(sorted(crates[licence], key=str.lower)), ""]
with open(os.path.join(ROOT, "THIRD_PARTY_NOTICES.md"), "w") as f:
    f.write("\n".join(out))
print(f"THIRD_PARTY_NOTICES.md: {sum(len(v) for v in crates.values())} crates, {len(crates)} licences")
