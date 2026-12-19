"""Run one upstream guard (the SymPy suite or SymPy's doctests) for a pytest
session that is still collecting: just/testing/test_python.py --prestart-guards
starts it beside pytest, in the project environment, and the guard's fixture
waits for its result (tests/py/support/guard_runs.py).

    python just/testing/_guard_prestart.py suite DIR --run-id ID [--slow] [--mode M]
    python just/testing/_guard_prestart.py doctests DIR
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import os

ROOT = Path(__file__).resolve().parents[2]
# What pytest's configuration and tests/py/conftest.py put on the path.
for path in ("tests/py/support", "tests/py", "bench", "just"):
    sys.path.insert(0, str(ROOT / path))

import guard_runs
import slots


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("name", choices=("suite", "doctests"))
    ap.add_argument("directory", type=Path)
    ap.add_argument("--run-id", default="")
    ap.add_argument("--slow", action="store_true")
    ap.add_argument("--mode", default="guarded", choices=("guarded", "full"))
    args = ap.parse_args(argv)
    # As tests/py/conftest.py does for every test worker.
    os.environ.update(slots.limit_threads(os.environ))
    os.chdir(ROOT)
    if args.name == "suite":
        params = guard_runs.suite_parameters(args.slow, args.mode)
        compute = lambda: guard_runs.suite_results(args.slow, args.mode, args.run_id)
    else:
        params = guard_runs.doctest_parameters()
        compute = lambda: guard_runs.doctest_results(args.directory)
    guard_runs.run_prestarted(
        args.name,
        args.directory,
        params,
        compute,
        mode=os.environ.get("BELA_GUARD_CACHE_MODE", "live"),
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
