# /// script
# requires-python = ">=3.11"
# ///
"""Sort the API reference part of the docs site nav alphabetically.

Siblings are sorted at every depth, ignoring a leading `.`, backticks and a
trailing `()`, case-insensitively. An "Overview" entry stays first in its
list, then the pages, then the groups (each sorted alphabetically); a page
with sub-pages counts as a page. Among
the top-level kind sections, "Exceptions" goes last. The Docs (guides)
section keeps its reading order. With --check, report whether the file is
already sorted.
"""

import argparse
import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CONFIG = ROOT / "docs/site/zensical.toml"
SECTION = "API reference"


LAST_SECTIONS = ("Exceptions",)


def sort_key(entry, top=False):
    label = next(iter(entry)) if isinstance(entry, dict) else entry
    if label == "Overview":
        return (0, 0, "")
    value = entry[label] if isinstance(entry, dict) else None
    # A page with sub-pages (its first child is "Overview") sorts as a page.
    is_group = isinstance(value, list) and not (value and "Overview" in value[0])
    last = top and label in LAST_SECTIONS
    text = label.replace("`", "").lstrip(".")
    text = re.sub(r"\(\)$", "", text)
    if top:
        return (1, int(last), text.casefold())
    return (1, int(is_group), text.casefold())


def sort_entries(entries, top=False):
    out = []
    for entry in entries:
        if isinstance(entry, dict):
            ((label, value),) = entry.items()
            if isinstance(value, list):
                value = sort_entries(value)
            out.append({label: value})
        else:
            out.append(entry)
    return sorted(out, key=lambda e: sort_key(e, top))


def emit(entries, depth):
    pad = "  " * depth
    lines = []
    for entry in entries:
        if isinstance(entry, str):
            lines.append(f"{pad}{json.dumps(entry)},")
            continue
        ((label, value),) = entry.items()
        if isinstance(value, str):
            lines.append(f"{pad}{{ {json.dumps(label)} = {json.dumps(value)} }},")
        else:
            lines.append(f"{pad}{{ {json.dumps(label)} = [")
            lines += emit(value, depth + 1)
            lines.append(f"{pad}] }},")
    return lines


def sorted_text(text):
    nav = tomllib.loads(text)["project"]["nav"]
    section = next(e[SECTION] for e in nav if isinstance(e, dict) and SECTION in e)
    opening = f'  {{ "{SECTION}" = ['
    start = text.index(opening)
    end = text.index("\n  ] },", start) + len("\n  ] },")
    block = "\n".join([opening, *emit(sort_entries(section, top=True), 2), "  ] },"])
    return text[:start] + block + text[end:]


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if not sorted")
    args = parser.parse_args()
    text = CONFIG.read_text(encoding="utf-8")
    new = sorted_text(text)
    if args.check:
        if new != text:
            print(f"{CONFIG.relative_to(ROOT)}: API reference nav is not sorted; run `just docs-sort-nav`")
            return 1
        print("API reference nav is sorted")
        return 0
    if new != text:
        CONFIG.write_text(new, encoding="utf-8")
        print(f"sorted the API reference nav in {CONFIG.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
