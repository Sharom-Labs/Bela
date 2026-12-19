"""Worktree-local cache of complete, successful upstream guard runs."""

import hashlib
import importlib.metadata
import importlib.util
import json
import os
import sys
import time
from importlib.machinery import PathFinder
from pathlib import Path

from reference_cache import atomic_json, digest

from just.gate.nightly_coverage import GUARD_ENV

ROOT = Path(__file__).resolve().parents[3]
COMMON = (
    "tests/py/support/guard_cache.py",
    "tests/py/support/guard_runs.py",
    "tests/py/sympy_suite_differences.txt",
    "just/testing/_guard_prestart.py",
    "bench/_sympy_redirect.py",
    "bench/_suite_process.py",
    "just/reference/sympy_adoptions.py",
)
INPUTS = {
    "suite": (
        "tests/py/sympy_suite_passing.txt",
        "tests/py/sympy_suite_full_files.json",
        "tests/py/guards/test_sympy_suite.py",
        "just/gate/nightly_coverage.py",
        "bench/sympy_suite.py",
        "bench/_suite_preload_bela.py",
    ),
    "doctests": (
        "tests/py/sympy_doctests_passing.txt",
        "tests/py/guards/test_sympy_doctests.py",
        "just/reference/sympy_doctests.py",
        "just/reference/_sympy_doctest_child.py",
        "just/reference/_sympy_doctest_report.py",
    ),
}


def _inputs(name):
    yield from (ROOT / path for path in (*COMMON, *INPUTS[name]))
    sympy_bela = importlib.util.find_spec("sympy_bela")
    native = PathFinder.find_spec("sympy_bela._sympy_bela", sympy_bela.submodule_search_locations)
    if native is None or native.origin is None:
        raise OSError("no built bela extension")
    yield Path(native.origin)
    # A Python-only compatibility change or locally edited upstream package
    # must miss even if version metadata and the extension have not changed.
    for package in (sympy_bela, importlib.util.find_spec("sympy")):
        root = Path(package.origin).parent
        yield from sorted(root.rglob("*.py"))
        if package is sympy_bela:
            yield from sorted(root.rglob("*.lark"))


def _key(name, params):
    settings = {
        key: value
        for key, value in os.environ.items()
        if key.startswith(("BELA_", "SYMPY_", "MPMATH_", "HYPOTHESIS_", "PYTHON"))
        and not key.startswith(("BELA_SLOTS_", "BELA_GATE_", "BELA_TEST_"))
        and key
        not in {
            "BELA_GUARD_PRESTART",
            "BELA_GUARD_CACHE_MODE",
            "BELA_REFERENCE_RUN_ID",
            GUARD_ENV,  # suite_parameters records the effective selection
            "SYMPY_SUITE_SLOW",  # set from params by the suite runner
        }
    }
    if name == "suite":
        settings.setdefault("SYMPY_SUITE_TIMEOUT", "120")
    else:
        settings.pop("SYMPY_SUITE_TIMEOUT", None)
    # PYTHONPATH can select a different package; test tool versions can also
    # affect execution (pytest marks, Hypothesis cases, optional dependencies).
    deps = sorted(
        (dist.metadata.get("Name", ""), dist.version)
        for dist in importlib.metadata.distributions()
    )
    hasher = hashlib.sha256(
        digest([name, params, settings, sys.version, sys.platform, deps]).encode()
    )
    for path in _inputs(name):
        with path.open("rb") as f:
            hasher.update(digest(str(path)).encode())
            hasher.update(hashlib.file_digest(f, "sha256").digest())
    return hasher.hexdigest()


def cached_run(name, params, mode, compute, passing):
    """Reuse only verified passing results; an unavailable cache is a miss.

    Keep one record per guard (no accumulation of large results per rebuild).
    Write atomically so simultaneous pytest sessions never see a partial run.
    """
    if mode == "live" or os.environ.get("BELA_GUARD_PROFILE_DIR"):
        return compute()
    started = time.perf_counter()
    try:
        key = _key(name, params)
    except (OSError, AttributeError, ImportError, ValueError):
        return compute()
    path = ROOT / "target" / "guard-cache" / f"{name}.json"
    try:
        record = json.loads(path.read_text(encoding="utf-8"))
        if record["key"] == key:
            if mode == "refresh":
                path.unlink(missing_ok=True)
            elif passing(record["value"]):
                elapsed_ms = 1000 * (time.perf_counter() - started)
                print(
                    f"SymPy {name} guard: cache hit ({elapsed_ms:.0f} ms)", flush=True
                )
                return record["value"]
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        pass
    result = compute()
    try:
        # Do not label a result with the old key if a build or edit happened
        # while the guard was running.
        if passing(result) and _key(name, params) == key:
            atomic_json(path, {"key": key, "value": result})
    except (OSError, AttributeError, ImportError, ValueError):
        pass
    return result
