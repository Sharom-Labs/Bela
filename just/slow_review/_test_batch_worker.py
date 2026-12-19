"""Measure an ordered batch of upstream tests after one module import."""

from __future__ import annotations

import json
import sys
from pathlib import Path

from _test_worker import ROOT, load

sys.path.insert(0, str(ROOT / "just/benchmarks"))

from _test_attribution import TestAttribution
from speed_counters import delta, reader, stamp
from sympy_suite import fresh_test_state, run_test, select_tests


def main():
    engine, relative, names_path, journal = sys.argv[1:]
    names = json.loads(Path(names_path).read_text(encoding="utf-8"))
    import sympy
    from sympy.testing import pytest as framework

    version = sympy.__version__
    ground_types = sympy.external.gmpy.GROUND_TYPES
    with Path(journal).open("a", encoding="utf-8") as stream:

        def emit(**event):
            stream.write(json.dumps(event) + "\n")
            stream.flush()

        try:
            module = load(engine, Path(sympy.__file__).resolve().parent, relative)
        except Exception as exc:  # noqa: BLE001 - an import failure is an outcome
            emit(event="ready", sympy_version=version, ground_types=ground_types)
            for name in names:
                emit(
                    event="result",
                    name=name,
                    status="load-error",
                    error=f"{type(exc).__name__}: {exc}"[:400],
                )
            return
        available, _ = select_tests(module, names)
        fresh = fresh_test_state(engine)
        read = reader()
        attribution = TestAttribution(read, module)
        emit(event="ready", sympy_version=version, ground_types=ground_types)
        for name in names:
            fn = available.get(name)
            if fn is None:
                emit(event="result", name=name, status="missing")
                continue
            if getattr(module, "disabled", False):
                emit(event="result", name=name, status="skipped")
                continue
            fresh(name)
            with attribution:
                begin = stamp(read, reset_peak=True)
                try:
                    run_test(fn, framework)
                except BaseException as exc:
                    cost = delta(begin, read)
                    if isinstance(exc, KeyboardInterrupt):
                        raise
                    if (
                        isinstance(exc, framework.Skipped)
                        or type(exc).__name__ == "Skipped"
                    ):
                        outcome = {"status": "skipped"}
                    elif isinstance(exc, framework.XFail):
                        outcome = {"status": "xfail"}
                    else:
                        outcome = {
                            "status": "failed",
                            "error": f"{type(exc).__name__}: {exc}"[:400],
                        }
                else:
                    cost = delta(begin, read)
                    outcome = {"status": "passed"}
            emit(event="result", name=name, **attribution.measurements(cost), **outcome)


if __name__ == "__main__":
    main()
