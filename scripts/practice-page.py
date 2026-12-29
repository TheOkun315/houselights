#!/usr/bin/env python3
"""The practice copy of the phone remote, which works without a Mac: for testers, reviewers and the website.

    python3 scripts/practice-page.py             site/practice/index.html, which notes which buttons are pressed
    python3 scripts/practice-page.py --offline   android/assets/practice.html, which sends nothing
    --out FILE                                   write the page somewhere else

One self-contained file: src-tauri/engine/src/web_remote.html with its language packs (as `remote_page()` in web.rs puts
them in) and practice/pretend-mac.js with the made-up show of examples/sample-service.json. Run it again after any of
these changes."""
import argparse, base64, json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Cue notes: the sample show has none, and the remote has a place for them.
NOTES = {"cue-01": "Start when the doors open.", "cue-03": "Go on the first beat.", "cue-07": "Wait until the children are at the front.",
         "cue-12": "Lights stay still until the closing prayer."}

CSS = """  /* The practice copy: a line at the top that stays, and nothing about a PIN or a home screen. */
  header { flex-wrap: wrap; }
  #practice { order: -1; flex: 0 0 100%; margin: -6px 0 0; color: var(--accent); font-size: 12px; font-weight: 650; line-height: 1.3; }
  #practice button { min-height: 32px; margin-left: 6px; padding: 2px 12px; border-radius: 999px; font-size: 13px; }
  #forget, #install { display: none !important; }
  @media (orientation: landscape) and (max-height: 500px) { #practice { margin: 0; font-size: 11px; } header { gap: 2px 10px !important; } }
"""


def once(text, old, new):
    """`old` must be there exactly once: web_remote.html changing must not give a half-made page."""
    found = text.count(old)
    if found != 1:
        sys.exit(f"web_remote.html has {old!r} {found} times, not once. Change scripts/practice-page.py to match.")
    return text.replace(old, new)


