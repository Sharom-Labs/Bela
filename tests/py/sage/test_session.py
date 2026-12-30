"""`enable` and `disable`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import inspect
import os
import subprocess
import sys

import pytest

from tests.py.sage._support import bela  # isort:skip
import sage.all as sage
import sympy_bela.sage as module

x, k, s = sage.SR.var("x, k, s")
held_limit, held_solve = sage.limit, sage.solve
held_product, held_simplify = sage.product, sage.simplify
held_laplace, held_inverse = sage.laplace, sage.inverse_laplace
FUNCTIONS = (
    *(sage.limit, sage.solve, sage.product, sage.simplify),
    *(sage.laplace, sage.inverse_laplace),
)


def ordinary():
    """What the session does without `algorithm="bela"`."""
    results = [
        sage.limit((x**2 - 49) / (x - 7), x=7),
        sage.limit(abs(x - 7) / (x - 7), x=7),
        sage.solve(x**2 == 7, x),
        sage.solve(x == 7, x, algorithm="nosuch"),
        sage.sum(k, k, 3, 9),
        sage.integrate(3 * x, x),
        sage.product(k, k, 3, 5),
        sage.laplace(x**3, x, s),
        (x**3).laplace(x, s),
        sage.inverse_laplace(3 / (s + 7), s, x),
        sage.simplify(x + sage.log(sage.exp(3))),
        (3 * x / x).simplify(),
        *map(inspect.signature, FUNCTIONS),
        inspect.signature(type(x).simplify),
        type(x).simplify.__doc__,
    ]
    for call in (
        lambda: sage.limit(3 * x, 7, 7),
        lambda: sage.limit(3 * x, x=7, algorithm="nosuch"),
        lambda: sage.sum(k, k, 3, 9, algorithm="nosuch"),
        lambda: sage.solve(x**2 == 7, 7),
        lambda: sage.integrate(3 * x, x, algorithm="nosuch"),
        lambda: sage.product(k, k, 3, 5, algorithm="nosuch"),
        lambda: sage.laplace(x, x, s, algorithm="nosuch"),
        lambda: sage.inverse_laplace(1 / s, s, x, algorithm="nosuch"),
        lambda: sage.simplify(x, algorithm="nosuch"),
        lambda: x.simplify(algorithm="nosuch"),
        lambda: x.simplify("nosuch"),
        lambda: x.simplify(algorithm="bela"),
        lambda: x.laplace(x, s, algorithm="nosuch"),
    ):
        with pytest.raises((TypeError, ValueError)) as caught:
            call()
        results.append((caught.type, str(caught.value)))
    return [str(r) for r in results]


def test_other_calls_stay_the_same():
    module.disable()
    before = ordinary()
    codes = [g.__code__ for g in FUNCTIONS]
    method = vars(type(x))["simplify"]
    module.enable()
    module.enable()
    assert module.is_enabled()
    assert ordinary() == before
    assert vars(type(x))["simplify"] is method
    copied = sage.limit
    module.disable()
    assert not module.is_enabled()
    assert ordinary() == before
    assert [g.__code__ for g in FUNCTIONS] == codes
    assert not any("__wrapped__" in vars(g) for g in FUNCTIONS)
    assert vars(type(x))["simplify"] is method
    assert copied(3 * x, x=7) == 21
    for call in (
        lambda: sage.integrate(3 * x, x, algorithm="bela"),
        lambda: copied(3 * x, x=7, algorithm="bela"),
        lambda: sage.sum(k, k, 3, 9, algorithm="bela"),
        lambda: sage.product(k, k, 3, 5, algorithm="bela"),
        lambda: sage.laplace(x, x, s, algorithm="bela"),
        lambda: sage.inverse_laplace(1 / s, s, x, algorithm="bela"),
        lambda: sage.simplify(x, algorithm="bela"),
    ):
        with pytest.raises(ValueError):
            call()


def test_names_from_before(bela):
    assert held_limit(3 * x, x=7, **bela) == 21
    assert held_solve(3 * x == 21, x, **bela) == [x == 7]
    assert held_product(k, k, 3, 5, **bela) == 60
    assert held_simplify(sage.sin(x) ** 2 + sage.cos(x) ** 2, **bela) == 1
    assert bool(held_laplace(x, x, s, **bela) == 1 / s**2)
    assert bool(held_inverse(1 / s**2, s, x, **bela) == x)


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


def test_algorithm_libraries():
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


def in_a_new_session(code):
    """Run lines without BELA_AUTO, and return what they print."""
    environment = {k: v for k, v in os.environ.items() if k != "BELA_AUTO"}
    done = subprocess.run(
        [sys.executable, "-c", code],
        env=environment,
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    # Not the traceback: it would show the source of SageMath.
    assert done.returncode == 0, done.stderr.strip().rpartition("\n")[2]
    return done.stdout.split()


@pytest.mark.parametrize("first", ["sage.all", "sympy_bela.auto"])
def test_bela_in_place_of_sympy(first):
    second = {"sage.all": "sympy_bela.auto", "sympy_bela.auto": "sage.all"}[first]
    assert in_a_new_session(
        f"import {first}, {second}\n"
        "from sage.all import *\n"
        "import sympy_bela.sage as m\n"
        "x, y = SR.var('x, y')\n"
        "for name in ('sympy', 'bela'):\n"
        "    m.enable()\n"
        "    assert integrate(cos(3*x), x, algorithm=name) == sin(3*x)/3\n"
        "    assert simplify(sin(x)**2 + cos(x)**2, algorithm=name) == 1\n"
        "print(type(x._sympy_()).__module__.partition('.')[0])\n"
        "print(*{v.split()[0] for v in m.algorithm_libraries().values()})\n"
        "print(len(solve_diophantine(x**2 - 9*y**2 == 7, solution_dict=True)))\n"
    ) == ["sympy_bela", "Bela", "4"]


def test_sympy_was_there_first():
    assert in_a_new_session(
        "from sage.all import *\n"
        "import sympy_bela.sage as m\n"
        "x = SR.var('x')\n"
        "assert integrate(cos(3*x), x, algorithm='sympy') == sin(3*x)/3\n"
        "try:\n"
        "    import sympy_bela.auto\n"
        "except ImportError as error:\n"
        "    print('before' in str(error))\n"
        "m.enable()\n"
        "assert integrate(cos(3*x), x, algorithm='bela') == sin(3*x)/3\n"
        "print(m.algorithm_libraries()['sympy'].split()[0])\n"
    ) == ["True", "SymPy"]


def test_a_version_without_unevaluated_transforms():
    """What another version of SageMath lacks doesn't stop the rest."""
    assert in_a_new_session(
        "import sage.all as sage\n"
        "from sage.calculus import calculus\n"
        "del calculus.dummy_laplace, calculus.dummy_inverse_laplace\n"
        "import sympy_bela.sage as m\n"
        "m.enable()\n"
        "s, t = sage.SR.var('s, t')\n"
        "assert sage.integrate(3*t**2, t, algorithm='bela') == t**3\n"
        "assert sage.laplace(t, t, s, algorithm='bela') == 1/s**2\n"
        "assert sage.inverse_laplace(1/s**2, s, t, algorithm='bela') == t\n"
        "try:\n"
        "    sage.laplace(sage.gamma(t), t, s, algorithm='bela')\n"
        "except m.ConversionError:\n"
        "    print('refused')\n"
    ) == ["refused"]
