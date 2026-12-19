# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "python-flint==0.9.0"]
# ///
"""Process-isolated adapter for the original hunt oracles."""

import importlib
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve()


def adapt(family, backend):
    if not re.fullmatch(r"[a-z][a-z0-9_]*", family):
        raise ValueError(f"invalid hunt family: {family!r}")
    sys.path.insert(0, str(HERE.parents[3]))
    module = importlib.import_module(f"just.fuzzing.hunt_guard.adapters.{family}")
    return module.adapt(backend)


def main():
    import sympy

    if sympy.__version__ != "1.14.0":
        raise RuntimeError("certificates require pinned SymPy 1.14.0")
    run, close = adapt(*sys.argv[1:])
    print("ready", flush=True)
    try:
        for line in sys.stdin:
            try:
                result = run(json.loads(line))
            except Exception as exc:  # noqa: BLE001 - failure is reported as test data
                result = {
                    "status": "adapter-error",
                    "detail": f"{type(exc).__name__}: {exc}",
                }
            print(json.dumps(result), flush=True)
    finally:
        close()


if __name__ == "__main__":
    main()
