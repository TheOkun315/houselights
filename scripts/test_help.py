#!/usr/bin/env python3
"""Checks the built-in help (help/, static/help/). Builds it first. Standard library; node runs the page's search."""
import glob
import json
import os
import re
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.dont_write_bytecode = True
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "static", "help")
PAGES = {"en": "index.html", "es": "es.html"}

# What a person might type -> a topic that must be among the first three.
SEARCHES = {
    "en": [
        ("make it darker", "faders"), ("brigthness", "faders"), ("dim the house lights", "faders"), ("phone wont connect", "phones"),
        ("cell phone", "phones"), ("iphone", "phones"), ("qr code", "phones"), ("queue", "cues"), ("cue list", "cues"),
        ("turn off everything", "panic-blackout"), ("blackout", "panic-blackout"), ("emergency", "panic-blackout"),
        ("I pressed the wrong one", "panic-blackout"), ("wifi panel", "touch-panels"), ("wall pannel", "touch-panels"),
        ("song", "songs"), ("music from the band", "songs"), ("no lights", "trouble"), ("lights not working", "trouble"),
        ("flickering light", "trouble"), ("add a light", "patch"), ("dmx adress", "patch"), ("new fixture not in list", "devices"),
        ("save a scene", "scenes"), ("rainbow effect", "effects-and-macros"), ("strobe", "effects-and-macros"),
        ("schedule lights at sunset", "set-times"), ("slides", "propresenter"), ("midi controller", "midi-osc"),
        ("zigbee hub", "building-hub"), ("home assistant", "home-assistant"), ("import", "import"), ("usb cable", "connect-lights"),
        ("change language to spanish", "settings"), ("earlier version", "backup-and-report"), ("send report", "backup-and-report"),
        ("big buttons", "service-view"), ("kitchen plug", "building"), ("empty show", "first-steps"), ("colour preset", "presets"),
    ],
    "es": [
        ("más oscuro", "faders"), ("brilo", "faders"), ("atenuar las luces de la sala", "faders"), ("el telefono no conecta", "phones"),
        ("celular", "phones"), ("iphone", "phones"), ("codigo qr", "phones"), ("queue", "cues"), ("lista de cues", "cues"),
        ("apagar todo", "panic-blackout"), ("blackout", "panic-blackout"), ("emergencia", "panic-blackout"),
        ("presione el boton equivocado", "panic-blackout"), ("panel wifi", "touch-panels"), ("panel de la pared", "touch-panels"),
        ("cancion", "songs"), ("musica de la banda", "songs"), ("sin luces", "trouble"), ("las luces no prenden", "trouble"),
        ("luz que parpadea", "trouble"), ("agregar una luz", "patch"), ("direccion dmx", "patch"), ("luz nueva que no aparece", "devices"),
        ("guardar escena", "scenes"), ("efecto arcoiris", "effects-and-macros"), ("estrobo", "effects-and-macros"),
        ("horario al atardecer", "set-times"), ("diapositivas", "propresenter"), ("controlador midi", "midi-osc"),
        ("hub zigbee", "building-hub"), ("home assistant", "home-assistant"), ("importar", "import"), ("cable usb", "connect-lights"),
        ("cambiar idioma a ingles", "settings"), ("version anterior", "backup-and-report"), ("enviar informe", "backup-and-report"),
        ("botones grandes", "service-view"), ("enchufe de la cocina", "building"), ("show vacio", "first-steps"),
        ("preset de color", "presets"),
    ],
}

# Bold words in help/<language>/ that are not buttons of LightUsher: other apps' and macOS's words, panel and website words,
# and names used as examples.
ALLOW = {
    "en": {"show", "scene", "preset", "effect", "macro", "cue", "cue list", "hub", "faders", "Group faders", "Saving", "another computer",
           "Enable Network", "Settings", "Network", "Allow", "Share", "Add to Home Screen", "Add to Home screen", "Install",
           "Devices & services", "Add integration", "LightUsher building hub", "Home Assistant", "Web PIN", "Mac's IP", "IP",
           "OSC", "?", "+ Fader on Live", "+ Group these", "!", "✕", "House", "Spread", "Strength", "Sound booth", "DMX interface",
           "Offline", "Can't reach LightUsher", "Lock", "Close"},
    "es": {"show", "escena", "preset", "efecto", "macro", "cue", "hub", "controles de brillo", "Controles de grupos", "interfaz DMX",
           "otra computadora", "Enable Network", "Settings", "Network", "Compartir", "Agregar a inicio",
           "Agregar a la pantalla principal", "Instalar", "Dispositivos y servicios", "Añadir integración", "LightUsher building hub",
           "Home Assistant", "PIN web", "IP Mac", "OSC", "?", "+ Agrupar estas", "!", "✕", "Ajustes", "Sin conexión",
           "No se puede conectar con LightUsher", "Bloquear", "Cerrar", "Stage"},
}
def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


def read_bytes(path):
    with open(path, "rb") as f:
        return f.read()


def strings(lang):
    return json.loads(read(f"src/lib/i18n/{lang}.json"))["strings"]


def data(lang):
    return json.loads(re.search(r'<script type="application/json" id="data">(.*?)</script>', read(f"static/help/{PAGES[lang]}"), re.S).group(1))


