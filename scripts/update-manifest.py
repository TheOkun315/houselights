"""Writes dist/updates/: the signed app archive and latest.json, which HouseLights reads to offer an update.
The notes are this version's section of CHANGELOG.md. Run by package.sh after a signed build."""
import json, re, shutil, sys
from datetime import datetime, timezone
from pathlib import Path

root = Path(__file__).resolve().parent.parent
conf = json.loads((root / "src-tauri/tauri.conf.json").read_text())
version = conf["version"]
endpoint = conf["plugins"]["updater"]["endpoints"][0]
folder_url = endpoint.rsplit("/", 1)[0]
bundle = root / "src-tauri/target/release/bundle/macos"
archive, signature = bundle / "HouseLights.app.tar.gz", bundle / "HouseLights.app.tar.gz.sig"
if not archive.exists() or not signature.exists():
    sys.exit("No signed update archive: is the key in ~/.houselights-keys?")

text = (root / "CHANGELOG.md").read_text()
section = re.search(rf"^## {re.escape(version)}\b.*?\n(.*?)(?=^## |\Z)", text, re.S | re.M)
notes = section.group(1).strip() if section else f"HouseLights {version}"

out = root / "dist/updates"
shutil.rmtree(out, ignore_errors=True)
out.mkdir(parents=True)
name = f"HouseLights-{version}.app.tar.gz"
shutil.copy(archive, out / name)
manifest = {
    "version": version,
    "notes": notes,
    "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "platforms": {"darwin-aarch64": {"signature": signature.read_text().strip(), "url": f"{folder_url}/{name}"}},
}
(out / "latest.json").write_text(json.dumps(manifest, indent=2))
print(f"Update {version}: dist/updates/{name} and latest.json")
