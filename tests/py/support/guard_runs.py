"""The two upstream guards' runs: SymPy's own test files
(tests/py/guards/test_sympy_suite.py) and SymPy's docstring examples
(tests/py/guards/test_sympy_doctests.py) against bela.

Each guard's results come from one run of its whole list, which a module
fixture made when its first test ran. `just test` starts both runs as soon as
its Python stage starts instead (just/testing/_guard_prestart.py, beside pytest's
collection, which takes every worker its first ~15 s), and the fixtures wait
for those runs' results: the same runs, with the same lists, options and
environment, only started earlier. Without a prestarted run (any other
pytest invocation) a fixture runs it itself, as before.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import importlib.util
import json
import os
import re
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
GUARDS = ROOT / "tests" / "py"
# The directory of this session's prestarted runs (just/testing/test_python.py).
PRESTART = "BELA_GUARD_PRESTART"


def _only() -> list[str]:
    # `just test-quick` checks only the guarded tests of the SymPy files (or
    # directories) it names, e.g. SYMPY_SUITE_ONLY="discrete,core/tests/test_arit.py".
    return [p for p in os.environ.get("SYMPY_SUITE_ONLY", "").split(",") if p]


def _deferred_triggers():
    from just.gate.nightly_coverage import GUARD_ENV

    raw = os.environ.get(GUARD_ENV)
    return None if raw is None else tuple(json.loads(raw))


def suite_parameters(slow: bool, mode: str) -> dict:
    from just.gate.guard_impact import scoped_files, scoped_focused

    params = {"slow": slow, "mode": mode, "only": _only()}
    if (selected := scoped_files()) is not None:
        params["scoped_files"] = selected
    elif (triggers := _deferred_triggers()) is not None:
        params["deferred_triggers"] = list(triggers)
    if selected_slow := scoped_focused()["slow"]:
        params["scoped_slow"] = selected_slow
    return params


def suite_passing() -> list[str]:
    from just.gate.guard_impact import scoped_files
    from just.gate.nightly_coverage import deferred_guard

    passing = (GUARDS / "sympy_suite_passing.txt").read_text().split()
    if (scoped := scoped_files()) is not None:
        selected = set(scoped)
        visible = [node for node in passing if node.partition("::")[0] in selected]
        if missing := selected - {node.partition("::")[0] for node in visible}:
            raise ValueError(
                f"scoped upstream guards not in the pinned roster: {sorted(missing)}"
            )
        return visible
    only = tuple(_only())
    triggers = _deferred_triggers()
    if triggers is None:
        return [t for t in passing if not only or t.startswith(only)]
    return [
        node
        for node in passing
        if (file := node.partition("::")[0]).startswith(triggers)
        or (not deferred_guard(file) and (not only or node.startswith(only)))
    ]


def suite_fallbacks() -> dict:
    """File -> reason for needing earlier/non-guarded tests to establish state."""
    return json.loads((GUARDS / "sympy_suite_full_files.json").read_text())


def doctest_parameters() -> dict:
    from just.gate.guard_impact import scoped_focused

    return {
        "batch": DOCTEST_BATCH,
        "only": _only(),
        "modules": scoped_focused()["doctests"],
    }


def doctests_passing() -> list[str]:
    lines = (GUARDS / "sympy_doctests_passing.txt").read_text().split()
    passing = [line for line in lines if line]
    if modules := doctest_parameters()["modules"]:
        return [
            node for node in passing if any(node.startswith(m + ".") for m in modules)
        ]
    if only := _only():
        prefixes = ["sympy." + p.removesuffix(".py").replace("/", ".") for p in only]
        passing = [d for d in passing if any(d.startswith(p) for p in prefixes)]
    return passing


def suite_differences() -> dict:
    """Pinned exceptions to the suite and doctest rosters, not skip lists."""
    path = GUARDS / "sympy_suite_differences.txt"
    differences = {}
    for lineno, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        node, page, fingerprint, reason = raw.split("\t", 3)
        expected = json.loads(fingerprint)
        requoted = isinstance(expected, dict) and expected.keys() == {
            "old_source",
            "new_source",
        }
        if requoted:
            # Keep the ledger append-only when the runner corrects a quote.
            # A quote correction can't change what failed, where it failed,
            # or why that failure is an accepted difference.
            prior, prior_page, prior_reason = differences.get(node, (None, None, None))
            quote = (
                re.fullmatch(r"(fail: .*? \[line [1-9]\d*: )(.*)\]", prior)
                if isinstance(prior, str)
                else None
            )
            new_source = expected["new_source"]
            if (
                "::" not in node
                or not quote
                or quote[2] != expected["old_source"]
                or not isinstance(new_source, str)
                or "\n" in new_source
                or "\r" in new_source
                or not new_source
                or new_source == quote[2]
                or (page, reason) != (prior_page, prior_reason)
            ):
                raise ValueError(f"invalid source requote at {path}:{lineno}")
            expected = f"{quote[1]}{new_source}]"
        resolved = (
            expected == "pass"
            and node in differences
            and differences[node][0] != "pass"
        )
        valid = (
            resolved or (isinstance(expected, str) and expected.startswith("fail: "))
            if "::" in node
            else isinstance(expected, dict)
            and set(expected) == {"status", "index", "outcome", "got"}
            and expected["status"] in {"fail", "error"}
            and expected["outcome"] in {"fail", "error"}
        )
        if (
            not valid
            or not page.startswith("docs/known-differences/")
            or not reason.strip()
        ):
            raise ValueError(f"invalid documented difference at {path}:{lineno}")
        if node in differences and not (resolved or requoted):
            raise ValueError(f"duplicate documented difference for {node}")
        differences[node] = (expected, page, reason)
    return differences


def guard_failure(node, actual, differences, *, doctest=False):
    """Return a diagnostic if a guarded node misses its exact expectation."""
    if doctest:
        status = actual.get("status") if actual else None
        first = actual.get("first_failure", {}) if actual else {}
        actual = (
            {"status": status, **{k: first.get(k) for k in ("index", "outcome", "got")}}
            if status in {"fail", "error"}
            else status
        )
    if node not in differences:
        return None if actual == "pass" else f"expected pass, got {actual!r}"
    expected, page, reason = differences[node]
    if actual == expected:
        return None
    return f"expected {expected!r}, got {actual!r}; {reason} ({page})"


DOCTEST_BATCH = "25"


class GuardRunError(Exception):
    """A guard's runner failed (not a guarded test): message and output."""

    def __init__(self, message: str, output: str = ""):
        super().__init__(message)
        self.output = output


