"""``import sympy_bela`` loads the core and defers the rest (sympy_bela._deferred)
without changing anything a program can observe."""

import json
import os
import subprocess
import sys
from pathlib import Path

import pytest
from pristine_python import PristinePython

FINGERPRINT = Path(__file__).parents[1] / "support" / "import_fingerprint.py"


def _run(code: str) -> str:
    out = subprocess.run(
        [sys.executable, "-c", code],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    assert out.returncode == 0, out.stderr
    return out.stdout


@pytest.fixture(scope="module")
def cold_imports():
    runner = PristinePython(
        cold=True, force_exec=os.getenv("BELA_IMPORT_SUBPROCESS") == "1"
    )
    try:
        yield runner
    finally:
        runner.close()


def _fingerprint(runner, scenario: str):
    out = runner.run_script(FINGERPRINT, [scenario])
    assert out.returncode == 0, out.stderr
    return json.loads(out.stdout)


@pytest.fixture(scope="module")
def immediate(cold_imports):
    return _fingerprint(cold_imports, "immediate")


def test_import_loads_only_the_core():
    loaded = json.loads(
        _run(
            "import json, sys, sympy_bela\n"
            "assert sys.modules['sympy_bela._deferred'].pending()\n"
            "print(json.dumps(sorted(sys.modules)))"
        )
    )
    for name in [
        "sympy_bela.functions",
        "sympy_bela.polys",
        "sympy_bela.solvers",
        "sympy_bela.printing",
        "sympy_bela.matrices",
        "sympy_bela.sets",
        "sympy_bela.simplify",
        "sympy_bela.utilities",
        "mpmath",
    ]:
        assert name not in loaded


def test_core_work_stays_deferred():
    _run(
        "import sys, sympy_bela\n"
        "from sympy_bela.core import Symbol, Integer\n"
        "x = Symbol('x')\n"
        "e = (x + Integer(2)) * x\n"
        "assert e.args and e.free_symbols == {x}\n"
        "from sympy_bela.core import S\n"
        "assert S.Zero is S.Zero\n"
        "assert sys.modules['sympy_bela._deferred'].pending()\n"
    )


def test_alias_install_leaves_the_facade_deferred():
    _run(
        "import sys, sympy_bela\n"
        "from sympy_bela import install_as_sympy\n"
        "install_as_sympy()\n"
        "assert 'sympy_bela.functions' not in sys.modules\n"
        "assert 'sympy_bela.solvers' not in sys.modules\n"
        "assert 'sympy' not in sys.modules\n"
        "assert sympy_bela.install_as_sympy is install_as_sympy\n"
    )


def test_first_submodule_import_releases_its_import_lock():
    _run(
        "import sys, sympy_bela\n"
        "assert sys.modules['sympy_bela._deferred'].pending()\n"
        "from sympy_bela import sympy\n"
        "assert not sys.modules['sympy_bela._deferred'].pending()\n"
        "x = sympy.Symbol('x')\n"
        "assert sympy.diff(x**2, x) == 2*x\n"
    )


@pytest.mark.parametrize(
    "scenario",
    [
        "attribute",
        "submodule",
        "from_core",
        "engine_class",
        "singleton",
        "dir",
        "core_dir",
        "star",
    ],
)
def test_state_matches_an_immediate_import(scenario, immediate, cold_imports):
    """Whatever first needs the rest (an attribute, a submodule import, a
    class the engine builds, a singleton of S, dir(), a star import), the
    state after is the one loading it at once leaves (the eager import)."""
    deferred = _fingerprint(cold_imports, scenario)
    differing = sorted(
        k
        for k in immediate.keys() | deferred.keys()
        if immediate.get(k) != deferred.get(k)
    )
    assert differing == []


def test_documented_state_matches_an_immediate_import(cold_imports):
    assert _fingerprint(cold_imports, "docs") == _fingerprint(
        cold_imports, "immediate_docs"
    )


def test_deferred_modules_register_nothing_visible_earlier(cold_imports):
    """What the deferred modules register into state the core created is
    keyed by their own classes (only reachable once they are loaded) or is
    accounted for by the deferral: none of it can be seen before."""
    assert _fingerprint(cold_imports, "audit") == []


def test_names_resolve_to_the_same_objects():
    code = (
        "import json, sys, sympy_bela\n"
        "sys.path.insert(0, {support!r})\n"
        "from import_fingerprint import describe, normalize_address_repr\n"
        "{prelude}\n"
        "ns = {{}}\n"
        "exec('from sympy_bela.sympy import *', ns)\n"
        "import sympy_bela.sympy as sympy_bela\n"
        "ns.pop('__builtins__')\n"
        "assert sorted(ns) == sorted(sympy_bela.__all__)\n"
        "assert all(ns[n] is getattr(sympy_bela, n) for n in ns)\n"
        "rep = lambda v: '' if callable(v) else normalize_address_repr(repr(v))\n"
        "print(json.dumps({{n: [describe(v), rep(v)] for n, v in ns.items()}}))"
    )
    support = str(FINGERPRINT.parent)
    lazy = json.loads(_run(code.format(support=support, prelude="")))
    eager = json.loads(
        _run(
            code.format(
                support=support, prelude="sys.modules['sympy_bela._deferred'].load()"
            )
        )
    )
    assert lazy == eager
    assert len(lazy) > 900


def test_missing_attribute_error():
    _run(
        """
import sys

import sympy_bela

def probe():
    try:
        sympy_bela.no_such_name
    except AttributeError as error:
        assert str(error) == "module 'sympy_bela' has no attribute 'no_such_name'"
        assert error.name == "no_such_name"
        assert error.obj is sympy_bela
    else:
        raise AssertionError("missing attribute did not raise")

pending = sys.modules['sympy_bela._deferred'].pending
assert pending()
probe()
assert not pending()
probe()
"""
    )


def test_deprecation_filter_keeps_its_place():
    """SymPyDeprecationWarning's filter sits where the import put it,
    behind filters added later, as when the rest loads at once."""
    code = (
        "import sys, warnings, sympy_bela\n"
        "{prelude}\n"
        "warnings.simplefilter('error')\n"
        "from sympy_bela.sympy.utilities.exceptions import sympy_deprecation_warning\n"
        "try:\n"
        "    sympy_deprecation_warning('old', deprecated_since_version='1.0',"
        " active_deprecations_target='t')\n"
        "except Warning as w:\n"
        "    print('raised', type(w).__name__)\n"
        "print([(f[0], getattr(f[2], '__name__', f[2])) for f in warnings.filters])\n"
    )
    lazy = _run(code.format(prelude=""))
    eager = _run(code.format(prelude="sympy_bela.sympy.Symbol"))
    assert lazy == eager
    assert lazy.startswith("raised SymPyDeprecationWarning")


def test_pickles_load_and_match():
    """Pickles from an eager import load where the rest is still deferred,
    and pickle back the same."""
    made = _run(
        "import pickle\nimport sympy_bela.sympy as sympy_bela\n"
        "x = sympy_bela.Symbol('x')\n"
        "e = sympy_bela.sin(x) + sympy_bela.Matrix([[x]])[0] * sympy_bela.Poly(x**2, x).as_expr()\n"
        "objs = [e, sympy_bela.S.Reals, sympy_bela.Poly(x**2, x)]\n"
        "print(pickle.dumps(objs, 4).hex())\n"
        "print(objs)\n"
    ).splitlines()
    loaded = _run(
        "import pickle, sys, sympy_bela\n"
        "assert sys.modules['sympy_bela._deferred'].pending()\n"
        f"objs = pickle.loads(bytes.fromhex({made[0]!r}))\n"
        "print(pickle.dumps(objs, 4).hex())\n"
        "print(objs)\n"
    ).splitlines()
    assert loaded == made


def test_import_time_budget():
    """Measured at about 30 ms (120 ms when everything loaded eagerly); the
    bound allows a loaded machine."""
    code = (
        "import time\n"
        "t = time.perf_counter()\n"
        "import sympy_bela\n"
        "print(time.perf_counter() - t)\n"
    )
    best = min(float(_run(code)) for _ in range(7))
    assert best < 0.075


THREADS_SCRIPT = Path(__file__).parents[1] / "support" / "import_threads.py"
#: Fresh processes of the threaded first load. A regression that lets the
#: loader take its own import's locks out of order showed in about one run
#: in 13, so this many make missing one very unlikely.
THREAD_RUNS = 100


def _threads_run(mode: str, seed: int) -> dict:
    try:
        out = subprocess.run(
            [sys.executable, str(THREADS_SCRIPT), mode, str(seed)],
            capture_output=True,
            text=True,
            timeout=60,
            check=False,
        )
    except subprocess.TimeoutExpired:
        return {"errors": [f"run {seed}: timed out (deadlock?)"]}
    if out.returncode != 0:
        return {"errors": [f"run {seed}: exit {out.returncode}: {out.stderr[-2000:]}"]}
    return json.loads(out.stdout)


@pytest.fixture(scope="module")
def eager_thread_state():
    eager = _threads_run("eager", 0)
    assert eager["errors"] == [] and eager["agree"]
    return eager["state"]


THREAD_BATCH_SIZE = 5


@pytest.mark.slow  # Rare lock-order races need all 100 independent starts.
@pytest.mark.timeout(330)  # Let every child in a batch reach its own 60 s deadline.
@pytest.mark.parametrize(
    "start",
    range(0, THREAD_RUNS, THREAD_BATCH_SIZE),
    ids=lambda start: f"bela-independent-{start:02}",
)
def test_threads_racing_the_first_load(start, eager_thread_state):
    """Release all 16 threads together and compare the result to an eager load.

    Each trial gets a fresh Python interpreter. xdist runs batches in
    parallel within its slot grant; within a batch only one child runs.
    """
    seeds = range(start, min(start + THREAD_BATCH_SIZE, THREAD_RUNS))
    runs = [(seed, _threads_run("threads", seed)) for seed in seeds]
    assert [(seed, r["errors"]) for seed, r in runs if r["errors"]] == []
    assert [seed for seed, r in runs if not r["agree"]] == []
    assert [seed for seed, r in runs if r["state"] != eager_thread_state] == []


def test_cached_singleton_waits_for_first_load():
    """Force the window after Reals enters S.__dict__ but before publication."""
    _run(
        """
import sys
from concurrent.futures import ThreadPoolExecutor
from queue import Queue
from threading import Event

import sympy_bela
from sympy_bela.core import S

deferred = sys.modules["sympy_bela._deferred"]
assert deferred.pending()
sys.setswitchinterval(1e-6)
ready = Event()
finish = Event()
outcome = Queue()
settle = deferred._settle_warning_filter
wait = deferred._wait_for_loader


def pause_loader():
    assert deferred._state == "loading"
    assert "Reals" in vars(S)
    ready.set()
    assert finish.wait(15), "loader was not released"
    settle()


def note_wait():
    outcome.put("waiting")
    wait()


def read_reals():
    try:
        value = S.Reals
        assert deferred._state == "loaded", f"cached S.Reals saw {deferred._state}"
        return value
    finally:
        outcome.put("returned")


deferred._settle_warning_filter = pause_loader
deferred._wait_for_loader = note_wait
with ThreadPoolExecutor(2) as pool:
    loader = pool.submit(deferred.load)
    try:
        assert ready.wait(15), "loader did not reach the cached singleton"
        reader = pool.submit(read_reals)
        first = outcome.get(timeout=15)
        if first == "returned":
            reader.result()  # surface the exact state observed before release
        assert first == "waiting", first
        assert not reader.done()
    finally:
        finish.set()
    assert loader.result()
    assert reader.result() is sympy_bela.sympy.Reals is S.Reals
"""
    )


def test_fingerprint_records_builtins_per_module_and_per_snapshot(monkeypatch):
    from types import ModuleType

    from import_fingerprint import module_state

    shared = {"shared": object()}
    names = ("_first", "_second", "_distinct")
    for name, builtins in zip(names, (shared, shared, {"distinct": object()})):
        module = ModuleType(name)
        module.__builtins__ = builtins
        monkeypatch.setitem(sys.modules, name, module)

    before = module_state(names)
    assert (
        before["reg _first.__builtins__"]
        == before["reg _second.__builtins__"]
        == ["'shared'"]
    )
    assert before["reg _distinct.__builtins__"] == ["'distinct'"]
    shared["new"] = object()
    assert module_state(names)["reg _first.__builtins__"] == ["'new'", "'shared'"]
    assert before["reg _first.__builtins__"] == ["'shared'"]


@pytest.mark.parametrize("address", ["0x10abcdef", "0x00007FFAD00C3310"])
def test_repr_only_normalizes_object_addresses(address):
    from import_fingerprint import normalize_address_repr

    assert normalize_address_repr(f"[<sentinel object at {address}>, 17]") == (
        "[<sentinel object>, 17]"
    )
    assert normalize_address_repr("Hex(0x1), 'value at 0xFF'") == (
        "Hex(0x1), 'value at 0xFF'"
    )
