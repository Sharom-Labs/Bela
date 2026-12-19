# /// script
# requires-python = ">=3.12"
# ///
"""Generate the published native diagnostics from the engine's name table."""

import argparse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TABLE = ROOT / "crates/bela-core/src/native_name_hints.in"
PAGE = ROOT / "docs/site/pages/functions/renames.md"
START = "<!-- BEGIN NATIVE NAME HINTS -->"
END = "<!-- END NATIVE NAME HINTS -->"
RECEIVERS = {
    "constant": "Native module and math text",
    "module": "Native module",
    "expression": "Expression",
    "function": "Function",
    "polynomial": "Polynomial",
}


def rows():
    for line in TABLE.read_text(encoding="utf-8").splitlines():
        if line and not line.startswith("#"):
            scope, former, native, *guidance = line.split("\t")
            yield scope, former, native, next(iter(guidance), "")


def rendered():
    lines = [
        "| Where | Former spelling | Native spelling | Notes |",
        "| --- | --- | --- | --- |",
    ]
    lines.extend(
        f"| {RECEIVERS[scope]} | `{former}` | `{native}` | {guidance} |"
        for scope, former, native, guidance in rows()
    )
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    options = parser.parse_args()
    original = PAGE.read_text(encoding="utf-8")
    before, tail = original.split(START, 1)
    _, after = tail.split(END, 1)
    result = f"{before}{START}\n{rendered()}\n{END}{after}"
    if options.check:
        if result != original:
            parser.exit(1, "Native name hints are stale; run just gen-native-name-hints\n")
    else:
        PAGE.write_text(result, encoding="utf-8")


if __name__ == "__main__":
    main()
