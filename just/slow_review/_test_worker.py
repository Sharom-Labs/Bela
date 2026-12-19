"""Run one upstream SymPy test function on one engine, timing only its body.

    python _test_worker.py ENGINE FILE TEST OUT_JSON [--profile PSTATS] [--numeric-attribution]

ENGINE is "sympy" (real SymPy) or "sympy_bela" (the SymPy-suite redirect from
bench/_sympy_redirect.py, the same loader, reviewed expectation edits
(just/reference/sympy_adoptions.py) and per-test seeding the guard harness
uses). Importing
the engine and the test module happens before the timer; only the call of the
undecorated test body is counted. Decorators that skip (``@SKIP``,
``@tooslow``) or flip the outcome (``@XFAIL``) are unwrapped, so the body
always runs and its own outcome is recorded.
"""

from __future__ import annotations

import importlib.util
import inspect
import json
import sys
import traceback
from contextlib import nullcontext
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT), str(ROOT / "bench"), str(ROOT / "just")]


def load(engine, base, rel):
    name = "sympy." + ".".join(Path(rel).with_suffix("").parts)
    path = base / rel
    import sympy.testing.pytest as framework
    from sympy_suite import accept_raises_arguments

    if engine == "sympy":
        accept_raises_arguments(framework)
        return importlib.import_module(name)
    from _sympy_redirect import install_redirect
    from sympy_suite import accept_bela_deprecation_class, accept_bela_deprecations

    from just.reference.sympy_adoptions import TEST_EDITS, test_source

    importing = [False]
    install_redirect(importing)
    accept_bela_deprecations(framework)
    accept_raises_arguments(framework)
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    importing[0] = True
    try:
        if rel in TEST_EDITS:
            # The guard harness's reviewed expectation edits (verified
            # corrections where SymPy 1.14's expectation is wrong).
            source = test_source(rel, path.read_text(encoding="utf-8"))
            exec(compile(source, str(path), "exec"), vars(module))  # noqa: S102
        else:
            spec.loader.exec_module(module)
        accept_bela_deprecation_class(module, rel, framework)
    finally:
        importing[0] = False
    return module


def without_skip(module, func):
    """A test whose body starts by calling ``skip(...)`` (SymPy's way to park
    a too-slow test) is recompiled without that statement, so the parked
    work runs. Other tests are returned unchanged."""
    import ast
    import textwrap

    try:
        source = textwrap.dedent(inspect.getsource(func))
    except (OSError, TypeError):
        return func
    try:
        # A module loaded from edited source (TEST_EDITS) can shift lines, so
        # getsource may return a fragment; such a test has no skip() to drop.
        tree = ast.parse(source)
    except SyntaxError:
        return func
    node = tree.body[0]
    if not isinstance(node, ast.FunctionDef):
        return func

    def is_skip(stmt):
        return (
            isinstance(stmt, ast.Expr)
            and isinstance(stmt.value, ast.Call)
            and getattr(stmt.value.func, "id", getattr(stmt.value.func, "attr", "")) == "skip"
        )

    if not any(is_skip(s) for s in node.body):
        return func
    node.body = [s for s in node.body if not is_skip(s)] or [ast.Pass()]
    node.decorator_list = []
    ast.increment_lineno(tree, func.__code__.co_firstlineno - 1)
    namespace = vars(module)
    exec(compile(tree, inspect.getsourcefile(func), "exec"), namespace)  # noqa: S102
    return namespace[node.name]


def main():
    engine, rel, test, out = sys.argv[1:5]
    profile_path = sys.argv[sys.argv.index("--profile") + 1] if "--profile" in sys.argv else None
    sys.path.insert(0, str(ROOT / "just/benchmarks"))
    import speed_counters as counters
    from _test_attribution import COUNTER_SCHEMA, TestAttribution

    read = counters.reader()
    import sympy  # real SymPy first: the redirect maps its loaded modules

    base = Path(sympy.__file__).resolve().parent
    record = {"engine": engine, "file": rel, "test": test}
    try:
        module = load(engine, base, rel)
        func = without_skip(module, inspect.unwrap(getattr(module, test)))
    except BaseException as exc:  # noqa: BLE001 - a failed load is an outcome
        record.update(status="load-error", error=f"{type(exc).__name__}: {str(exc)[:400]}")
        Path(out).write_text(json.dumps(record), encoding="utf-8")
        return
    # The guard harness's per-test state: cleared caches, Dummy counter,
    # random generators seeded from the test name.
    from sympy_suite import fresh_test_state

    fresh_test_state(engine)(test)
    profiler = None
    if profile_path:
        sys.path.insert(0, str(Path(__file__).resolve().parent))
        import _prof_hook

        profiler = _prof_hook.make(profile_path)
    attribution = TestAttribution(read, module) if "--numeric-attribution" in sys.argv[5:] else None
    with attribution if attribution is not None else nullcontext():
        begin = counters.stamp(read, reset_peak=True)
        if profiler:
            profiler.enable()
        try:
            func()
            status, error = "passed", None
        except BaseException as exc:  # noqa: BLE001 - the body's own outcome
            status = "failed"
            error = f"{type(exc).__name__}: {str(exc)[:400]}"
            tail = traceback.format_exception(exc)[-3:]
            record["traceback_tail"] = "".join(tail)[-1200:]
        if profiler:
            profiler.disable()
        cost = counters.delta(begin, read)
    if profiler:
        profiler.dump_stats(profile_path)
    if attribution is not None:
        record["counter_schema"] = COUNTER_SCHEMA
        cost = attribution.measurements(cost)
    record.update(status=status, error=error, **cost)
    Path(out).write_text(json.dumps(record), encoding="utf-8")


if __name__ == "__main__":
    main()
