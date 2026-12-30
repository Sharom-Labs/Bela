"""`enable` and `disable`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import inspect
import subprocess
import sys

import pytest

from tests.py.sage._support import bela  # isort:skip
import sage.all as sage
import sympy_bela.sage as module

x, k = sage.SR.var("x, k")
held_limit, held_solve = sage.limit, sage.solve


def ordinary():
    """What the session does without `algorithm="bela"`."""
    results = [
        sage.limit((x**2 - 49) / (x - 7), x=7),
        sage.limit(abs(x - 7) / (x - 7), x=7),
        sage.solve(x**2 == 7, x),
        sage.solve(x == 7, x, algorithm="nosuch"),
        sage.sum(k, k, 3, 9),
        sage.integrate(3 * x, x),
        inspect.signature(sage.limit),
        inspect.signature(sage.solve),
    ]
    for call in (
        lambda: sage.limit(3 * x, 7, 7),
        lambda: sage.limit(3 * x, x=7, algorithm="nosuch"),
        lambda: sage.sum(k, k, 3, 9, algorithm="nosuch"),
        lambda: sage.solve(x**2 == 7, 7),
        lambda: sage.integrate(3 * x, x, algorithm="nosuch"),
    ):
        with pytest.raises((TypeError, ValueError)) as caught:
            call()
        results.append((caught.type, str(caught.value)))
    return [str(r) for r in results]


def test_other_calls_stay_the_same():
    module.disable()
    before = ordinary()
    codes = sage.limit.__code__, sage.solve.__code__
    module.enable()
    module.enable()
    assert module.is_enabled()
    assert ordinary() == before
    copied = sage.limit
    module.disable()
    assert not module.is_enabled()
    assert ordinary() == before
    assert (sage.limit.__code__, sage.solve.__code__) == codes
    assert not vars(sage.limit).get("__wrapped__")
    assert copied(3 * x, x=7) == 21
    for call in (
        lambda: sage.integrate(3 * x, x, algorithm="bela"),
        lambda: copied(3 * x, x=7, algorithm="bela"),
        lambda: sage.sum(k, k, 3, 9, algorithm="bela"),
    ):
        with pytest.raises(ValueError):
            call()


def test_names_from_before(bela):
    assert held_limit(3 * x, x=7, **bela) == 21
    assert held_solve(3 * x == 21, x, **bela) == [x == 7]


def test_another_algorithm_of_this_name():
    from sage.symbolic.integration.integral import available_integrators

    module.disable()
    available_integrators["bela"] = print
    try:
        with pytest.raises(RuntimeError):
            module.enable()
        assert not module.is_enabled()
        module.disable()
        assert available_integrators["bela"] is print
    finally:
        del available_integrators["bela"]


def test_providers():
    found = module.algorithm_libraries()
    assert set(found) == {"sympy", "bela"}
    assert found["bela"].startswith("Bela ")


def test_importing_stays_apart():
    """The package does not import the module, and the module no SymPy."""
    code = (
        "import sys, sympy_bela; assert 'sympy_bela.sage' not in sys.modules;"
        "import sympy_bela.sage as m; m.algorithm_libraries(); assert not m.is_enabled();"
        "names = sys.modules; assert getattr(names.get('sympy'), '__name__',"
        " 'sympy_bela').startswith('sympy_bela')"
    )
    subprocess.run([sys.executable, "-c", code], check=True, timeout=120)
