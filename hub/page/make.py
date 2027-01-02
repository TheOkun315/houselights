#!/usr/bin/env python3
"""Packs page.html for the hub's programs: hub/link/page.h. Run by hub/build.sh and by hub/firmware/host/run.sh."""
import gzip
import pathlib

here = pathlib.Path(__file__).parent
packed = gzip.compress((here / "page.html").read_bytes(), 9, mtime=0)
rows = [",".join(map(str, packed[i:i + 40])) for i in range(0, len(packed), 40)]
text = "// Made by hub/page/make.py from page.html: gzip, as a browser takes it.\n#pragma once\n#include <cstdint>\nstatic const uint8_t PAGE[] = {\n" + ",\n".join(rows) + "};\n"
to = here.parent / "link" / "page.h"
if not to.exists() or to.read_text() != text:
    to.write_text(text)
print(f"the hub's page: {len(packed)} bytes")
