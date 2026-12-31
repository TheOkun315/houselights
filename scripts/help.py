#!/usr/bin/env python3
"""Builds the help that ships inside the app and goes on the website: static/help/, from help/, the tutorial pages
(site/tutorial*.html) and the volunteer guides (docs/volunteer-guide*.md). Standard library only; same input, same bytes."""
import html
import json
import os
import re
import shutil
import struct
import subprocess
import unicodedata
from html.parser import HTMLParser

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC, OUT = os.path.join(ROOT, "help"), os.path.join(ROOT, "static", "help")
WEB = "https://lightusher.com/"
LANGS = {"en": ("index.html", "site/tutorial.html", "docs/volunteer-guide.md"),
         "es": ("es.html", "site/tutorial-es.html", "docs/volunteer-guide-es.md")}
GROUPS = [("start", "Start here", "Empieza aquí"), ("service", "Running a service", "Durante el servicio"),
          ("looks", "Making looks", "Crear ambientes"), ("setup", "Setting up", "Configurar"),
          ("connections", "Connections", "Conexiones"), ("trouble", "When something is wrong", "Cuando algo sale mal")]
# The side list, in order. A name is a file of help/<language>/, "tutorial:<section>" or "guide:<slug of the English heading>".
ORDER = {
    "start": ["first-steps", "tutorial:start", *[f"tutorial:step-{n}" for n in range(1, 9)], "tutorial:song", "tutorial:after",
              "guide:what-lightusher-is", "guide:words-to-know"],
    "service": ["live", "faders", "panic-blackout", "service-view", "set-times", "monitor", "guide:the-screens",
                "guide:running-a-service", "guide:the-service-view", "guide:scenes-at-set-times"],
    "looks": ["stage", "scenes", "cues", "presets", "effects-and-macros", "songs", "guide:making-a-new-scene"],
    "setup": ["patch", "devices", "connect-lights", "import", "phones", "touch-panels", "building", "building-hub",
              "settings", "backup-and-report"],
    "connections": ["remote", "propresenter", "midi-osc", "home-assistant", "guide:touch-panels-and-phones", "guide:propresenter-cues"],
    "trouble": ["trouble", "guide:what-to-do-when-something-goes-wrong"],
}
UI = {
    "en": {"title": "LightUsher help", "search": "Search the help", "topics": "Help topics", "results": "Search results",
           "none": "Nothing found.", "trouble": "When something is wrong", "one": "1 result", "many": "{n} results",
           "other": "Español", "otherLang": "es", "guide": "Volunteer guide", "tutorial": "Tutorial"},
    "es": {"title": "Ayuda de LightUsher", "search": "Buscar en la ayuda", "topics": "Temas de ayuda", "results": "Resultados",
           "none": "No se encontró nada.", "trouble": "Cuando algo sale mal", "one": "1 resultado", "many": "{n} resultados",
           "other": "English", "otherLang": "en", "guide": "Guía para voluntarios", "tutorial": "Tutorial"},
}
# Links of the website's tutorial to other pages of the website, as topics of the help.
SITE_LINKS = {"index.html#panels": "touch-panels", "index.html#from-another-app": "import", "index.html#first-test": "connect-lights"}


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


def slug(text):
    plain = unicodedata.normalize("NFD", text.lower())
    return re.sub(r"[^a-z0-9]+", "-", "".join(c for c in plain if not unicodedata.combining(c))).strip("-")


def esc(text):
    return html.escape(text, quote=True)


def url(address):
    return f'<span class="url">{esc(address)}</span>'


# ---- Markdown, as much of it as the guides and help/ use ----

def inline(text):
    codes = []

    def keep(m):
        codes.append(f"<code>{esc(m.group(1))}</code>")
        return f"\0{len(codes) - 1}\0"

    text = re.sub(r"`([^`]+)`", keep, text)

    def link(m):
        label, to = m.group(1), m.group(2)
        if to.startswith("#"):
            codes.append(f'<a href="{esc(to)}">{esc(label)}</a>')
        elif to.startswith("http"):
            codes.append(esc(label) if label == to else f"{esc(label)} ({url(to)})")
        else:
            codes.append(esc(label))
        if label == to and to.startswith("http"):
            codes[-1] = url(to)
        return f"\0{len(codes) - 1}\0"

    text = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link, text)
    text = esc(text)
    text = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", text)
    return re.sub(r"\0(\d+)\0", lambda m: codes[int(m.group(1))], text)


