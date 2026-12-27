#!/bin/bash
# Prints the volunteer documents to PDF, copied to site/img/ for the download pages:
#   the one-page booth cards (docs/booth-card.md and docs/booth-card-other-app.md, and both in Spanish), each kept to a single page, and
#   the volunteer guides (docs/volunteer-guide.md, docs/volunteer-guide-es.md), as many pages as they need.
# Needs Google Chrome (it prints the page to PDF). Run after changing one, or with each release (the version is in the
# footer).
set -euo pipefail
cd "$(dirname "$0")/.."
CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
[ -x "$CHROME" ] || { echo "Needs Google Chrome to print the cards."; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

for card in booth-card booth-card-es booth-card-other-app booth-card-other-app-es volunteer-guide volunteer-guide-es; do
  case "$card" in booth-card*) sizes="12.5 12 11.5 11" ;; *) sizes="11.5" ;; esac
  # A card gets the largest type that fits on one page (Spanish runs longer); a guide takes the pages it needs.
  for size in $sizes; do
  python3 - "docs/$card.md" "$work/$card.html" "$PWD/site/img/logo.png" "$size" <<'EOF'
import html, json, re, sys
md_path, out_path, logo, size = sys.argv[1:]
md = open(md_path).read()
version = json.load(open("package.json"))["version"]
def inline(s):
    s = html.escape(s, quote=False)
    return re.sub(r"\*\*(.+?)\*\*", r"<b>\1</b>", s)
out, mode = [], None
def close():
    global mode
    if mode:
        out.append(f"</{mode}>")
        mode = None
for line in md.splitlines():
    if line.startswith("# "):
        out.append(f'<h1><img src="file://{logo}">{inline(line[2:])}</h1>')
    elif line.startswith("## "):
        close(); out.append(f"<h2>{inline(line[3:])}</h2>")
    elif re.match(r"\d+\. ", line):
        if mode != "ol":
            close(); out.append("<ol>"); mode = "ol"
        out.append(f"<li>{inline(line.split('. ', 1)[1])}</li>")
    elif line.startswith("- "):
        if mode != "ul":
            close(); out.append("<ul>"); mode = "ul"
        out.append(f"<li>{inline(line[2:])}</li>")
    elif line.strip():
        close()
        # On a card a lone line is the "Call:" line; in a guide it is an ordinary paragraph.
        out.append(f'<p class="call">{inline(line)}</p>' if "booth-card" in md_path else f"<p>{inline(line)}</p>")
close()
lang = "es" if md_path.endswith("-es.md") else "en"
page = f"""<!DOCTYPE html><html lang="{lang}"><head><meta charset="utf-8"><style>
@page {{ size: Letter; margin: 0.5in; }}
body {{ font: {size}pt/1.38 -apple-system, "Helvetica Neue", sans-serif; color: #111; }}
h1 {{ display: flex; align-items: center; gap: 12px; font-size: 22pt; margin: 0 0 6px; }}
h1 img {{ width: 44px; height: 44px; }}
h2 {{ font-size: 15pt; margin: 16px 0 4px; padding-bottom: 3px; border-bottom: 2px solid #f0a020; }}
ol, ul {{ margin: 4px 0; padding-left: 22px; }} li {{ margin: 3px 0; }}
b {{ font-weight: 700; }}
.call {{ margin-top: 22px; font-size: 15pt; }}
p {{ margin: 6px 0; }}
.foot {{ margin-top: 10px; color: #777; font-size: 9pt; }}
</style></head><body>{"".join(out)}<p class="foot">LightUsher {version} Beta</p></body></html>"""
open(out_path, "w").write(page)
EOF
  "$CHROME" --headless=new --disable-gpu --allow-file-access-from-files --no-pdf-header-footer \
    --user-data-dir="$work/chrome" --print-to-pdf="docs/$card.pdf" "file://$work/$card.html" >/dev/null 2>&1
  pages=$(python3 -c "import re,sys; print(len(re.findall(rb'/Type\s*/Page[^s]', open(sys.argv[1],'rb').read())))" "docs/$card.pdf")
  case "$card" in booth-card*) [ "$pages" = 1 ] && break ;; *) break ;; esac
  done
  case "$card" in booth-card*) [ "$pages" = 1 ] || { echo "docs/$card.pdf has $pages pages even at 11 pt; shorten the card."; exit 1; } ;; esac
  cp "docs/$card.pdf" "site/img/$card.pdf"
  echo "docs/$card.pdf: $pages page(s), $size pt"
done
