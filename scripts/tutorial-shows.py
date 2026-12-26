#!/usr/bin/env python3
"""Writes the step-by-step tutorial's example shows to examples/tutorial/: 01-lights.json ... 08-service.json.

Each show is the one before plus one lesson, so a reader of site/tutorial.html can start at any step. Everything in
them is made up (a small imaginary chapel); none of it comes from a real church's show, and no show carries a phone
remote PIN or has the remote turned on.

    python3 scripts/tutorial-shows.py          writes the eight shows
The engine test `the_tutorial_shows_grow_a_step_at_a_time` (src-tauri/engine/src/show.rs) checks them.
"""
import copy
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "examples", "tutorial")
CARGO = os.path.join(HERE, "..", "src-tauri", "engine", "Cargo.toml")
VERSION = re.search(r'^version = "([^"]+)"', open(CARGO).read(), re.M).group(1)


def light(id, name, description, profile, address, n):
    # Where Patch puts the n-th new light (spot() in src/lib/app.svelte.ts), until step 2 arranges the stage.
    return {"id": id, "name": name, "description": description, "profile": profile, "address": address,
            "x": round(0.08 + (n % 10) * 0.093, 3), "y": 0.12, "followsMaster": True, "house": False,
            "shape": "round", "upright": False, "dots": {"across": 4, "down": 2}, "copies": []}


def blank(name):
    return {"format": 1, "name": name, "profiles": [], "fixtures": [], "groups": [], "presets": [], "effects": [],
            "scenes": [], "cues": [], "macros": [], "stage": [],
            "osc": {"enabled": True, "port": 7700, "network": False, "mappings": []},
            "midi": {"enabled": True, "mappings": [], "offSources": []},
            "web": {"enabled": False, "port": 7701, "pin": ""},
            "panel": {"enabled": True, "scenes": [], "booth": [], "brightness": 60, "upsideDown": False}}


def step1(show):
    """Patch: seven lights on DMX 1 to 21. The house light is ticked so Panic brings it up."""
    show["fixtures"] = [
        light("front-left", "Front left", "Front light, left side", "generic-drgbw", 1, 0),
        light("front-right", "Front right", "Front light, right side", "generic-drgbw", 6, 1),
        light("back-left", "Back left", "Colour from behind, left", "generic-rgbw", 11, 2),
        light("back-right", "Back right", "Colour from behind, right", "generic-rgbw", 15, 3),
        light("pulpit", "Pulpit", "Spot on the pulpit", "generic-dimmer", 19, 4),
        light("piano", "Piano", "Spot on the piano", "generic-dimmer", 20, 5),
        light("house", "House", "Lights over the seats", "generic-dimmer", 21, 6),
    ]
    by_id(show, "house")["house"] = True


def step2(show):
    """Stage: lights dragged to where they hang, symbols chosen, and labelled areas added."""
    places = {"back-left": (0.3, 0.13, "bar"), "back-right": (0.7, 0.13, "bar"), "piano": (0.38, 0.3, "small"),
              "pulpit": (0.6, 0.31, "small"), "front-left": (0.33, 0.52, "round"),
              "front-right": (0.67, 0.52, "round"), "house": (0.5, 0.74, "dots")}
    for id, (x, y, shape) in places.items():
        f = by_id(show, id)
        f["x"], f["y"], f["shape"] = x, y, shape
    by_id(show, "house")["dots"] = {"across": 8, "down": 3}
    show["stage"] = [
        {"id": "area-platform", "label": "Platform", "x": 0.2, "y": 0.06, "width": 0.6, "height": 0.35},
        {"id": "area-screen", "label": "Screen", "x": 0.375, "y": 0.0, "width": 0.25, "height": 0.05},
        {"id": "area-piano", "label": "Piano", "x": 0.22, "y": 0.25, "width": 0.12, "height": 0.1},
        {"id": "area-pulpit", "label": "Pulpit", "x": 0.65, "y": 0.27, "width": 0.08, "height": 0.08},
        {"id": "area-seating", "label": "Seating", "x": 0.2, "y": 0.62, "width": 0.6, "height": 0.3},
    ]


def step3(show):
    """Groups: one button picks several lights at once."""
    show["groups"] = [
        {"id": "group-front", "name": "Front", "fixtures": ["front-left", "front-right"]},
        {"id": "group-back", "name": "Back", "fixtures": ["back-left", "back-right"]},
        {"id": "group-spots", "name": "Spots", "fixtures": ["pulpit", "piano"]},
    ]