def markdown(source, topic):
    out, para, lists = [], [], None
    lines = source.split("\n") + [""]

    def flush():
        nonlocal lists
        if para:
            out.append(f"<p>{inline(' '.join(para))}</p>")
            para.clear()
        if lists:
            out.append(f"<{lists[0]}>" + "".join(f"<li>{inline(i)}</li>" for i in lists[1]) + f"</{lists[0]}>")
            lists = None

    i = 0
    while i < len(lines):
        line = lines[i].rstrip()
        head = re.match(r"(#{2,4}) +(.*)", line)
        item = re.match(r"(?:([-*])|\d+\.) +(.*)", line)
        if head:
            flush()
            level = len(head.group(1))
            out.append(f'<h{level} id="{topic}.{slug(head.group(2))}">{inline(head.group(2))}</h{level}>')
        elif item:
            kind = "ul" if item.group(1) else "ol"
            if para or (lists and lists[0] != kind):
                flush()
            lists = lists or (kind, [])
            lists[1].append(item.group(2))
        elif line.startswith("|"):
            flush()
            rows = []
            while i < len(lines) and lines[i].startswith("|"):
                cells = [c.strip() for c in lines[i].strip().strip("|").split("|")]
                if not all(re.fullmatch(r":?-+:?", c) for c in cells):
                    rows.append(cells)
                i += 1
            out.append('<div class="table"><table><thead><tr>' + "".join(f"<th>{inline(c)}</th>" for c in rows[0]) + "</tr></thead><tbody>"
                       + "".join("<tr>" + "".join(f"<td>{inline(c)}</td>" for c in r) + "</tr>" for r in rows[1:]) + "</tbody></table></div>")
            continue
        elif not line.strip():
            flush()
        elif lists and line.startswith(" "):
            lists[1][-1] += " " + line.strip()
        else:
            if lists:
                flush()
            para.append(line.strip())
        i += 1
    flush()
    return "\n".join(out)


def own_topic(lang, name):
    text = read(f"help/{lang}/{name}.md")
    m = re.match(r"(?:---\n)?(.*?)\n---\n(.*)", text, re.S)
    head = dict((k.strip(), v.strip()) for k, v in (line.split(":", 1) for line in m.group(1).split("\n")))
    return {"id": name, "title": head["title"], "group": head["group"], "words": head.get("words", ""), "tab": head.get("tab", ""),
            "html": markdown(m.group(2), name)}


def guide_topics(lang):
    def split(path):
        parts = re.split(r"^## +(.*)$", read(path), flags=re.M)
        return list(zip(parts[1::2], parts[2::2]))

    english, mine = split(LANGS["en"][2]), split(LANGS[lang][2])
    if len(english) != len(mine):
        raise SystemExit(f"The volunteer guides have different numbers of headings: {len(english)} and {len(mine)}")
    out = {}
    for (heading, _), (title, body) in zip(english, mine):
        key = "guide-" + slug(heading)
        out["guide:" + slug(heading)] = {"id": key, "title": title, "words": UI[lang]["guide"], "html": markdown(body, key)}
    return out


# ---- The tutorial pages ----

class Node:
    def __init__(self, tag, attrs=()):
        self.tag, self.attrs, self.kids = tag, dict(attrs), []

    def find(self, tag):
        for k in self.kids:
            if isinstance(k, Node):
                if k.tag == tag:
                    yield k
                yield from k.find(tag)

    def text(self):
        return "".join(k if isinstance(k, str) else k.text() for k in self.kids)


class Tree(HTMLParser):
    VOID = {"img", "br", "source", "meta", "link", "input", "hr"}

    def __init__(self, source):
        super().__init__(convert_charrefs=True)
        self.root = Node("root")
        self.open = [self.root]
        self.feed(source)
        self.close()

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs)
        self.open[-1].kids.append(node)
        if tag not in self.VOID:
            self.open.append(node)

    def handle_endtag(self, tag):
        for i in range(len(self.open) - 1, 0, -1):
            if self.open[i].tag == tag:
                del self.open[i:]
                return

    def handle_data(self, data):
        self.open[-1].kids.append(data)


KEEP = {"h2", "h3", "h4", "p", "ol", "ul", "li", "b", "code", "kbd", "table", "thead", "tbody", "tr", "th", "td", "figure", "figcaption", "div"}


