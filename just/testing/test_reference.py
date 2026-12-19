# /// script
# requires-python = ">=3.12"
# ///
"""Run the heurisch reference-cache pilot with a fixed startup hash seed.

    just test-reference                          # populate/reuse reference cache
    just test-reference --mode live               # bypass cache
    just test-reference --mode refresh            # regenerate reference answers
    just test-reference -k test_heurisch --durations=30

Extra arguments are passed to pytest. Only this pilot supports reference
caching so far; `just test` also reuses its reference answers by default.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import os
import time

from just.testing.test_python import run_pytest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--mode", choices=("live", "cached", "refresh"), default="cached"
    )
    args, extra = parser.parse_known_args()
    cmd = [
        "tests/py/integrals/test_heurisch.py",
        "-q",
        "-n",
        os.environ.get("BELA_TEST_JOBS", "4"),
        f"--reference-mode={args.mode}",
        *extra,
    ]
    start = time.perf_counter()
    code = run_pytest(cmd)
    print(f"Reference pilot wall time: {time.perf_counter() - start:.3f}s", flush=True)
    sys.exit(code)


if __name__ == "__main__":
    main()
