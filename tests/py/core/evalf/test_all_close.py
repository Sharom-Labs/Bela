"""``all_close`` (``sympy.core.numbers``) against SymPy's."""

import importlib

import pytest
from compat_imports import import_compat

CASES = [
    "x, y",
    "x, 1.0*x",
    "x, x + 1e-10",
    "x, 1.0*x + 1e-10",
    "0.1*exp(x - y), exp(x - y)/10",
    "Float(1.5)/(x + 2) + 0.5/(x + 3), Float(1.5001)/(x + 2) + 0.5/(x + 3)",
    "Float(1.6)/(x + 2), Float(1.5)/(x + 2)",
    "exp(x)*2, exp(1.0*x)*2.0",
    "x**2, x**2.0",
    "sin(x), cos(x)",
    "pi, E",
    "Rational(1, 3), 0.333333",
    "[x, 1.0], [x, 1]",
    "(x, 2), (x, 2.000001)",
    "[x, 1], (x, 1)",
    "x + y, x + 1.0*y + 1e-9",
    "x*y, 1.0*x*y",
    "x + y + z, x + y",
    "2*x + 3, 2*x + 3.0001",
]


def run(name, src):
    M = import_compat(name)
    ac = importlib.import_module(name + ".core.numbers").all_close
    x, y, z = M.symbols("x y z")
    ns = {"x": x, "y": y, "z": z}
    ns.update(
        {
            k: getattr(M, k)
            for k in ("exp", "sin", "cos", "pi", "E", "Float", "Rational")
        }
    )
    a, b = eval(src, ns)
    try:
        return (ac(a, b), ac(a, b, rtol=1e-3, atol=1e-5), ac(b, a, rtol=0, atol=0))
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    expected = run("sympy", src)
    if src == "x, y":
        # Both upstream versions ignore the identities of argument-free
        # symbols. Keep the old observation literal before adopting the
        # documented exact-nonnumeric comparison on this unchanged input.
        assert expected == (True, True, True)
        expected = (False, False, False)
    assert run("sympy_bela", src) == expected