def step4(show):
    """Presets: building blocks of a look, each on only some lights."""
    def each(ids, values):
        return {id: dict(values) for id in ids}
    front = ["front-left", "front-right"]
    back = ["back-left", "back-right"]
    show["presets"] = [
        {"id": "preset-front-warm", "name": "Front warm", "color": "#ffb84d",
         "look": each(front, {"Blue": 70, "Dimmer": 255, "Green": 160, "Red": 255, "White": 200})},
        {"id": "preset-back-blue", "name": "Back blue", "color": "#5b8cff",
         "look": each(back, {"Blue": 255, "Green": 60, "Red": 0, "Virtual dimmer": 255, "White": 0})},
        {"id": "preset-back-purple", "name": "Back purple", "color": "#a97bff",
         "look": each(back, {"Blue": 255, "Green": 0, "Red": 150, "Virtual dimmer": 255, "White": 0})},
        {"id": "preset-pulpit", "name": "Pulpit spot", "color": "#eceef1", "look": each(["pulpit"], {"Dimmer": 255})},
        {"id": "preset-piano", "name": "Piano spot", "color": "#d9c7a3", "look": each(["piano"], {"Dimmer": 230})},
        {"id": "preset-house-full", "name": "House full", "color": "#e8ecf2", "look": each(["house"], {"Dimmer": 255})},
        {"id": "preset-house-low", "name": "House low", "color": "#8a8f98", "look": each(["house"], {"Dimmer": 51})},
    ]


def scene(id, name, color, fade, presets):
    return {"id": id, "name": name, "color": color, "fade": fade, "fadeOut": None, "solo": True,
            "presets": presets, "effects": [], "look": {}}


def step5(show):
    """Scenes: presets put together into a button for each part of the service."""
    show["scenes"] = [
        scene("scene-house-up", "House up", "#e8ecf2", 3.0, ["preset-house-full"]),
        scene("scene-welcome", "Welcome", "#5b8cff", 3.0, ["preset-house-full", "preset-back-blue"]),
        scene("scene-worship", "Worship", "#a97bff", 2.0, ["preset-house-low", "preset-front-warm", "preset-back-purple"]),
        scene("scene-prayer", "Prayer", "#3fc1d9", 4.0, ["preset-house-low", "preset-back-blue", "preset-piano"]),
        scene("scene-sermon", "Sermon", "#ffb84d", 3.0, ["preset-house-low", "preset-front-warm", "preset-pulpit"]),
    ]


def cue(id, name, scene, fade=None, follow=None):
    return {"id": id, "name": name, "scene": scene, "fade": fade, "follow": follow}


def step6(show):
    """Cue list: the service in order, one GO at a time. The blessing moves on to Goodbye by itself."""
    show["cues"] = [
        cue("cue-doors", "Doors open", "scene-welcome"),
        cue("cue-songs", "Songs", "scene-worship"),
        cue("cue-prayer", "Prayer", "scene-prayer"),
        cue("cue-message", "Message", "scene-sermon"),
        cue("cue-closing", "Closing song", "scene-worship", fade=5.0),
        cue("cue-blessing", "Blessing", "scene-prayer", follow=20.0),
        cue("cue-goodbye", "Goodbye", "scene-house-up"),
    ]


def step7(show):
    """A macro (several things from one button) and an effect (a gentle pulse in the worship scene)."""
    show["effects"] = [
        {"id": "fx-gentle-pulse", "name": "Gentle pulse", "color": "#a97bff", "kind": "pulse",
         "target": {"group": "group-back"}, "speed": 4.0, "spread": 0.5, "depth": 0.4},
    ]
    by_id(show, "scene-worship", "scenes")["effects"] = ["fx-gentle-pulse"]
    show["macros"] = [
        {"id": "macro-start-worship", "name": "Start worship", "color": "#4ccb8a", "repeat": False, "steps": [
            {"wait": 0.0, "action": {"do": "blackout", "on": False}},
            {"wait": 0.0, "action": {"do": "setMaster", "level": 1.0, "fade": 0.0}},
            {"wait": 0.0, "action": {"do": "goToCue", "cue": "cue-songs"}},
        ]},
    ]


def step8(show):
    """Panel buttons. The phone remote is taught too, but stays off with no PIN: the reader chooses their own."""
    show["panel"]["scenes"] = ["@blackout", "@panic", "scene-house-up", "scene-welcome"]
    show["panel"]["booth"] = ["@blackout", "@panic", "scene-house-up", "scene-welcome", "scene-worship",
                              "scene-prayer", "scene-sermon"]


STEPS = [("01-lights", "Lights", step1), ("02-stage", "Stage plan", step2), ("03-groups", "Groups", step3),
         ("04-presets", "Presets", step4), ("05-scenes", "Scenes", step5), ("06-cues", "Cue list", step6),
         ("07-macro-effect", "Macro and effect", step7), ("08-service", "Ready for service", step8)]


def by_id(show, id, part="fixtures"):
    return next(x for x in show[part] if x["id"] == id)


def main():
    os.makedirs(OUT, exist_ok=True)
    show = blank("")
    for n, (file, title, lesson) in enumerate(STEPS, 1):
        show = copy.deepcopy(show)
        lesson(show)
        show["name"] = f"Tutorial {n}: {title}"
        marked = {"app": "HouseLights", "appVersion": VERSION, **show}
        with open(os.path.join(OUT, file + ".json"), "w") as out:
            json.dump(marked, out, indent=2, ensure_ascii=False)
            out.write("\n")
    print(f"Wrote {len(STEPS)} tutorial shows to examples/tutorial/")


if __name__ == "__main__":
    main()
