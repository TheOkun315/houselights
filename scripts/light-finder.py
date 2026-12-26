#!/usr/bin/env python3
"""Find which light is which, from a phone, fix the show's lights in one place, and copy the fixes into your shows.

  python3 scripts/light-finder.py make <show.json> <finder.json> [--skip TEXT | --together TEXT]
      Makes a "Light finder" show from a show: the same lights, universes, addresses, stage plan and groups, with one
      button per light, in universe and address order ("20 · P2", "2/1 · Hall" on universe 2), that makes that light
      breathe in white (a breath every 0.5 s) and turns the previous one off, plus "All off". Lights whose device type or name contains TEXT
      (for example --skip "House Lights") get no button of their own; one "<TEXT> on" button turns them all on and
      stays on while you step through the others. With --together TEXT instead, those lights get that same
      "<TEXT> on" button and also a breathing button each, to tell apart lights that share a device type. No cues, macros or MIDI notes, so nothing else can start. It keeps
      the show's web remote settings (and so its PIN: keep the file off the web), so phones work as usual.
      An untouched copy is kept beside it as the hidden file ".<finder>.original.json" (hidden so that it is never
      opened and edited by mistake); leave it there.

  Then open the finder in HouseLights (File › Open Show…) and fix whatever is wrong, as in any show:
      Stage: where each light hangs, its symbol, copies and dots, and the plan's labelled areas (pulpit, seating…).
      Patch: names, descriptions, House light and Master ticks, a wrong address or universe, a wrong device type,
             lights that were missing.
      Stage or Patch: groups.
  Save it (⌘S).

  python3 scripts/light-finder.py apply [--dry-run] <finder.json> <show.json> [<show.json> ...]
      Copies what you changed in the finder (compared with its hidden ".<finder>.original.json") into each show, and nothing
      else: every other light, scene, preset and setting in the show stays as it was. Lights are matched by id, or,
      for a show made separately, by the universe, address and device type they had when the finder was made.
      A changed address, universe or device type is only copied when the new channels are free in that show; lights
      added in the finder are added when their channels are free; lights removed in the finder are only listed.
      --dry-run shows what would change and writes nothing. Otherwise each show is kept first as
      the hidden file ".<show>.before-finder.json" beside it (hidden, so File › Open never offers it). Close HouseLights (or do not have that show open) while applying, then open the
      show again with File › Open Recent.
"""
import copy, json, os, shutil, sys

# Seconds per breath. Sam found 0.5 s easier to spot than 3 s (22 Dec).
BREATH = 0.5

LIGHT = {"dimmer": 255, "red": 255, "green": 255, "blue": 255, "white": 255, "coldWhite": 255, "warmWhite": 255,
         "switch": 255}  # no amber: plain white, not warm
VIRTUAL_DIMMER = "Virtual dimmer"
# What a light can have changed in the finder. LOOKS only changes how it is drawn and named; PATCH moves its channels.
LOOKS = ("name", "description", "x", "y", "shape", "upright", "dots", "copies", "house", "followsMaster")
PATCH = ("address", "universe", "profile")
DEFAULTS = {"universe": 1, "description": "", "copies": [], "upright": False, "house": False, "followsMaster": True}


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def save(path, show):
    with open(path, "w", encoding="utf-8") as f:
        json.dump(show, f, indent=2, ensure_ascii=False)
        f.write("\n")


def get(light, key):
    return light.get(key, DEFAULTS.get(key))


def where(light):
    u = get(light, "universe")
    return f"{light['address']}" if u == 1 else f"{u}/{light['address']}"