class Help(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "help.py")], check=True, stdout=subprocess.DEVNULL)

    def test_same_topics_in_both_languages(self):
        files = {lang: sorted(os.path.basename(f) for f in glob.glob(os.path.join(ROOT, "help", lang, "*.md"))) for lang in PAGES}
        self.assertEqual(files["en"], files["es"])
        self.assertEqual([t["id"] for t in data("en")["topics"]], [t["id"] for t in data("es")["topics"]])

    def test_every_tab_has_a_topic(self):
        tabs = [v for k, v in strings("en").items() if k.startswith("tabs.")]
        for lang in PAGES:
            page = read(f"static/help/{PAGES[lang]}")
            for tab in tabs:
                self.assertIn(f'<article data-topic="{tab.lower()}" data-tab="{tab}">', page)

    def test_links_and_pictures(self):
        for name in PAGES.values():
            page = read(f"static/help/{name}").split('<script type="application/json"')[0]
            ids = set(re.findall(r' id="([^"]+)"', page))
            topics = set(re.findall(r'data-topic="([^"]+)"', page))
            for to in re.findall(r'<a [^>]*href="([^"]*)"', page):
                if to in PAGES.values():
                    continue
                self.assertTrue(to.startswith("#"), f"{name}: a link leaves the help: {to}")
                topic, _, anchor = to[1:].partition("/")
                self.assertIn(topic, topics, f"{name}: {to}")
                if anchor:
                    self.assertIn(f"{topic}.{anchor}", ids, f"{name}: {to}")
            pictures = re.findall(r'<img src="([^"]+)"', page)
            self.assertTrue(pictures)
            for src in pictures:
                self.assertTrue(os.path.exists(os.path.join(OUT, src)), f"{name}: {src}")
            self.assertNotRegex(page, r"<video|\.mp4|poster=|\.json\" download")
        self.assertLess(sum(os.path.getsize(f) for f in glob.glob(os.path.join(OUT, "**"), recursive=True) if os.path.isfile(f)), 4_000_000)

    def test_bold_words_are_the_app_s_words(self):
        for lang in PAGES:
            values = set(strings(lang).values())
            # The hub's own page has words of its own, in these two languages.
            with open(os.path.join(ROOT, "hub", "page", "page.html"), encoding="utf-8") as page:
                values |= set(re.findall(r':"((?:[^"\\\\]|\\\\.)*)"', page.read()))
            patterns = [re.compile(re.sub(r"\\\{\w+\\\}", ".+", re.escape(v))) for v in values
                        if "{" in v and len(re.sub(r"\{\w+\}|\W", "", v)) > 3]
            starts = [v.split("{")[0].strip(" (¿") for v in values if "{" in v]
            missing = []
            for path in sorted(glob.glob(os.path.join(ROOT, "help", lang, "*.md"))):
                for bold in re.findall(r"\*\*(.+?)\*\*", read(path)):
                    for word in bold.split(" › "):
                        bare = word.rstrip(":")
                        known = {word, bare} & (values | ALLOW[lang])
                        # A button with a name or number in it: "Start {scene}", "Same Wi-Fi as the panels ({network})".
                        known = known or bare.lstrip("¿") in starts or any(p.fullmatch(word) for p in patterns)
                        # "**The plan is empty:**" leads a line; it is not a button.
                        if not known and not word.endswith(":"):
                            missing.append(f"{os.path.basename(path)}: {word}")
            self.assertEqual(missing, [], f"{lang}: bold words that are not in src/lib/i18n/{lang}.json")

    def test_searches(self):
        script = """
const fs = require("fs");
const module_ = { exports: {} };
new Function("module", fs.readFileSync(process.argv[1], "utf8"))(module_);
const { buildIndex, search } = module_.exports;
const { data, searches } = JSON.parse(fs.readFileSync(0, "utf8"));
const index = buildIndex(data);
const started = Date.now();
const out = searches.map((q) => search(index, q).slice(0, 3).map((r) => r.id));
console.log(JSON.stringify({ out, each: (Date.now() - started) / searches.length, none: search(index, "xqzvw").length }));
"""
        for lang, table in SEARCHES.items():
            self.assertEqual(len(table), 40)
            run = subprocess.run(["node", "-e", script, os.path.join(OUT, "help.js")], capture_output=True, text=True, check=True,
                                 input=json.dumps({"data": data(lang), "searches": [q for q, _ in table]}))
            found = json.loads(run.stdout)
            wrong = [f"{q!r}: wanted {want}, got {got}" for (q, want), got in zip(table, found["out"]) if want not in got]
            self.assertEqual(wrong, [], lang)
            self.assertEqual(found["none"], 0)
            self.assertLess(found["each"], 60, "milliseconds for one search")

    def test_no_forbidden_words(self):
        for lang in PAGES:
            for t in data(lang)["topics"]:
                text = " ".join([t["title"], t["words"], *t["heads"], *t["text"]])
                self.assertNotRegex(text, r"(?i)\bsundays?\b|\bdomingos?\b|\bor[i]on\b|theokun|houselights|somos|\bsam\b|[✝†]",
                                    f"{lang} {t['id']}")
                if t["id"] not in ("import", "guide-propresenter-cues"):
                    self.assertNotIn("Lightkey", text, f"{lang} {t['id']}")

    def test_same_input_same_bytes(self):
        def built():
            return {f: read_bytes(f) for f in glob.glob(os.path.join(OUT, "**"), recursive=True) if os.path.isfile(f)}
        before = built()
        subprocess.run([sys.executable, os.path.join(ROOT, "scripts", "help.py")], check=True, stdout=subprocess.DEVNULL)
        self.assertEqual(before, built())


if __name__ == "__main__":
    unittest.main()