def _suite_module():
    spec = importlib.util.spec_from_file_location(
        "sympy_suite", ROOT / "bench" / "sympy_suite.py"
    )
    suite = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(suite)
    return suite


def suite_results(slow: bool, mode: str, run_id: str) -> dict:
    """Run the guarded SymPy test files: {file: {test: outcome}}; writes the
    timing reports (target/suite_times.json, suite_execution.json and the
    run's upstream.json)."""
    suite = _suite_module()
    passing = suite_passing()
    fallbacks = suite_fallbacks()
    # SymPy's @slow tests only with --slow (just test-full), as in SymPy.
    os.environ["SYMPY_SUITE_SLOW"] = "1" if slow else "0"
    os.environ["SYMPY_SUITE_FOCUSED_SLOW"] = json.dumps(
        suite_parameters(slow, mode).get("scoped_slow", [])
    )
    # A guarded test fails on a wrong result, not on a slow machine: under
    # a loaded gate, e.g. test_function_range1 (13 s alone; 308 s in SymPy)
    # crossed the 30 s discovery timeout.
    os.environ.setdefault("SYMPY_SUITE_TIMEOUT", "120")
    by_file = {}
    for test in passing:
        file, name = test.split("::", 1)
        by_file.setdefault(file, []).append(name)
    selected = (
        None
        if mode == "full"
        else {
            file: None if file in fallbacks else names
            for file, names in by_file.items()
        }
    )
    started = time.perf_counter()
    res = suite.run_files(sorted(by_file), selected=selected)
    wall_seconds = time.perf_counter() - started
    # Per-test bela times for `just test-py`'s slowest-tests report.
    report_dir = Path(os.environ.get("BELA_SUITE_REPORT_DIR", ROOT / "target"))
    out = report_dir / "suite_times.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(suite.TIMES))
    executed = sum(len(tests) for tests in suite.TIMES.values())
    extra = sum(
        name not in by_file[file]
        for file, tests in suite.TIMES.items()
        for name in tests
    )
    documented = {}
    for node, (expected, page, _) in suite_differences().items():
        file, separator, name = node.partition("::")
        if (
            separator
            and name in by_file.get(file, ())
            and expected != "pass"
            and res.get(file, {}).get(name) == expected
        ):
            documented[node] = page
    summary = {
        "mode": mode,
        "documented_failures": documented,
        "files": len(by_file),
        "startup_backend": suite.STARTUP_BACKEND,
        "sympy_preload": suite.PRELOAD_INFO,
        "startup_seconds_aggregate": {
            stage: sum(m.get(stage, 0.0) for m in suite.FILE_METRICS.values())
            for stage in (
                "sympy_import_seconds",
                "bela_import_seconds",
                "shim_seconds",
                "test_import_seconds",
            )
        },
        "wall_seconds": wall_seconds,
        "pool_wait_seconds_aggregate": sum(
            m["pool_wait_seconds"] for m in suite.FILE_METRICS.values()
        ),
        "child_seconds_aggregate": sum(
            m["child_seconds"] for m in suite.FILE_METRICS.values()
        ),
        "test_seconds_aggregate": sum(
            sum(times.values()) for times in suite.TIMES.values()
        ),
        "guarded_names": len(passing),
        "executed": executed,
        "unguarded_executed": extra,
        "file_metrics": {
            file: {
                **metrics,
                "test_seconds": sum(suite.TIMES.get(file, {}).values()),
            }
            for file, metrics in suite.FILE_METRICS.items()
        },
        "fallbacks": {
            file: reason for file, reason in fallbacks.items() if file in by_file
        },
    }
    out.with_name("suite_execution.json").write_text(json.dumps(summary, indent=2))
    from reference_cache import atomic_json

    metrics = report_dir / "test-metrics" / run_id
    atomic_json(metrics / "upstream.json", summary)
    return res