def make(source, out, skip="", each=False):
    show = load(source)
    profiles = {p["id"]: p for p in show["profiles"]}
    lights = sorted(show["fixtures"], key=lambda f: (get(f, "universe"), f["address"]))

    def full(f):
        channels = profiles[f["profile"]]["channels"]
        look = {c["name"]: LIGHT.get(c["role"], 0) for c in channels}
        if not any(c["role"] in ("dimmer", "switch") for c in channels):
            look[VIRTUAL_DIMMER] = 255
        return look

    def skipped(f):
        return bool(skip) and (skip.lower() in profiles[f["profile"]]["name"].lower() or skip.lower() in f["name"].lower())

    scenes = [{"id": "find-all-off", "name": "All off", "color": "#555a60", "fade": 0.0, "fadeOut": 0.0, "solo": True,
               "presets": [], "effects": [], "look": {}}]
    left_out = [f for f in lights if skipped(f)]
    if left_out:
        scenes.append({"id": "find-skipped-on", "name": f"{skip} on", "color": "#ffb84d", "fade": 1.0, "fadeOut": 1.0,
                       "solo": False, "presets": [], "effects": [], "look": {f["id"]: full(f) for f in left_out}})
    effects = []
    for f in lights:
        if skipped(f) and not each:
            continue
        effects.append({"id": f"breathe-{f['id']}", "name": f"Breathe {f['name']}", "color": "#e8ecf2", "kind": "pulse",
                        "target": {"fixture": f["id"]}, "speed": BREATH, "spread": 0.0, "depth": 0.8})
        scenes.append({"id": f"find-{f['id']}", "name": f"{where(f)} · {f['name']}", "color": "#e8ecf2", "fade": 0.0,
                       "fadeOut": 0.0, "solo": True, "presets": [], "effects": [f"breathe-{f['id']}"],
                       "look": {f["id"]: full(f)}})
    show.update(name="Light finder", scenes=scenes, cues=[], macros=[], effects=effects, presets=[])
    show.setdefault("midi", {})["mappings"] = []
    ids = [s["id"] for s in scenes]
    show["panel"] = {**show.get("panel", {}), "enabled": True, "booth": ids[:36], "scenes": ids[:12]}
    save(out, show)
    stem = out[:-5] if out.endswith(".json") else out
    folder, name = os.path.split(stem)
    old = os.path.join(folder, name + ".original.json")
    if os.path.exists(old):
        os.remove(old)  # the visible copy of an earlier finder, replaced by the hidden one below
    save(os.path.join(folder, "." + name + ".original.json"), show)
    print(f"{out}: {len(effects)} lights, one breathing button each, plus All off"
          + (f" and '{skip} on' for {len(left_out)} lights" + (" (each also has its own)." if each else " without buttons.") if left_out else "."))


def original_of(path):
    """The finder's untouched copy: hidden (".Light finder.original.json"), so File › Open never offers it. Finders
    made before 0.15.2 kept it visible ("Light finder.original.json"); that one is still found."""
    stem = path[:-5] if path.endswith(".json") else path
    folder, name = os.path.split(stem.removesuffix(" (arranged)"))
    hidden = os.path.join(folder, "." + name + ".original.json")
    visible = os.path.join(folder, name + ".original.json")
    return visible if os.path.exists(visible) and not os.path.exists(hidden) else hidden


def changes_in(finder, original):
    """What was changed in the finder: per light, added lights, removed lights, groups and the stage plan."""
    was = {f["id"]: f for f in original["fixtures"]}
    now = {f["id"]: f for f in finder["fixtures"]}
    edits = {}
    for i, f in now.items():
        if i in was:
            changed = {k: get(f, k) for k in LOOKS + PATCH if get(f, k) != get(was[i], k)}
            if changed:
                edits[i] = changed
    added = [f for i, f in now.items() if i not in was]
    removed = [f for i, f in was.items() if i not in now]
    old_groups = {g["id"]: g for g in original.get("groups", [])}
    groups = [g for g in finder.get("groups", []) if old_groups.get(g["id"]) != g]
    dropped_groups = [i for i in old_groups if i not in {g["id"] for g in finder.get("groups", [])}]
    stage = finder.get("stage", []) if finder.get("stage", []) != original.get("stage", []) else None
    return was, edits, added, removed, groups, dropped_groups, stage


def channels(light, profiles):
    p = profiles.get(light["profile"])
    count = len(p["channels"]) if p else 1
    return get(light, "universe"), set(range(light["address"], light["address"] + count))


def free(show, light, profiles, ignore=None):
    """Whether a light at this universe and address fits in the show without sharing a channel with another."""
    u, mine = channels(light, profiles)
    if max(mine) > 512:
        return False
    for other in show["fixtures"]:
        if other is ignore:
            continue
        v, theirs = channels(other, profiles)
        if u == v and mine & theirs:
            return False
    return True


