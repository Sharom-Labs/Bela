"""Reference caching must never suppress execution of the implementation."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util

import pytest
from reference_cache import SEEDS, ReferenceCache

ROOT = Path(__file__).resolve().parents[4]
# Oracle computations per stored answer: one per fresh-state seed.
FILL = len(SEEDS)


@pytest.mark.parametrize(
    "file,function,arguments",
    [
        ("integrals/test_manual.py", "test_random_same_as_sympy", ("source", "steps")),
        (
            "series/test_limits.py",
            "test_same_as_sympy",
            ("file", "test", "setup", "source"),
        ),
        ("integrals/test_risch.py", "test_random_same_as_sympy", ("source",)),
        ("integrals/test_risch.py", "test_handpicked_same_as_sympy", ("source",)),
        (
            "integrals/test_risch.py",
            "test_subproblems_same_as_sympy",
            ("extension", "source"),
        ),
        (
            "functions/special/test_elliptic_integrals.py",
            "test_same_as_sympy",
            ("source",),
        ),
    ],
)
def test_cached_oracles_keep_every_bela_execution(
    file, function, arguments, tmp_path, monkeypatch
):
    spec = importlib.util.spec_from_file_location(
        "oracle_module", ROOT / "tests" / "py" / file
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    calls = []

    wrong = False

    def run(engine, *args):
        calls.append(engine)
        return "WRONG" if wrong and engine is module.sympy_bela else "expected result"

    monkeypatch.setattr(module, "run", run)
    cache = ReferenceCache(tmp_path, "cached", {"hash_seed": "0"})
    test = getattr(module, function)
    test(*arguments, sympy_reference=cache)
    test(*arguments, sympy_reference=cache)
    assert calls.count(module.sympy_bela) == 2
    assert calls.count(module.sympy) == FILL
    assert [event["engine"] for event in cache.events].count("sympy_bela") == 2
    assert [event["engine"] for event in cache.events].count("cache-hit") == 1
    wrong = True
    with pytest.raises(AssertionError):
        test(*arguments, sympy_reference=cache)
    assert calls.count(module.sympy_bela) == 3
    assert calls.count(module.sympy) == FILL


@pytest.mark.parametrize(
    "answer,cached",
    [
        ("ERR RecursionError", True),
        ("ERR ValueError", False),
        ("successful result", True),
    ],
)
def test_only_audited_elliptic_error_is_cached(answer, cached, tmp_path, monkeypatch):
    path = ROOT / "tests/py/functions/special/test_elliptic_integrals.py"
    spec = importlib.util.spec_from_file_location("elliptic_oracle", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    calls = []

    def run(engine, *args):
        calls.append(engine)
        return answer

    monkeypatch.setattr(module, "run", run)
    cache = ReferenceCache(tmp_path, "cached", {"hash_seed": "0"})
    source = "elliptic_e(z, x).series(x, n=3)"
    module.test_same_as_sympy(source, cache)
    module.test_same_as_sympy(source, cache)
    assert calls.count(module.sympy_bela) == 2
    assert calls.count(module.sympy) == (FILL if cached else 2)
    # A different recursion limit must not reuse a cached recursion failure.
    limit = module.sys.getrecursionlimit()
    monkeypatch.setattr(module.sys, "getrecursionlimit", lambda: limit + 100)
    module.test_same_as_sympy(source, cache)
    assert calls.count(module.sympy) == (2 * FILL if cached else 3)
    assert calls.count(module.sympy_bela) == 3


@pytest.mark.parametrize("error", [False, True])
def test_noncommutative_cache_preserves_live_execution_and_error_policy(
    error, tmp_path, monkeypatch
):
    import nc_cases

    calls = []

    def run(engine, case, *, reference=False):
        calls.append(engine)
        if error:
            return ("ERR " if reference else "") + "ValueError: unexpected"
        return "Matrix([[result]])"

    monkeypatch.setattr(nc_cases, "run", run)
    cache = ReferenceCache(tmp_path, "cached", {"hash_seed": "0"})
    nc_cases.check("case", cache)
    nc_cases.check("case", cache)
    assert calls.count(nc_cases.sympy_bela) == 2
    assert calls.count(nc_cases.sympy) == (2 if error else FILL)


@pytest.mark.parametrize("mode", ["cached", "live", "refresh"])
@pytest.mark.parametrize("error", [False, True])
def test_ntheory_cache_preserves_exact_types_live_mode_and_error_policy(
    mode, error, tmp_path, monkeypatch
):
    path = ROOT / "tests/py/ntheory/test_submodules.py"
    spec = importlib.util.spec_from_file_location("ntheory_oracle", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    native, oracle = object(), object()
    monkeypatch.setattr(module, "_BELA_NS", native)
    monkeypatch.setattr(module, "_SYMPY_NS", oracle)
    calls = []
    wrong = False

    def run(namespace, src):
        calls.append(namespace)
        if error:
            return ("error", "ValueError")
        # The repr alone must not conceal an incorrect result type.
        return ("WRONG" if wrong and namespace is native else "int", "42")

    monkeypatch.setattr(module, "run", run)
    cache = ReferenceCache(tmp_path, mode, {"hash_seed": "0"})
    for _ in range(2):
        module.test_same_as_sympy("source", cache)
    assert calls.count(native) == 2
    stored = {"cached": FILL, "refresh": 2 * FILL}.get(mode, 2)
    assert calls.count(oracle) == (2 if error else stored)
    assert len(list(tmp_path.glob("*.json"))) == (0 if error or mode == "live" else 1)
    if not error:
        wrong = True
        with pytest.raises(AssertionError):
            module.test_same_as_sympy("source", cache)


def test_limits_cache_restores_tuple_results(tmp_path, monkeypatch):
    path = ROOT / "tests/py/series/test_limits.py"
    spec = importlib.util.spec_from_file_location("limits_oracle", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    calls = []
    wrong = False

    def run(engine, *args):
        calls.append(engine)
        value = ("Symbol('x')", "Integer(42)")
        return list(value) if wrong and engine is module.sympy_bela else value

    monkeypatch.setattr(module, "run", run)
    cache = ReferenceCache(tmp_path, "cached", {"hash_seed": "0"})
    for _ in range(2):
        module.test_same_as_sympy("file", "test", "setup", "expr", cache)
    assert calls.count(module.sympy_bela) == 2
    assert calls.count(module.sympy) == FILL
    wrong = True
    with pytest.raises(AssertionError):
        module.test_same_as_sympy("file", "test", "setup", "expr", cache)
