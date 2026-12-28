"""`lambdify` gives a `CRootOf` as a number, which no module has a name for."""

import cmath

import mpmath
import pytest
from sympy_bela.sympy import CRootOf, lambdify, symbols

x, t = symbols("x t")
REAL = CRootOf(x**5 - x - 1, 0)
COMPLEX = CRootOf(x**5 - x - 1, 1)
NEGATIVE = CRootOf(x**5 - x + 1, 0)


@pytest.mark.parametrize("modules", ["math", "cmath", "mpmath", "numpy", "sympy"])
@pytest.mark.parametrize("root", [REAL, COMPLEX, NEGATIVE])
def test_value_with_every_module(modules, root):
    if modules == "numpy":
        pytest.importorskip("numpy")
    value = complex(root.n())
    expected = value**2 * 3 - value
    found = lambdify(x, root**2 * x - root, modules)(3)
    assert cmath.isclose(complex(found), expected, rel_tol=1e-13)


def test_real_roots_stay_real():
    assert isinstance(lambdify(x, REAL * x, "math")(2.0), float)


def test_mpmath_follows_the_working_precision():
    f = lambdify(t, REAL + t, "mpmath")
    with mpmath.workdps(60):
        r = f(mpmath.mpf(0))
        assert abs(r**5 - r - 1) < mpmath.mpf(10) ** -55


def test_mpmath_tells_close_roots_apart():
    # Two roots at a distance of about 1e-28, and coefficients of 1e10.
    p = x**9 - 2 * (10**5 * x - 1) ** 2
    with mpmath.workdps(60):
        first, second = (lambdify(t, CRootOf(p, k) + t, "mpmath")(0) for k in (0, 1))
        assert first < mpmath.mpf(10) ** -5 < second
