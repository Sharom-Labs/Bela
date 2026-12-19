"""``CRootOf.eval_approx`` against SymPy's."""

import inspect

import mpmath
import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat

CASES = [
    ("x**3 - x + 1", 2),
    ("x**3 - x + 1", 15),
    ("x**5 - x - 1", 5),
    ("x**4 - 10*x**2 + 1", 8),
    ("3*x**3 + 2*x - 7", 4),
    ("x**6 + x + 1", 6),
    ("x**2 - 2", 30),
    ("x**7 - 3*x**2 + 1", 3),
]


def run(name, src, n):
    M = import_compat(name)
    x = M.Symbol("x")
    p = M.Poly(M.sympify(src), x)
    try:
        roots = p.all_roots()
        return [str(r.eval_approx(n)) for r in roots]
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ("error", type(e).__name__)


@pytest.mark.parametrize(("src", "n"), CASES)
def test_same_as_sympy(src, n):
    assert run("sympy_bela", src, n) == run("sympy", src, n)


@pytest.mark.parametrize("index", (0, 1, 2))
@pytest.mark.parametrize("digits", (6, 15, 25))
def test_root_mpmath_types_and_payload(index, digits):
    x = sympy_bela.Symbol("x")
    xr = sympy.Symbol("x")
    root = sympy_bela.CRootOf(x**3 - x - 1, index)
    reference = sympy.CRootOf(xr**3 - xr - 1, index)
    expected = reference.eval_approx(digits, return_mpmath=True)
    result = root.eval_approx(digits, return_mpmath=True)
    assert isinstance(result, mpmath.mpf if index == 0 else mpmath.mpc)
    # Digits past the requested ones depend on how far earlier calls in this
    # process refined the root's interval, in SymPy too.
    with mpmath.workdps(40):
        assert abs(result - expected) < mpmath.mpf(10) ** (-digits)
        assert abs(result**3 - result - 1) < 10 * mpmath.mpf(10) ** (-digits)
    # Symbolic Float results still round to the requested precision.
    actual = root.eval_approx(digits)
    assert isinstance(actual, sympy_bela.Basic) and str(actual) == str(
        reference.eval_approx(digits)
    )


def test_root_signature_and_context():
    x = sympy_bela.Symbol("x")
    root = sympy_bela.CRootOf(x**3 - x - 1, 0)
    reference = sympy.CRootOf(sympy.Symbol("x") ** 3 - sympy.Symbol("x") - 1, 0)
    assert inspect.signature(root.eval_approx) == inspect.signature(
        reference.eval_approx
    )
    with mpmath.workdps(30):
        result = root.eval_approx(25, return_mpmath=True)
        assert abs(result - reference.eval_approx(25, return_mpmath=True)) < 1e-25