def tutorial_topics(lang, pictures):
    source = read(LANGS[lang][1])
    for old, new in json.loads(read("help/tutorial.json"))[lang]:
        if old not in source:
            raise SystemExit(f"help/tutorial.json ({lang}): this is no longer in {LANGS[lang][1]}: {old[:70]}")
        source = source.replace(old, new)
    page = Tree(source).root
    sections = [s for s in page.find("section") if s.attrs.get("id")]
    ids = {s.attrs["id"] for s in sections}
    names = {a.attrs["href"][1:]: a for a in next(page.find("nav")).find("a") if a.attrs.get("href", "").startswith("#")}

    def render(node, key):
        if isinstance(node, str):
            return esc(node)
        tag, cls = node.tag, node.attrs.get("class", "").split()
        if tag in ("video", "source", "script", "style", "h1") or "clip" in cls or "files" in cls:
            return ""
        inner = "".join(render(k, key) for k in node.kids)
        if tag == "img":
            name, width, height = pictures.add(node.attrs["src"])
            return f'<img src="img/{name}" alt="{esc(node.attrs.get("alt", ""))}" width="{width}" height="{height}" loading="lazy">'
        if tag == "a":
            to = node.attrs.get("href", "")
            if to.startswith("#"):
                target = to[1:]
                if target in ids:
                    return f'<a href="#{target}">{inner}</a>'
                return f'<a href="#step-8/{target}">{inner}</a>' if target == "android" else inner
            if to in SITE_LINKS:
                return f'<a href="#{SITE_LINKS[to]}">{inner}</a>'
            if to.startswith("http"):
                text = f"{inner} ({url(to)})"
            elif "download" in node.attrs:
                text = f"{inner} ({url(WEB + to)})"
            else:
                return inner
            return f"<p>{text}</p>" if "get" in cls else text
        if tag == "span" and "url" in cls:
            return url(node.text())
        if tag not in KEEP:
            return inner
        if tag in ("h2", "h3", "h4"):
            anchor = f' id="{key}.{node.attrs["id"]}"' if "id" in node.attrs else ""
            level = "h2" if tag in ("h2", "h3") else "h3"
            return f"<{level}{anchor}>{inner.strip()}</{level}>"
        if tag == "div" and "note" not in cls:
            return inner
        keep = f' class="{esc(" ".join(cls))}"' if cls else ""
        out = f"<{tag}{keep}>{inner}</{tag}>"
        return f'<div class="table">{out}</div>' if tag == "table" else out

    out = {}
    for s in sections:
        key = s.attrs["id"]
        # The section's own heading is the topic's title.
        own = next((k for k in s.kids if isinstance(k, Node) and k.tag in ("h1", "h2")), None)
        if own:
            s.kids.remove(own)
        link = names[key]
        label = " ".join("".join(k for k in link.kids if isinstance(k, str)).split())
        step = re.fullmatch(r"step-(\d)", key)
        title = f"{UI[lang]['tutorial']} {step.group(1)}: {label}" if step else f"{UI[lang]['tutorial']}: {label[0].lower() + label[1:]}"
        out["tutorial:" + key] = {"id": key, "title": title, "words": UI[lang]["tutorial"],
                                  "html": re.sub(r"\n\s*\n+", "\n", render(s, key).replace("<section>", "")).strip()}
    return out


# ---- Pictures ----

def jpeg_size(path):
    with open(path, "rb") as f:
        data = f.read()
    i = 2
    while i < len(data) - 8:
        marker, length = data[i + 1], struct.unpack(">H", data[i + 2:i + 4])[0]
        if 0xC0 <= marker <= 0xCF and marker not in (0xC4, 0xC8, 0xCC):
            height, width = struct.unpack(">HH", data[i + 5:i + 9])
            return width, height
        i += 2 + length
    raise SystemExit(f"Not a JPEG: {path}")


class Pictures:
    """The tutorial's still pictures, at most 1000 px wide. Made only when missing or older than the original."""

    def __init__(self):
        self.made = {}

    def add(self, src):
        if src not in self.made:
            source = os.path.join(ROOT, "site", src)
            name = os.path.basename(src)
            target = os.path.join(OUT, "img", name)
            if name in [m[0] for m in self.made.values()]:
                raise SystemExit(f"Two pictures named {name}")
            if not os.path.exists(target) or os.path.getmtime(target) < os.path.getmtime(source):
                small = target + ".tmp.jpg"
                if jpeg_size(source)[0] > 1000 and shutil.which("sips"):
                    subprocess.run(["sips", "--resampleWidth", "1000", "-s", "format", "jpeg", "-s", "formatOptions", "70", source,
                                    "--out", small], check=True, stdout=subprocess.DEVNULL)
                if os.path.exists(small) and os.path.getsize(small) < 0.8 * os.path.getsize(source):
                    os.replace(small, target)
                else:
                    shutil.copyfile(source, target)
                    if os.path.exists(small):
                        os.remove(small)
            self.made[src] = (name, *jpeg_size(target))
        return self.made[src]


# ---- The pages ----