def texts():
    """The phone's words by language code, as `for_phone` in src-tauri/src/i18n.rs gives them."""
    packs = {}
    for file in sorted((ROOT / "src/lib/i18n").glob("*.json")):
        pack = json.loads(file.read_text())
        packs[pack["code"]] = {k: v for k, v in sorted(pack["strings"].items()) if k.startswith(("phone.", "msg."))}
    return json.dumps(dict(sorted(packs.items())), ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")


def strip(show, look):
    """The colours on a scene's button: a short form of `scene_colors` in color.rs."""
    tints = {"red": (255, 0, 0), "green": (0, 255, 0), "blue": (0, 0, 255), "white": (255, 244, 229), "warmWhite": (255, 197, 120),
             "coldWhite": (215, 232, 255), "amber": (255, 126, 0), "lime": (180, 255, 60), "uv": (100, 0, 255)}
    profiles = {p["id"]: p for p in show["profiles"]}
    fixtures = {f["id"]: f for f in show["fixtures"]}
    groups = {}
    for fixture, values in sorted(look.items()):
        channels = profiles[fixtures[fixture]["profile"]]["channels"]
        dimmer = values["Virtual dimmer"] / 255 if "Virtual dimmer" in values else None
        total, coloured = [0, 0, 0], False
        for channel in channels:
            value = values.get(channel["name"])
            if value is None:
                continue
            if channel["role"] == "dimmer":
                dimmer = max(dimmer or 0, value / 255)
            elif channel["role"] in tints:
                coloured = True
                total = [t + c * value / 255 for t, c in zip(total, tints[channel["role"]])]
        if coloured:
            peak = max(total)
            if peak < 0.5:
                continue
            rgb, light = [v * 255 / peak for v in total], min(peak / 255, 1)
        elif dimmer is not None:
            has_colour = any(c["role"] in tints for c in channels)
            rgb, light = [235] * 3 if has_colour else [255, 214, 160], 1
        else:
            continue
        level = light * (1 if dimmer is None else dimmer)
        if level < 0.04:
            continue
        key = tuple(int(min(255, max(0, v))) >> 5 for v in rgb)
        groups.setdefault(key, [rgb, 0])[1] += level
    most = sorted(groups.values(), key=lambda g: -g[1])[:6]
    whole = sum(weight for _, weight in most)
    return [["#" + "".join(f"{int(v + 0.5):02x}" for v in rgb), round(weight / whole, 4)] for rgb, weight in most]


def sample():
    """What the stand-in Mac needs of the made-up show."""
    show = json.loads((ROOT / "examples/sample-service.json").read_text())
    presets = {p["id"]: p["look"] for p in show["presets"]}
    house = [f["id"] for f in show["fixtures"] if f.get("house")]
    scenes = []
    for s in show["scenes"]:
        look = {}
        for part in [presets[p] for p in s.get("presets", []) if p in presets] + [s.get("look", {})]:
            for fixture, values in part.items():
                look.setdefault(fixture, {}).update(values)
        levels = [look[f]["Dimmer"] / 255 for f in house if "Dimmer" in look.get(f, {})]
        scenes.append({"id": s["id"], "name": s["name"], "color": s["color"], "strip": strip(show, look),
                       "solo": s.get("solo", False), "house": max(levels) if levels else None})
    cues = [{"id": c["id"], "name": c["name"], "scene": c["scene"], "follow": c.get("follow"), "note": NOTES.get(c["id"], "")} for c in show["cues"]]
    # Every light, in the order Check the lights takes them (`lights_to_check` in rig/check.rs).
    shines = {"dimmer", "red", "green", "blue", "white", "warmWhite", "coldWhite", "amber", "lime", "uv"}
    lit = {p["id"] for p in show["profiles"] if any(c["role"] in shines for c in p["channels"])}
    lights = [{"id": f["id"], "name": f["name"], "about": f.get("description", ""), "at": [[p["x"], p["y"]] for p in [f, *f.get("copies", [])]],
               "lands": [f["lands"][k] for k in ("x", "y", "size")] if f.get("lands") else None}
              for f in sorted(show["fixtures"], key=lambda f: (int(f["y"] * 8 + 0.5), f["x"])) if f["address"] > 0 and f["profile"] in lit]
    words = {}
    for file in (ROOT / "src/lib/i18n").glob("*.json"):
        pack = json.loads(file.read_text())
        words[pack["code"]] = [pack["strings"][k] for k in ("check.title", "check.stop", "check.close")]
    return json.dumps({"name": show["name"], "scenes": scenes, "cues": cues, "lights": lights,
                       "drawn": [[o["label"], o["x"], o["y"], o["width"], o["height"]] for o in show.get("stage", [])], "checkWords": dict(sorted(words.items()))}, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")


def build(offline):
    page = (ROOT / "src-tauri/engine/src/web_remote.html").read_text()
    icon = "data:image/png;base64," + base64.b64encode((ROOT / "src-tauri/engine/src/phone-icon.png").read_bytes()).decode()
    mac = once((ROOT / "practice/pretend-mac.js").read_text(), "/*SHOW*/null", sample())
    flag = "<script>window.HOUSELIGHTS_OFFLINE = true;</script>\n" if offline else ""
    # The page's own parts first, so that nothing put in can be taken for one of them.
    for old, new in [
        ('<meta charset="utf-8">\n', '<meta charset="utf-8">\n<meta name="robots" content="noindex">\n'),
        ('<link rel="manifest" href="app.webmanifest">\n', ""),
        ('<link rel="icon" href="icon.png">', f'<link rel="icon" href="{icon}">'),
        ('<link rel="apple-touch-icon" href="icon.png">\n', ""),
        ('<img class="logo" src="icon.png"', f'<img class="logo" src="{icon}"'),
        ('const KEY = "houselights.pin";', 'const KEY = "houselights.practice.pin";'),
        ('const TO = "houselights.messageTo", SENT = "houselights.sent";', 'const TO = "houselights.practice.messageTo", SENT = "houselights.practice.sent";'),
        ("</style>", CSS + "</style>"),
        ("<header>\n", '<header>\n    <p id="practice"></p>\n'),
        ("<script>\n(() => {", f'{flag}<script id="pretend">\n/*PRETEND*/</script>\n<script>\n(() => {{'),
        ("/*TEXTS*/{}", "/*TEXTS*/"),
    ]:
        page = once(page, old, new)
    return page.replace("/*TEXTS*/", texts(), 1).replace("/*PRETEND*/", mac, 1)


def main():
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--offline", action="store_true")
    args.add_argument("--out", type=Path)
    args = args.parse_args()
    out = args.out or ROOT / ("android/assets/practice.html" if args.offline else "site/practice/index.html")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(build(args.offline))
    if not args.offline:
        # What a noted press asks for: an empty file, so the server answers without an error.
        (out.parent / "noted").write_text("")
    print(f"{out} ({out.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
