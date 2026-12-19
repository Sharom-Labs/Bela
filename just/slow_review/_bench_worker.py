"""Run sympy_benchmarks (asv-style) cases on one engine.

    python _bench_worker.py ENGINE REPO list OUT_JSON
    python _bench_worker.py ENGINE REPO run CASE_ID OUT_JSON [--profile PSTATS]

ENGINE "sympy_bela" calls ``sympy_bela.install_as_sympy()`` first, the path a user
takes. CASE_ID is ``package.module:Class.method[i]`` where ``i`` indexes the
product of the class's asv ``params``. ``setup`` runs before the timer and
``teardown`` (which checks results against references where a benchmark has
them) after it; only the benchmark method is counted.
"""

from __future__ import annotations

import importlib
import inspect
import itertools
import json
import sys
import traceback
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PACKAGES = ("benchmarks", "slow_benchmarks")


def combos(cls):
    params = getattr(cls, "params", None)
    if params is None or not isinstance(params, (list, tuple)):
        return [()]
    if params and all(isinstance(p, (list, tuple)) for p in params):
        return list(itertools.product(*params))
    return [(p,) for p in params]


def modules(repo: Path):
    for package in PACKAGES:
        for path in sorted((repo / package).rglob("*.py")):
            rel = path.relative_to(repo).with_suffix("")
            if "tests" in rel.parts or rel.name == "__init__":
                continue
            yield ".".join(rel.parts)


def cases(repo: Path):
    rows, errors = [], []
    for name in modules(repo):
        try:
            module = importlib.import_module(name)
        except BaseException as exc:  # noqa: BLE001 - recorded, not fatal
            errors.append({"module": name, "error": f"{type(exc).__name__}: {exc}"[:300]})
            continue
        for cls_name, cls in vars(module).items():
            if not inspect.isclass(cls) or cls.__module__ != name or cls_name.startswith("_"):
                continue
            methods = [m for m in dir(cls) if m.startswith("time_")]
            for method in methods:
                for index, combo in enumerate(combos(cls)):
                    rows.append(
                        {
                            "case": f"{name}:{cls_name}.{method}[{index}]",
                            "params": repr(combo)[:200],
                        }
                    )
    return rows, errors


def shown(value):
    try:
        text = repr(value)
    except BaseException as exc:  # noqa: BLE001
        return f"<repr failed: {type(exc).__name__}>"
    return text[:4000]


def main():
    engine, repo, mode = sys.argv[1:4]
    repo = Path(repo)
    sys.path.insert(0, str(ROOT / "just/benchmarks"))
    import speed_counters as counters

    read = counters.reader()
    if engine == "sympy_bela":
        import sympy_bela

        sympy_bela.install_as_sympy()
    import sympy  # noqa: F401 - engine import outside the timer

    sys.path.insert(0, str(repo))
    if mode == "list":
        rows, errors = cases(repo)
        Path(sys.argv[4]).write_text(json.dumps({"cases": rows, "errors": errors}), "utf-8")
        return
    case, out = sys.argv[4], sys.argv[5]
    profile_path = sys.argv[sys.argv.index("--profile") + 1] if "--profile" in sys.argv else None
    name, _, rest = case.partition(":")
    qual, _, index = rest.partition("[")
    cls_name, method = qual.split(".")
    record = {"engine": engine, "case": case}
    try:
        cls = getattr(importlib.import_module(name), cls_name)
        combo = combos(cls)[int(index.rstrip("]"))]
        obj = cls()
        if hasattr(obj, "setup"):
            obj.setup(*combo)
        bound = getattr(obj, method)
    except BaseException as exc:  # noqa: BLE001
        record.update(status="load-error", error=f"{type(exc).__name__}: {str(exc)[:400]}")
        Path(out).write_text(json.dumps(record), "utf-8")
        return
    profiler = None
    if profile_path:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import _prof_hook

        profiler = _prof_hook.make(profile_path)
    begin = counters.stamp(read, reset_peak=True)
    if profiler:
        profiler.enable()
    try:
        value = bound(*combo)
        status, error = "passed", None
    except BaseException as exc:  # noqa: BLE001
        value, status = None, "failed"
        error = f"{type(exc).__name__}: {str(exc)[:400]}"
        record["traceback_tail"] = "".join(traceback.format_exception(exc)[-3:])[-1200:]
    if profiler:
        profiler.disable()
    cost = counters.delta(begin, read)
    if profiler:
        profiler.dump_stats(profile_path)
    record["result"] = shown(value)
    if isinstance(getattr(obj, "values", None), dict):
        record["values"] = shown(obj.values)
    if hasattr(obj, "teardown") and status == "passed":
        try:
            obj.teardown(*combo)
            record["teardown"] = "ok"
        except BaseException as exc:  # noqa: BLE001
            record["teardown"] = f"{type(exc).__name__}: {str(exc)[:300]}"
    record.update(status=status, error=error, **cost)
    Path(out).write_text(json.dumps(record), "utf-8")


if __name__ == "__main__":
    main()
