"""Tests for scripts/light-finder.py, on the made-up sample show.   python3 scripts/test_light_finder.py"""
import copy, importlib.util, io, json, os, sys, tempfile, unittest
from contextlib import redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("light_finder", os.path.join(HERE, "light-finder.py"))
lf = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lf)
SAMPLE = os.path.join(HERE, "..", "examples", "sample-service.json")


def quiet(f, *a, **k):
    with redirect_stdout(io.StringIO()) as out:
        f(*a, **k)
    return out.getvalue()


class LightFinder(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        self.show = os.path.join(self.dir, "show.json")
        self.finder = os.path.join(self.dir, "Light finder.json")
        lf.save(self.show, lf.load(SAMPLE))
        quiet(lf.make, self.show, self.finder, "House")

    def test_the_reference_copy_is_hidden_and_together_keeps_a_button_each(self):
        self.assertTrue(os.path.basename(lf.original_of(self.finder)).startswith("."))
        self.assertFalse(os.path.exists(os.path.join(self.dir, "Light finder.original.json")))
        together = os.path.join(self.dir, "Together.json")
        quiet(lf.make, self.show, together, "House", True)
        names = [s["name"] for s in lf.load(together)["scenes"]]
        houses = [f["name"] for f in lf.load(self.show)["fixtures"] if f["name"].startswith("House")]
        self.assertIn("House on", names)
        for h in houses:
            self.assertTrue(any(n.endswith(" · " + h) for n in names), h)

    def edit_finder(self, change):
        d = lf.load(self.finder)
        change(d)
        lf.save(self.finder, d)

    def light(self, show, name):
        return next(f for f in show["fixtures"] if f["name"] == name)

    def test_make_has_a_breathing_button_per_light_and_keeps_the_rig(self):
        d, src = lf.load(self.finder), lf.load(self.show)
        self.assertTrue(os.path.exists(lf.original_of(self.finder)))
        self.assertEqual(d["fixtures"], src["fixtures"])
        self.assertEqual(d["stage"], src["stage"])
        kinds = {p["id"]: p["name"] for p in src["profiles"]}
        house = [f for f in src["fixtures"] if "House" in f["name"] or "House" in kinds[f["profile"]]]
        own = [s for s in d["scenes"] if s["id"].startswith("find-lk")]
        self.assertEqual(len(own), len(src["fixtures"]) - len(house))
        self.assertTrue(all(s["solo"] and len(s["effects"]) == 1 for s in own))
        self.assertEqual((d["cues"], d["macros"], d["midi"]["mappings"]), ([], [], []))

    def test_only_what_changed_is_copied(self):
        def change(d):
            w = self.light(d, "Wash 1")
            w.update(name="Wash over the piano", description="Left of the stage", x=0.1, y=0.25)
            self.light(d, "Front 2")["followsMaster"] = False
            d["stage"].append({"id": "obj-font", "label": "Font", "x": 0.2, "y": 0.4, "width": 0.05, "height": 0.05})
            d["groups"].append({"id": "grp-new", "name": "Specials", "fixtures": [self.light(d, "Pulpit")["id"]]})
        self.edit_finder(change)
        before = lf.load(self.show)
        out = quiet(lf.apply, self.finder, [self.show])
        after = lf.load(self.show)
        w = self.light(after, "Wash over the piano")
        self.assertEqual((w["description"], w["x"], w["y"]), ("Left of the stage", 0.1, 0.25))
        self.assertFalse(self.light(after, "Front 2")["followsMaster"])
        self.assertEqual(after["stage"][-1]["label"], "Font")
        self.assertEqual(after["groups"][-1]["name"], "Specials")
        untouched = [f for f in before["fixtures"] if f["name"] not in ("Wash 1", "Front 2")]
        self.assertTrue(all(f in after["fixtures"] for f in untouched))
        for part in ("scenes", "cues", "presets", "macros", "effects", "web"):
            self.assertEqual(after[part], before[part], part)
        self.assertTrue(os.path.exists(os.path.join(self.dir, ".show.before-finder.json")), out)

    def test_dry_run_writes_nothing(self):
        self.edit_finder(lambda d: self.light(d, "Wash 1").update(name="Renamed"))
        before = lf.load(self.show)
        out = quiet(lf.apply, self.finder, [self.show], dry_run=True)
        self.assertIn("Renamed", out)
        self.assertEqual(lf.load(self.show), before)
        self.assertFalse(os.path.exists(os.path.join(self.dir, ".show.before-finder.json")))

    def test_addresses_move_only_to_free_channels(self):
        src = lf.load(self.show)
        used = set()
        profiles = {p["id"]: p for p in src["profiles"]}
        for f in src["fixtures"]:
            used |= lf.channels(f, profiles)[1]
        spot = next(a for a in range(1, 500) if a not in used)
        taken = self.light(src, "Wash 2")["address"]
        def change(d):
            self.light(d, "Pulpit")["address"] = spot          # a free channel: moves
            self.light(d, "Lectern")["address"] = taken        # Wash 2's channel: refused
        self.edit_finder(change)
        out = quiet(lf.apply, self.finder, [self.show])
        after = lf.load(self.show)
        self.assertEqual(self.light(after, "Pulpit")["address"], spot)
        self.assertNotEqual(self.light(after, "Lectern")["address"], taken)
        self.assertIn("taken", out)

    def test_added_lights_are_added_and_removed_ones_only_listed(self):
        def change(d):
            new = copy.deepcopy(self.light(d, "Pulpit"))
            new.update(id="new-spot", name="Choir spot", address=500, copies=[])
            d["fixtures"].append(new)
            d["fixtures"] = [f for f in d["fixtures"] if f["name"] != "Hall 9"]
        self.edit_finder(change)
        out = quiet(lf.apply, self.finder, [self.show])
        after = lf.load(self.show)
        self.assertEqual(self.light(after, "Choir spot")["address"], 500)
        self.assertTrue(any(f["name"] == "Hall 9" for f in after["fixtures"]))
        self.assertIn("Hall 9", out)

    def test_a_show_made_separately_is_matched_by_place_and_type(self):
        other = os.path.join(self.dir, "other.json")
        d = lf.load(self.show)
        for f in d["fixtures"]:
            f["id"] = "other-" + f["id"]
        lf.save(other, d)
        self.edit_finder(lambda d: self.light(d, "Wash 3").update(name="Wash centre left"))
        quiet(lf.apply, self.finder, [other])
        self.assertTrue(any(f["name"] == "Wash centre left" for f in lf.load(other)["fixtures"]))


if __name__ == "__main__":
    unittest.main(verbosity=1)