def doctest_results(directory: Path) -> dict:
    """Run just/reference/sympy_doctests.py over every SymPy module (in batches of
    DOCTEST_BATCH modules per process): {docstring id: result}."""
    out = Path(directory) / "doctests.json"
    params = doctest_parameters()
    filters = params["modules"] or (
        sorted({d.split(".")[1] for d in doctests_passing()}) if params["only"] else []
    )
    env = dict(os.environ)
    env.pop("VIRTUAL_ENV", None)
    cmd = [
        sys.executable,
        "just/reference/sympy_doctests.py",
        "--python",
        sys.executable,
        *filters,
        "--batch",
        DOCTEST_BATCH,
        "--work-dir",
        str(directory),
        "--preload",
    ]
    p = subprocess.run(
        [*cmd, "--json", str(out)],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    if p.returncode != 0 or not out.exists():
        raise GuardRunError(
            f"just/reference/sympy_doctests.py failed (exit {p.returncode})",
            p.stdout[-4000:] + p.stderr[-4000:],
        )
    result = json.loads(out.read_text())
    return {d["id"]: d for d in result["docstrings"]}


def _lock(path: Path):
    if str(ROOT / "just") not in sys.path:
        sys.path.insert(0, str(ROOT / "just"))
    from just.runtime._slots_lock import lock

    f = open(path, "a+b")  # noqa: SIM115 - held for the run's lifetime
    lock(f, 0.05)
    return f


def _run(name, params, compute, mode):
    from guard_cache import cached_run

    differences = suite_differences()

    def passing(value):
        if name == "suite":
            for node in suite_passing():
                file, test = node.split("::", 1)
                actual = value.get(file, {}).get(test)
                if actual == "skip(slow)" and not params["slow"]:
                    continue
                if guard_failure(node, actual, differences) is not None:
                    return False
            return True
        return all(
            guard_failure(item, value.get(item), differences, doctest=True) is None
            for item in doctests_passing()
        )

    return cached_run(name, params, mode, compute, passing)


def run_prestarted(
    name: str, directory: Path, params: dict, compute, *, mode="live"
) -> None:
    """In just/testing/_guard_prestart.py: hold ``name``'s lock while computing, then
    write its result (or the runner's failure) for the fixture."""
    directory = Path(directory)
    directory.mkdir(parents=True, exist_ok=True)
    held = _lock(directory / f"{name}.lock")
    try:
        (directory / f"{name}.started").write_text(json.dumps(params))
        try:
            record = {
                "params": params,
                "ok": True,
                "value": _run(name, params, compute, mode),
            }
        except GuardRunError as e:
            record = {
                "params": params,
                "ok": False,
                "error": str(e),
                "output": e.output,
            }
        except BaseException as e:  # noqa: BLE001 - reported by the fixture
            record = {
                "params": params,
                "ok": False,
                "error": f"{type(e).__name__}: {e}",
                "output": "",
            }
        from reference_cache import atomic_json

        atomic_json(directory / f"{name}.result.json", record)
    finally:
        held.close()  # releases the lock


# How long a fixture waits for a prestarted run to begin (it starts with the
# Python stage, long before pytest's collection ends).
START_TIMEOUT = 600


def obtain(name: str, params: dict, compute, *, mode="live"):
    """``name``'s results: the prestarted run's when this session has one
    with the same parameters, else ``compute()``. A prestarted run's
    runner failure raises GuardRunError as ``compute`` would."""
    directory = os.environ.get(PRESTART)
    if not directory:
        return _run(name, params, compute, mode)
    directory = Path(directory)
    try:
        listed = json.loads((directory / "started.json").read_text())
    except (OSError, ValueError):
        listed = None  # an older runner: everything was prestarted
    if listed is not None and name not in listed:
        return _run(name, params, compute, mode)  # prestarted other guards only
    started = directory / f"{name}.started"
    deadline = time.monotonic() + START_TIMEOUT
    while not started.exists():
        if time.monotonic() > deadline:
            raise GuardRunError(f"the prestarted {name} guard run never started")
        time.sleep(0.2)
    if json.loads(started.read_text()) != params:
        # Not this session's options (never from just test): run it here.
        return _run(name, params, compute, mode)
    _lock(directory / f"{name}.lock").close()  # waits for the run to end
    try:
        record = json.loads((directory / f"{name}.result.json").read_text())
    except (OSError, ValueError) as e:
        raise GuardRunError(f"the prestarted {name} guard run died: {e}") from e
    if not record["ok"]:
        raise GuardRunError(record["error"], record["output"])
    return record["value"]
