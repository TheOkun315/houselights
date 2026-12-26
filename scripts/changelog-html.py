"""Turns CHANGELOG.md into the download site's "What's new" section (the last three releases, between the WHATS-NEW
markers in site/index.html), its version line, and the release history page with every release (site/releases.html). Each
has a Spanish copy, where the notes themselves stay in English. Run by scripts/publish-site.sh, so the page always matches the changelog."""
import html, re
from pathlib import Path

root = Path(__file__).resolve().parent.parent
text = (root / "CHANGELOG.md").read_text()

def inline(s):
    s = html.escape(s, quote=False)
    s = re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", s)
    return re.sub(r"`(.+?)`", r"<code>\1</code>", s)

out, items, para = [], None, []
def flush():
    global items, para
    if para: out.append(f"<p>{inline(' '.join(para))}</p>"); para = []
    if items is not None: out.append("<ul>" + "".join(f"<li>{inline(i)}</li>" for i in items) + "</ul>"); items = None

for line in text.splitlines()[1:]:
    if line.startswith("## "): flush(); out.append(f"<h3>{inline(line[3:])}</h3>")
    elif line.startswith("### "): flush(); out.append(f"<h4>{inline(line[4:])}</h4>")
    elif line.startswith("- "):
        if para: flush()
        items = (items or []) + [line[2:]]
    elif line.startswith("  ") and items: items[-1] += " " + line.strip()
    elif not line.strip(): flush()
    else: para.append(line.strip())
flush()

version = re.search(r"^## (\S+ ?\S*) \(([^)]+)\)", text, re.M)
MONTHS = dict(zip("January February March April May June July August September October November December".split(),
                  "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre".split()))
def fecha(date):
    """"23 December 2026" in Spanish: "23 de diciembre de 2026"."""
    day, month, year = date.split()
    return f"{day} de {MONTHS.get(month, month)} de {year}"

# One piece per release: what comes before the first one is about version numbers.
starts = [i for i, piece in enumerate(out) if piece.startswith("<h3>")]
intro = out[:starts[0]]
releases = [out[a:b] for a, b in zip(starts, starts[1:] + [len(out)])]
RECENT = 3

def dated(release, spanish):
    """The release's heading with a place to link to, its date in the page's language."""
    name, date = re.fullmatch(r"<h3>(.+?)(?: \(([^)]+)\))?</h3>", release[0]).groups()
    if date and spanish and re.fullmatch(r"\d+ [A-Z][a-z]+ \d{4}", date):
        date = fecha(date)
    anchor = "v" + name.split()[0]
    return name, anchor, [f'<h3 id="{anchor}">{name}' + (f" ({date})" if date else "") + "</h3>"] + release[1:]

def history(home, page, other, spanish):
    """The release history page: the home page's head and looks, and every release, newest first."""
    head = home.read_text().split("<body>")[0]
    head = re.sub(r"<title>.*?</title>", "<title>" + ("HouseLights · historial de versiones" if spanish else "HouseLights · release history") + "</title>", head)
    head = re.sub(r'<meta name="description"[^>]*>\n|<link rel="(?:canonical|alternate)"[^>]*>\n|<meta property=[^>]*>\n', "", head)
    # The home page has no list down the side; this page does.
    head = head.replace("</style>", """  .layout { display: grid; grid-template-columns: 210px minmax(0, 1fr); max-width: 1180px; margin: 0 auto; }
  .layout > nav { position: sticky; top: 0; align-self: start; height: 100vh; overflow-y: auto; padding: 28px 18px; border-right: 1px solid #ffffff1f; }
  .layout > nav .brand { display: flex; align-items: center; gap: 8px; font-weight: 700; font-size: 19px; margin-bottom: 8px; }
  .layout > nav h4 { margin: 18px 0 4px; font-size: 13px; }
  .layout > nav a:not(.lang) { display: block; padding: 4px 0; color: inherit; font-size: 14px; text-decoration: none; }
  .layout > nav a:not(.lang):hover { text-decoration: underline; }
  .layout > main { padding: 28px 40px 80px; min-width: 0; margin: 0; }
  .layout > main > section { padding-top: 0; }
  .layout h1 { font-size: clamp(30px, 5vw, 44px); }
  @media (max-width: 860px) {
    .layout { display: block; }
    .layout > nav { position: static; height: auto; max-height: 260px; border-right: 0; border-bottom: 1px solid #ffffff1f; }
    .layout > main { padding: 24px 18px 60px; }
  }
</style>""")
    pieces = [dated(release, spanish) for release in releases]
    words = dict(back="Volver a la página principal", versions="Versiones", title="Historial de versiones", switch="English", lang="en",
                 note="<p>Las notas de cada versión están en inglés.</p>") if spanish else \
            dict(back="Back to the main page", versions="Releases", title="Release history", switch="Español", lang="es", note="")
    links = "\n".join(f'  <a href="#{anchor}">{name}</a>' for name, anchor, _ in pieces)
    body = "\n".join("\n".join(piece) for _, _, piece in pieces)
    page.write_text(f"""{head}<body>
<div class="layout">
<nav>
  <div class="brand"><img src="img/logo.png" alt="" width="34" height="34"> HouseLights</div>
  <a class="lang" href="{other}" lang="{words['lang']}" hreflang="{words['lang']}">{words['switch']}</a>
  <a href="{home.name}">{words['back']}</a>
  <h4>{words['versions']}</h4>
{links}
</nav>

<main>
<section id="whats-new">
  <h1>{words['title']}</h1>
{words['note']}
{chr(10).join(intro)}
{body}
</section>
</main>
</div>

</body>
</html>
""")

# The English page and its Spanish copy (index-es.html) get the same notes, which stay in English, and the version line.
for name, page, spanish, line, more in [
        ("index.html", "releases.html", False, f"Version {version.group(1)}, {version.group(2)}. <a href=\"#whats-new\">What's new</a>",
         "Every release since the first"),
        ("index-es.html", "releases-es.html", True, f"Versión {version.group(1)}, {fecha(version.group(2))}. <a href=\"#whats-new\">Novedades</a>",
         "Todas las versiones desde la primera")]:
    home = root / "site" / name
    if not home.exists():
        continue
    recent = [line_ for release in releases[:RECENT] for line_ in dated(release, spanish)[2]]
    section = "\n".join(intro + recent + [f'<p><a href="{page}"><b>{more}</b></a></p>'])
    s = home.read_text()
    s = re.sub(r"(<!-- WHATS-NEW -->).*?(<!-- /WHATS-NEW -->)", lambda m: m.group(1) + "\n" + section + "\n" + m.group(2), s, flags=re.S)
    s = re.sub(r'(<p class="version">).*?(</p>)', lambda m: f"{m.group(1)}{line}{m.group(2)}", s)
    home.write_text(s)
    history(home, root / "site" / page, "releases.html" if spanish else "releases-es.html", spanish)
print(f"site: the last {RECENT} releases and a history of {len(releases)} from CHANGELOG.md,", version.group(1))