class Words(HTMLParser):
    """A topic's plain text, for the search: paragraphs and headings."""
    BLOCKS = {"p", "li", "h2", "h3", "h4", "tr", "figcaption", "div"}

    def __init__(self, source):
        super().__init__(convert_charrefs=True)
        self.text, self.heads, self.now, self.head = [], [], [], False
        self.feed(source)
        self.close()
        self.end()

    def end(self):
        line = " ".join("".join(self.now).split())
        if line:
            (self.heads if self.head else self.text).append(line)
        self.now = []

    def handle_starttag(self, tag, attrs):
        if tag in self.BLOCKS:
            self.end()
            self.head = tag in ("h2", "h3", "h4")
        elif tag in ("td", "th"):
            self.now.append(" ")

    def handle_endtag(self, tag):
        if tag in self.BLOCKS:
            self.end()
            self.head = False

    def handle_data(self, data):
        self.now.append(data)


def page(lang, pictures):
    ui = UI[lang]
    topics = {**tutorial_topics(lang, pictures), **guide_topics(lang)}
    names = sorted(f[:-3] for f in os.listdir(os.path.join(SRC, lang)) if f.endswith(".md"))
    topics.update({n: own_topic(lang, n) for n in names})
    listed = [n for group in ORDER.values() for n in group]
    if sorted(listed) != sorted(topics):
        raise SystemExit(f"{lang}: topics and ORDER differ: {sorted(set(listed) ^ set(topics))}")
    nav, articles, data = [], [], []
    for key, en, es in GROUPS:
        group = en if lang == "en" else es
        nav.append(f"<h2>{esc(group)}</h2>\n<ul>")
        for name in ORDER[key]:
            t = topics[name]
            if t.get("group", group) != group:
                raise SystemExit(f"help/{lang}/{name}.md says group '{t['group']}', ORDER says '{group}'")
            nav.append(f'<li><a href="#{t["id"]}">{esc(t["title"])}</a></li>')
            tab = f' data-tab="{esc(t["tab"])}"' if t.get("tab") else ""
            articles.append(f'<article data-topic="{t["id"]}"{tab}>\n<p class="kicker">{esc(group)}</p>\n'
                            f'<h1 tabindex="-1">{esc(t["title"])}</h1>\n{t["html"]}\n</article>')
            words = Words(t["html"])
            data.append({"id": t["id"], "title": t["title"], "group": group, "words": t["words"], "heads": words.heads, "text": words.text})
        nav.append("</ul>")
    blob = json.dumps({"lang": lang, "ui": ui, "synonyms": json.loads(read("help/words.json"))[lang], "topics": data},
                      ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    other = LANGS[ui["otherLang"]][0]
    return f"""<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{esc(ui["title"])}</title>
<link rel="icon" href="data:,">
<link rel="stylesheet" href="help.css">
<script src="help.js" defer></script>
</head>
<body>
<header role="search">
<input id="q" type="search" placeholder="{esc(ui["search"])}" aria-label="{esc(ui["search"])}" role="combobox" aria-expanded="false" aria-controls="results" autocomplete="off" autocorrect="off" spellcheck="false" autofocus>
<a class="lang" id="lang" href="{other}" data-page="{other}" lang="{ui["otherLang"]}" hreflang="{ui["otherLang"]}">{ui["other"]}</a>
</header>
<div class="wrap">
<nav aria-label="{esc(ui["topics"])}">
<div id="topics">
{chr(10).join(nav)}
</div>
<div id="results" role="listbox" aria-label="{esc(ui["results"])}" hidden></div>
<p id="version"></p>
</nav>
<main id="main">
{chr(10).join(articles)}
</main>
</div>
<p id="said" class="sr" role="status" aria-live="polite"></p>
<script type="application/json" id="data">{blob}</script>
</body>
</html>
"""


def write(path, text):
    with open(os.path.join(OUT, path), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def main():
    os.makedirs(os.path.join(OUT, "img"), exist_ok=True)
    pictures = Pictures()
    for lang, (name, _, _) in LANGS.items():
        write(name, page(lang, pictures))
    for name in ("help.css", "help.js"):
        write(name, read(f"help/{name}"))
    used = {m[0] for m in pictures.made.values()}
    for name in os.listdir(os.path.join(OUT, "img")):
        if name not in used:
            os.remove(os.path.join(OUT, "img", name))
    size = sum(os.path.getsize(os.path.join(d, f)) for d, _, files in os.walk(OUT) for f in files)
    print(f"static/help: {len(used)} pictures, {size / 1024:.0f} KB")


if __name__ == "__main__":
    main()
