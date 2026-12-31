#!/bin/bash
# Builds dist/LightUsher.zip, for Apple Silicon Macs, and (when there is a shows/ folder) dist/LightUsher-church.zip
# with the church's own shows. A fresh copy of the source, without shows/, still builds the public zip.
# The panel programs are inside the app, so these are all a church Mac or a new touch panel needs.
set -euo pipefail
cd "$(dirname "$0")/.."

# Code signing (23 Dec): with the "HouseLights Code Signing" certificate in this Mac's keychain (self-signed, made once,
# a copy in ~/.houselights-keys), every build carries the same signature, so macOS remembers the microphone permission
# (Listen, Follow) from one version to the next. Without it (a fork, another Mac) the app is signed ad hoc as before.
if security find-identity -p codesigning 2>/dev/null | grep -q '"HouseLights Code Signing"'; then
  export APPLE_SIGNING_IDENTITY="HouseLights Code Signing"
fi

# Without this Mac's folder names in the app: Rust writes the place of every library it was built from into it.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$PWD=houselights --remap-path-prefix=$HOME=home"

# The help window's pages (static/help), from the tutorial, the volunteer guide and help/.
python3 scripts/help.py
python3 scripts/test_help.py

# Signed for updates inside the app when the signing key is here (~/.houselights-keys, made once; never in git).
KEY="$HOME/.houselights-keys/updater.key"
if [ -f "$KEY" ]; then
  TAURI_SIGNING_PRIVATE_KEY="$(cat "$KEY")" TAURI_SIGNING_PRIVATE_KEY_PASSWORD="" npm run tauri build
  python3 scripts/update-manifest.py
else
  echo "No update signing key: building without an update archive."
  npm run tauri build -- --config '{"bundle":{"createUpdaterArtifacts":false}}'
fi
folder=dist/LightUsher
rm -rf "$folder" dist/LightUsher.zip
mkdir -p "$folder"
ditto src-tauri/target/release/bundle/macos/LightUsher.app "$folder/LightUsher.app"
cp README.md CHANGELOG.md LICENSE THIRD_PARTY_NOTICES.md examples/church-start.json examples/demo-church.json "$folder/"
# The licences of what is built into the app and the panel programs (see THIRD_PARTY_NOTICES.md).
mkdir "$folder/Licences"
cp src-tauri/engine/assets/open-fixture-library-LICENSE.txt "$folder/Licences/Open Fixture Library.txt"
cp panel/firmware/tools/fonts/Inter-LICENSE.txt "$folder/Licences/Inter font.txt"
cp panel/firmware/tools/fonts/MaterialSymbols-LICENSE.txt "$folder/Licences/Material Symbols.txt"
cp hub/ZBOSS-LICENSE.txt "$folder/Licences/ZBOSS.txt"
cp examples/sample-service.json "$folder/Worship Service.json"
# The volunteer documents, printed by scripts/print-docs.sh, in English and Spanish.
mkdir "$folder/Guides"
cp docs/booth-card.pdf "$folder/Guides/Booth card.pdf"
cp docs/volunteer-guide.pdf "$folder/Guides/Volunteer guide.pdf"
cp docs/booth-card-es.pdf "$folder/Guides/Tarjeta de la cabina.pdf"
cp docs/booth-card-other-app.pdf "$folder/Guides/Back to the other lighting app.pdf"
cp docs/booth-card-other-app-es.pdf "$folder/Guides/Volver a la otra app de luces.pdf"
cp docs/volunteer-guide-es.pdf "$folder/Guides/Guía para voluntarios.pdf"
# A look-only check of the Mac before a service, to double-click.
cp scripts/ready-for-service.sh "$folder/Ready for service.command"
chmod +x "$folder/Ready for service.command"
# Files to try Import lights… with: the tutorial's lights as a spreadsheet, a QLC+ project and an MVR file.
mkdir "$folder/Import examples"
cp examples/import/tutorial-church.* "$folder/Import examples/"
# The step-by-step tutorial's shows (site/tutorial.html): made up, no PIN.
mkdir "$folder/Tutorial"
cp examples/tutorial/[0-9][0-9]-*.json "$folder/Tutorial/"
codesign --verify --deep --strict "$folder/LightUsher.app"
ditto -c -k --norsrc --noextattr --keepParent "$folder" dist/LightUsher.zip

# For the church Macs: the same, plus the church's own shows. These hold the web remote's PIN, so this one is for a
# flash drive, never for a download page. Without shows/ (a fresh copy of the source) there is no church zip at all,
# rather than one that would send a volunteer off rebuilding the patch.
rm -rf dist/church dist/LightUsher-church.zip
if ! ls shows/*.json >/dev/null 2>&1; then
  echo "Ready: dist/LightUsher.zip (no shows/ folder, so no church zip)"
  exit 0
fi
church=dist/church/LightUsher
mkdir -p "$church/Shows"
ditto "$folder" "$church"
# Every show, but not the light finder's helper copies (its untouched copy and the shows' backups stay at home).
for show in shows/*.json; do
  case "$show" in *.original.json|*.before-finder.json) continue ;; esac
  cp "$show" "$church/Shows/"
done
[ -f "shows/Light finder.json" ] && cp docs/light-finder.md "$church/Light finder.md"
ditto -c -k --norsrc --noextattr --keepParent "$church" dist/LightUsher-church.zip
rm -rf dist/church
echo "Ready: dist/LightUsher.zip (for anyone) and dist/LightUsher-church.zip (with the church's shows: flash drive only)"
