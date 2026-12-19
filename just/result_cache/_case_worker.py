"""Run one sympy_benchmarks case on bela with the result-cache probe.

    python _case_worker.py REPO CASE_ID OUT_JSONL

As slow-review's bench worker: `setup` runs before the probe is installed;
only the benchmark method is measured. One JSON line with its retired
instructions and the probe's rows.
"""

from __future__ import annotations

import importlib
import json
import sys
from pathlib import Path
from time import perf_counter_ns

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [
    str(ROOT / "just/slow_review"),
    str(ROOT / "just/benchmarks"),
    str(ROOT / "just/result_cache"),
    str(ROOT / "just/realworld"),
]


def main():
    repo, case, out = sys.argv[1:4]
    import speed_counters as counters

    read = counters.reader()
    import sympy_bela

    sympy_bela.install_as_sympy()
    import sympy  # noqa: F401
    from _bench_worker import combos

    sys.path.insert(0, repo)
    name, _, rest = case.partition(":")
    qual, _, index = rest.partition("[")
    cls_name, method = qual.split(".")
    module = importlib.import_module(name)
    cls = getattr(module, cls_name)
    combo = combos(cls)[int(index.rstrip("]"))]
    obj = cls()
    if hasattr(obj, "setup"):
        obj.setup(*combo)
    import _cas  # imports during a call are not CAS work
    import _probe

    attribution = _cas.Attribution(read)
    attribution.__enter__()
    probe = _probe.Probe(
        lambda: read()[0], perf_counter_ns, excluded=lambda: attribution.excluded[1]
    )
    probe.install([vars(module)])
    probe.take()
    probe.cell = method
    before = probe.read()
    error = None
    try:
        getattr(obj, method)(*combo)
    except BaseException as exc:  # noqa: BLE001
        error = type(exc).__name__
    total = probe.read() - before
    Path(out).write_text(
        json.dumps(
            {
                "index": method,
                "pass": 0,
                "cas": total,
                "error": error,
                "probe": probe.take(),
            }
        )
        + "\n",
        encoding="utf-8",
    )


if __name__ == "__main__":
    main()
