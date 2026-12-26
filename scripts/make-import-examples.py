#!/usr/bin/env python3
"""Writes examples/import/: the step-by-step tutorial's seven made-up lights as a spreadsheet (.csv), a QLC+
project (.qxw) and an MVR file (.mvr), so anyone can try Patch › Import lights… without a file of their own.
The engine test tests/import_examples.rs checks each one imports the same seven lights.
Run again after changing the lights:  python3 scripts/make-import-examples.py"""
import io, os, zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "examples", "import")

# Name, address (universe 1), kind, channels, place on a 10 x 7 m stage plan seen from above (x to the right,
# y towards the seats), in metres. The same as examples/tutorial/.
KINDS = {"drgbw": ("Dimmer RGBW", 5), "rgbw": ("RGBW", 4), "dimmer": ("Dimmer", 1)}
LIGHTS = [
    ("Front left", 1, "drgbw", 3.3, 3.6),
    ("Front right", 6, "drgbw", 6.7, 3.6),
    ("Back left", 11, "rgbw", 3.0, 0.9),
    ("Back right", 15, "rgbw", 7.0, 0.9),
    ("Pulpit", 19, "dimmer", 6.0, 2.2),
    ("Piano", 20, "dimmer", 3.8, 2.1),
    ("House", 21, "dimmer", 5.0, 5.2),
]


def csv():
    rows = ["Name,Universe,Address,Manufacturer,Model,Mode,X,Y"]
    for name, address, kind, x, y in LIGHTS:
        model, channels = KINDS[kind]
        rows.append(f"{name},1,{address},Generic,{model},{channels} channels,{x},{y}")
    return "\n".join(rows) + "\n"


def qxw():
    # QLC+ counts universes and addresses from 0, and its 2D monitor places lights in millimetres.
    fixtures, places = [], []
    for i, (name, address, kind, x, y) in enumerate(LIGHTS):
        model, channels = KINDS[kind]
        fixtures.append(
            f"  <Fixture>\n   <Manufacturer>Generic</Manufacturer>\n   <Model>{model}</Model>\n"
            f"   <Mode>{channels} Channel</Mode>\n   <ID>{i}</ID>\n   <Name>{name}</Name>\n"
            f"   <Universe>0</Universe>\n   <Address>{address - 1}</Address>\n   <Channels>{channels}</Channels>\n"
            f"  </Fixture>")
        places.append(f'  <MonFixItem ID="{i}" XPos="{int(x * 1000)}" YPos="{int(y * 1000)}"/>')
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE Workspace>\n'
            '<Workspace xmlns="http://www.qlcplus.org/Workspace" CurrentWindow="FixtureManager">\n'
            ' <Creator>\n  <Name>Q Light Controller Plus</Name>\n  <Version>4.13.1</Version>\n  <Author>HouseLights example</Author>\n </Creator>\n'
            ' <Engine>\n' + "\n".join(fixtures) + '\n </Engine>\n'
            ' <Monitor DisplayMode="1" ShowLabels="1">\n' + "\n".join(places) + '\n </Monitor>\n</Workspace>\n')


def mvr():
    # MVR places lights in millimetres with Y away from the audience, so the plan's Y is turned round.
    objects = []
    for i, (name, address, kind, x, y) in enumerate(LIGHTS):
        model, _ = KINDS[kind]
        objects.append(
            f'      <Fixture name="{name}" uuid="00000000-0000-4000-8000-{i:012d}">\n'
            f'       <Matrix>{{1,0,0}}{{0,1,0}}{{0,0,1}}{{{int(x * 1000)},{int(-y * 1000)},4000}}</Matrix>\n'
            f'       <GDTFSpec>Generic@{model}.gdtf</GDTFSpec>\n       <GDTFMode>Standard</GDTFMode>\n'
            f'       <FixtureID>{i + 1}</FixtureID>\n       <Addresses><Address break="0">{address}</Address></Addresses>\n'
            f'      </Fixture>')
    scene = ('<?xml version="1.0" encoding="UTF-8"?>\n<GeneralSceneDescription verMajor="1" verMinor="6" provider="HouseLights example">\n'
             ' <Scene>\n  <Layers>\n   <Layer name="Lights" uuid="00000000-0000-4000-8000-100000000000">\n    <ChildList>\n'
             + "\n".join(objects) + '\n    </ChildList>\n   </Layer>\n  </Layers>\n </Scene>\n</GeneralSceneDescription>\n')
    data = io.BytesIO()
    with zipfile.ZipFile(data, "w", zipfile.ZIP_DEFLATED) as z:
        # A fixed date, so remaking the file gives the same bytes.
        info = zipfile.ZipInfo("GeneralSceneDescription.xml", date_time=(2026, 12, 23, 0, 0, 0))
        info.compress_type = zipfile.ZIP_DEFLATED
        z.writestr(info, scene)
    return data.getvalue()


os.makedirs(OUT, exist_ok=True)
with open(os.path.join(OUT, "tutorial-church.csv"), "w") as f:
    f.write(csv())
with open(os.path.join(OUT, "tutorial-church.qxw"), "w") as f:
    f.write(qxw())
with open(os.path.join(OUT, "tutorial-church.mvr"), "wb") as f:
    f.write(mvr())
print(f"examples/import/: tutorial-church.csv, .qxw and .mvr, {len(LIGHTS)} lights each")
