# /// script
# requires-python = ">=3.12"
# dependencies = ["pymupdf==1.28.2"]
# ///
"""Fetch pinned Abbasi ODE report/inputs for local use; never vendor its contents."""

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
sys.path.insert(0, str(ROOT / "just"))
import slots

from just.benchmarks.cas_suite.ode_corpus import CACHE, fetch

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=CACHE)
    args = parser.parse_args()
    with slots.allot(1, label="ODE report input extraction"):
        fetch(args.cache)
