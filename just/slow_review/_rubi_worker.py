"""Integrate one Rubi test-suite problem on one engine.

    python _rubi_worker.py ENGINE FULLFORM_LINE OUT_JSON [--profile PSTATS]

The problem line is Rubi's ``List[integrand, x, steps, optimal]`` in
FullForm (from just/rubi/rubi_parse.py). Only ``integrate(f, x)`` is timed.
The record is written as soon as the timing ends; afterwards the worker adds
a derivative check (d/dx of the answer minus the integrand at three random
points, with the engine's own ``diff`` and ``evalf``) and rewrites it, so a
check that runs past the parent's limit still leaves the timing behind.
"""

from __future__ import annotations

import ast
import json
import random
import sys
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "just/benchmarks")]


def main():
    engine, line, out = sys.argv[1:4]
    profile_path = sys.argv[sys.argv.index("--profile") + 1] if "--profile" in sys.argv else None
    import speed_counters as counters

    read = counters.reader()
    if engine == "sympy_bela":
        import sympy_bela

        sympy_bela.install_as_sympy()
    import sympy
    from rubi_corpus import inputs, translate

    integrand_node, variable_node = inputs(line)
    f = translate(sympy, integrand_node)
    x = sympy.Symbol(variable_node.id)
    record = {"engine": engine, "integrand": str(f)}
    profiler = None
    if profile_path:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import _prof_hook

        profiler = _prof_hook.make(profile_path)
    begin = counters.stamp(read, reset_peak=True)
    if profiler:
        profiler.enable()
    try:
        result = sympy.integrate(f, x)
        status, error = "passed", None
    except BaseException as exc:  # noqa: BLE001 - an outcome
        result, status = None, "failed"
        error = f"{type(exc).__name__}: {str(exc)[:300]}"
        record["traceback_tail"] = "".join(traceback.format_exception(exc)[-3:])[-1200:]
    if profiler:
        profiler.disable()
    cost = counters.delta(begin, read)
    if profiler:
        profiler.dump_stats(profile_path)
    record.update(status=status, error=error, **cost)
    if result is not None:
        text = str(result)
        record["result"] = text[:4000]
        record["result_len"] = len(text)
        record["unevaluated"] = result.has(sympy.Integral)
    Path(out).write_text(json.dumps(record), "utf-8")
    if result is None or record["unevaluated"]:
        return
    rng = random.Random(0)
    worst = 0.0
    try:
        derivative = sympy.diff(result, x)
        for _ in range(3):
            point = sympy.Rational(rng.randint(11, 29), 10)
            gap = (derivative - f).subs(x, point).evalf(30)
            scale = abs(complex(f.subs(x, point).evalf(30))) or 1.0
            worst = max(worst, abs(complex(gap)) / max(1.0, scale))
        record["derivative_check"] = "ok" if worst < 1e-12 else f"gap {worst:.3g}"
    except BaseException as exc:  # noqa: BLE001
        record["derivative_check"] = f"error {type(exc).__name__}"
    Path(out).write_text(json.dumps(record), "utf-8")


if __name__ == "__main__":
    main()
