# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Download pinned Abbasi inputs into the user's cache, never vendor them.

No explicit license is present in the published SymPy archive or linked report.
Downloading is for local benchmarking; this does not grant redistribution rights.
The upstream Rubi Mathematica suite is MIT, but that is not assumed to license
Abbasi's translations/collection. See docs/benchmarks/cas-integration.md.
"""

import argparse
import json
import sys
import urllib.request
from datetime import UTC, datetime
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))

import slots

from just.benchmarks.cas_suite.corpus import CACHE, REPORT, SHA256, URL, digest, load


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--cache", type=Path, default=CACHE)
    args = ap.parse_args()
    args.cache.mkdir(parents=True, exist_ok=True)
    path = args.cache / "inputs.zip"
    if not path.exists():
        temporary = path.with_name(f"inputs-{uuid4().hex}.download")
        try:
            request = urllib.request.Request(
                URL, headers={"User-Agent": "bela CAS benchmark"}
            )
            with (
                urllib.request.urlopen(request, timeout=120) as response,
                temporary.open("wb") as out,
            ):
                while chunk := response.read(1024 * 1024):
                    out.write(chunk)
            if digest(temporary) != SHA256:
                raise ValueError("download checksum mismatch; upstream edition changed")
            temporary.replace(path)
        finally:
            temporary.unlink(missing_ok=True)
    with slots.allot(1, label="CAS input AST scan"):
        suites = load(args.cache)  # validates hash even when already cached
    manifest = {
        "url": URL,
        "report": REPORT,
        "sha256": SHA256,
        "checked_utc": datetime.now(UTC).isoformat(),
        "license": "No explicit license found; no redistribution permission asserted",
        "suites": {name: len(rows) for name, rows in suites.items()},
    }
    (args.cache / "manifest.json").write_text(
        json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n"
    )
    print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()
