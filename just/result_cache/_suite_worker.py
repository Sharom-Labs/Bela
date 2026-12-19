"""Run one SymPy test file on bela in one process with the result-cache probe.

    python _suite_worker.py REL_PATH OUT_JSONL

Loads the file as slow-review's test worker does (the suite redirect, the
reviewed expectation edits), installs the probe, then runs each test
function in file order with the guard harness's per-test state. One JSON
line per test: its retired instructions and the probe's rows.
"""

from __future__ import annotations

import inspect
import json
import signal
import sys
from pathlib import Path
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [
    str(ROOT),
    str(ROOT / "bench"),
    str(ROOT / "just"),
    str(ROOT / "just/slow_review"),
    str(ROOT / "just/benchmarks"),
    str(ROOT / "just/result_cache"),
    str(ROOT / "just/realworld"),
]

TEST_LIMIT = 60


class Overrun(Exception):
    pass


def _alarm(*_):
    raise Overrun


def main():
    rel, out = sys.argv[1:3]
    import speed_counters as counters

    read = counters.reader()
    import _test_worker
    import sympy  # real SymPy's files: the redirect maps its loaded modules
    from sympy_suite import fresh_test_state

    base = Path(sympy.__file__).resolve().parent
    module = _test_worker.load("sympy_bela", base, rel)
    import _cas  # imports during a call are not CAS work
    import _probe

    attribution = _cas.Attribution(read)
    attribution.__enter__()
    probe = _probe.Probe(
        lambda: read()[0], perf_counter_ns, excluded=lambda: attribution.excluded[1]
    )
    probe.install([vars(module)])
    probe.take()
    reset = fresh_test_state("sympy_bela")
    signal.signal(signal.SIGALRM, _alarm)
    with open(out, "w", encoding="utf-8") as stream:
        for name, func in list(vars(module).items()):
            if not name.startswith("test_") or not inspect.isfunction(func):
                continue
            if getattr(func, "_slow", False) or getattr(
                inspect.unwrap(func), "_slow", False
            ):
                continue  # regular runs skip slow tests too
            reset(name)
            probe.patch_modules([vars(module)])
            probe.cell, probe.overhead, probe.passthrough = name, 0, 0
            signal.alarm(TEST_LIMIT)
            before = probe.read()
            error = None
            try:
                func()
            except Overrun:
                error = "Overrun"
            except BaseException as exc:  # noqa: BLE001 - the body's own outcome
                error = type(exc).__name__
            finally:
                signal.alarm(0)
            total = probe.read() - before
            stream.write(
                json.dumps(
                    {
                        "index": name,
                        "pass": 0,
                        "cas": total,
                        "error": error,
                        "probe": probe.take(),
                    }
                )
                + "\n"
            )
            stream.flush()


if __name__ == "__main__":
    main()