def apply(finder_path, targets, dry_run=False):
    finder = load(finder_path)
    if not os.path.exists(original_of(finder_path)):
        sys.exit(f"No {original_of(finder_path)} to compare with: make the finder again with this script.")
    original = load(original_of(finder_path))
    was, edits, added, removed, groups, dropped_groups, stage = changes_in(finder, original)
    finder_profiles = {p["id"]: p for p in finder["profiles"]}
    print(f"Changed in the finder: {len(edits)} lights, {len(added)} added, {len(removed)} removed, "
          f"{len(groups) + len(dropped_groups)} groups" + (", the stage plan's areas." if stage is not None else "."))
    for path in targets:
        show = load(path)
        profiles = {p["id"]: p for p in show["profiles"]}
        by_id = {f["id"]: f for f in show["fixtures"]}
        notes, left = [], []

        def match(i):
            """The show's light for a finder light: same id, or the same place and device type it had."""
            if i in by_id:
                return by_id[i]
            old = was.get(i)
            if not old:
                return None
            for f in show["fixtures"]:
                if (get(f, "universe"), f["address"], f["profile"]) == (get(old, "universe"), old["address"], old["profile"]):
                    return f
            return None

        for i, change in edits.items():
            light = match(i)
            if not light:
                left.append(f"{was[i]['name']} (not in this show)")
                continue
            name = light["name"]
            looks = {k: v for k, v in change.items() if k in LOOKS}
            patch = {k: v for k, v in change.items() if k in PATCH}
            if patch:
                moved = {**light, **{k: change.get(k, get(light, k)) for k in PATCH}}
                if patch.get("profile") and patch["profile"] not in profiles:
                    profiles[patch["profile"]] = finder_profiles[patch["profile"]]
                if free(show, moved, profiles, ignore=light):
                    if patch.get("profile") and not any(p["id"] == patch["profile"] for p in show["profiles"]):
                        show["profiles"].append(finder_profiles[patch["profile"]])
                    light.update(patch)
                    notes.append(f"{name}: now {where(light)}" + (" with another device type" if "profile" in patch else ""))
                else:
                    left.append(f"{name} (its new channels are taken in this show)")
            if looks:
                light.update(copy.deepcopy(looks))
                notes.append(f"{name}: " + ", ".join(sorted(looks)) + (f" (now \"{light['name']}\")" if "name" in looks else ""))

        for f in added:
            if match(f["id"]):
                continue
            new = copy.deepcopy(f)
            if new["profile"] not in profiles:
                profiles[new["profile"]] = finder_profiles[new["profile"]]
            if free(show, new, profiles):
                if not any(p["id"] == new["profile"] for p in show["profiles"]):
                    show["profiles"].append(finder_profiles[new["profile"]])
                show["fixtures"].append(new)
                by_id[new["id"]] = new
                notes.append(f"{new['name']}: added at {where(new)}")
            else:
                left.append(f"{new['name']} (new; its channels are taken in this show)")

        for g in groups:
            members = [m.get("id") for m in (match(x) for x in g["fixtures"]) if m]
            group = {**copy.deepcopy(g), "fixtures": members}
            show["groups"] = [x for x in show.get("groups", []) if x["id"] != g["id"]] + [group]
            notes.append(f"group {g['name']}: {len(members)} lights")
        for i in dropped_groups:
            if any(x["id"] == i for x in show.get("groups", [])):
                show["groups"] = [x for x in show["groups"] if x["id"] != i]
                notes.append(f"group {i}: removed")
        if stage is not None:
            show["stage"] = copy.deepcopy(stage)
            notes.append(f"stage plan: {len(stage)} labelled areas")

        print(f"\n{path}:" + (" (dry run, nothing written)" if dry_run else ""))
        for n in notes or ["nothing to change"]:
            print("  " + n)
        if left:
            print("  Left alone: " + "; ".join(left))
        kept = [match(f["id"])["name"] for f in removed if match(f["id"])]
        if kept:
            print("  Removed in the finder but kept here (remove it in Patch if it is really gone): " + ", ".join(kept))
        if not dry_run and notes:
            folder, name = os.path.split(path[:-5] if path.endswith(".json") else path)
            keep = os.path.join(folder, "." + name + ".before-finder.json")
            shutil.copy2(path, keep)
            save(path, show)
            print(f"  Saved; the old one is in {os.path.basename(keep)}.")


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) in (3, 5) and args[0] == "make" and (len(args) == 3 or args[3] in ("--skip", "--together")):
        make(args[1], args[2], args[4] if len(args) == 5 else "", len(args) == 5 and args[3] == "--together")
    elif args and args[0] == "apply":
        dry = "--dry-run" in args
        rest = [a for a in args[1:] if a != "--dry-run"]
        if len(rest) < 2:
            sys.exit(__doc__)
        apply(rest[0], rest[1:], dry)
    else:
        sys.exit(__doc__)
