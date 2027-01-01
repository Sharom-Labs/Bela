"""Owen's T function, which SymPy doesn't have."""

import math
import pickle
import subprocess
import sys

import mpmath
import numpy as np
import pytest
import sympy_bela
from scipy import special
from sympy_bela import from_bytes, owens_t, to_bytes
from sympy_bela.sympy import (
    Abs,
    Float,
    I,
    Integral,
    N,
    Rational,
    S,
    Symbol,
    atan,
    conjugate,
    erf,
    erfc,
    erfi,
    exp,
    integrate,
    lambdify,
    latex,
    limit,
    mathematica_code,
    nan,
    oo,
    parse_expr,
    pi,
    pretty,
    series,
    sqrt,
    srepr,
    symbols,
    sympify,
    zoo,
)
from sympy_bela.sympy.printing.numpy import SciPyPrinter

h, a, x = symbols("h a x")
r, s = symbols("r s", real=True)


def test_special_values():
    assert owens_t(h, 0) == 0
    assert owens_t(0, a) == atan(a) / (2 * pi)
    assert owens_t(0, 1) == Rational(1, 8)
    assert owens_t(oo, r) == owens_t(-oo, r) == 0
    assert owens_t(r, oo) == erfc(Abs(r) / sqrt(2)) / 4
    assert owens_t(r, -oo) == -erfc(Abs(r) / sqrt(2)) / 4
    assert owens_t(2 * I, I * oo) == Rational(1, 4) + I * erfi(sqrt(2)) / 4
    assert owens_t(2 * I, -I * oo) == -owens_t(2 * I, I * oo)
    # These hold only on one side of the plane.
    assert owens_t(h, oo).func is owens_t
    assert owens_t(nan, a) is owens_t(h, nan) is owens_t(zoo, a) is nan


@pytest.mark.parametrize("at", [0.3, 2, 9, -1.5, 1 + 2 * I])
def test_value_at_1(at):
    at = S(at)
    near = owens_t(at, 1 - Rational(1, 10**30)).evalf(25)
    assert abs(N(owens_t(h, 1).subs(h, at), 25) - near) < 1e-20
    assert owens_t(h, -1) == -owens_t(h, 1)


def test_symmetries():
    assert owens_t(-h, a) == owens_t(h, a)
    assert owens_t(h, -a) == -owens_t(h, a)
    assert owens_t(-h, -2 * a) == -owens_t(h, 2 * a)


def test_derivatives():
    assert owens_t(h, a).diff(a) == exp(-(h**2) * (a**2 + 1) / 2) / (
        2 * pi * (a**2 + 1)
    )
    expected = -sqrt(2) * exp(-(h**2) / 2) * erf(sqrt(2) * a * h / 2) / (4 * sqrt(pi))
    assert (owens_t(h, a).diff(h) - expected).simplify() == 0
    # Both, for a function of x, at a complex point.
    f = owens_t(x**2 + 1, 2 * x + I / 3)
    at, step = Rational(1, 3) + I / 5, Rational(1, 10**12)
    slope = (f.subs(x, at + step) - f.subs(x, at - step)) / (2 * step)
    assert abs(N(slope, 40) - N(f.diff(x).subs(x, at), 40)) < 1e-20


@pytest.mark.parametrize("digits", [15, 50, 120])
@pytest.mark.parametrize(
    "at",
    [(1, 2), (Rational(1, 7), -3), (2 + I, Rational(1, 2) - I / 3), (I, 2), (7, 1 + I)],
)
def test_evalf_is_the_integral(at, digits):
    value = owens_t(*at).evalf(digits)
    with mpmath.workdps(digits + 20):
        m, n = (mpmath.mpmathify(S(v).n(digits + 20)) for v in at)
        f = lambda u: (
            n * mpmath.exp(-m * m * (1 + (n * u) ** 2) / 2) / (1 + (n * u) ** 2)
        )
        expected = mpmath.quad(f, mpmath.linspace(0, 1, 9)) / (2 * mpmath.pi)
        found = mpmath.mpmathify(value.n(digits + 5))
        assert abs(found - expected) < abs(expected) * mpmath.mpf(10) ** (1 - digits)


def test_sides_of_the_cuts():
    above, below = owens_t(1, 2 * I), owens_t(1, -2 * I)
    tiny = Rational(1, 10**30)
    for n in (15, 40):
        assert abs(N(above - owens_t(1, 2 * I + tiny), n)) < 1e-14
        assert abs(N(above - owens_t(1, 2 * I - tiny), n) - S.Half) < 1e-14
        assert abs(N(below + above, n)) < 1e-14
    # As for the arctangent.
    assert abs(N(owens_t(Rational(1, 10**20), 2 * I) - atan(2 * I) / (2 * pi))) < 1e-14


def test_floats():
    assert owens_t(1.0, 2.0) == pytest.approx(0.0784681869930841, rel=1e-15)
    assert isinstance(owens_t(1.0, 2.0), Float)
    assert owens_t(Float("1.5", 40), Rational(1, 3)).evalf(40) != 0


def test_real_values_agree_with_scipy():
    grid = np.array([-9.5, -3.0, -1.0, -0.4, 0.0, 1e-8, 0.3, 0.99, 1.0, 1.01, 2.5, 8.0])
    m, n = np.meshgrid(grid, grid)
    # SciPy loses digits of the tiny values: nine are right.
    expected = special.owens_t(m, n)
    by_scipy = lambdify((h, a), owens_t(h, a), "scipy")
    assert (by_scipy(m, n) == expected).all()
    exact = [[float(owens_t(S(p), S(q)).evalf()) for p in grid] for q in grid]
    np.testing.assert_allclose(exact, expected, rtol=1e-9)


@pytest.mark.parametrize("modules", ["scipy", "mpmath", "bela"])
def test_lambdify_takes_complex_numbers(modules):
    f = lambdify((h, a), owens_t(h, a) + 1, modules)
    expected = complex(N(1 + owens_t(1 + I / 2, 2 - I / 4)))
    assert abs(complex(f(1 + 0.5j, 2 - 0.25j)) - expected) < 1e-14


def test_lambdify_keeps_the_precision_of_mpmath():
    f = lambdify((h, a), owens_t(h, a), "mpmath")
    with mpmath.workdps(50):
        found = f(mpmath.mpf(1), mpmath.mpf(2))
        assert abs(found - mpmath.mpf(str(owens_t(1, 2).evalf(60)))) < 1e-49


def test_facts():
    assert owens_t(r, s).is_real
    assert owens_t(h, a).is_real is None
    p = Symbol("p", positive=True)
    assert owens_t(r, p).is_positive
    assert owens_t(r, s).is_positive is None
    assert conjugate(owens_t(h, s)) == owens_t(conjugate(h), s)
    assert conjugate(owens_t(r, a)).has(conjugate)


def test_printing():
    e = owens_t(h, a)
    assert str(e) == repr(e) == "owens_t(h, a)"
    assert srepr(e) == "owens_t(Symbol('h'), Symbol('a'))"
    assert latex(e) == r"T\left(h, a\right)"
    assert latex(e**2) == r"T^{2}\left(h, a\right)"
    assert pretty(e) == "T(h, a)"
    assert mathematica_code(e) == "OwenT[h, a]"
    assert SciPyPrinter().doprint(e) == "scipy.special.owens_t(h, a)"


def test_it_can_be_stored():
    e = owens_t(h, a) + owens_t(2, x)
    assert from_bytes(to_bytes(e)) == e
    assert pickle.loads(pickle.dumps(e)) == e
    assert pickle.loads(pickle.dumps(owens_t)) is owens_t


def test_rewrite_as_an_integral():
    e = owens_t(1, Rational(1, 2)).rewrite(Integral)
    assert e.has(Integral) and not e.has(owens_t)
    assert abs(N(e) - N(owens_t(1, Rational(1, 2)))) < 1e-14


def test_limits_and_series():
    assert limit(owens_t(x, 2), x, 0) == atan(2) / (2 * pi)
    assert limit(owens_t(1, x), x, oo) == erfc(sqrt(2) / 2) / 4
    assert limit(owens_t(x, 2), x, oo) == 0
    assert limit(owens_t(1, x) / x, x, 0) == exp(-S.Half) / (2 * pi)
    first = series(owens_t(1, x), x, 0, 2).removeO()
    assert (first - x * exp(-S.Half) / (2 * pi)).simplify() == 0


def test_limits_where_the_value_is_simpler():
    assert limit(owens_t(1 + x, x / (x + 1)), x, 0) == 0
    assert limit(owens_t(x, x + 2), x, 0) == atan(2) / (2 * pi)
    assert limit(owens_t(1 + x, 1 + x), x, 0) == owens_t(1, 1)


def test_limits_onto_a_cut():
    on = owens_t(1, 2 * I)
    assert limit(owens_t(1, 2 * I + x), x, 0, "+") == on
    assert limit(owens_t(1, 2 * I + x), x, 0, "-") == on - S.Half
    assert limit(owens_t(1, x - 2 * I), x, 0, "-") == -on
    assert limit(owens_t(1, x - 2 * I), x, 0, "+") == S.Half - on


def test_it_is_a_name_of_bela_only():
    import sympy_bela.sympy as dialect

    assert "owens_t" in sympy_bela.__all__
    assert not hasattr(dialect, "owens_t")
    # Without it, no quadrature package is loaded by the import.
    code = "import sys, sympy_bela; sympy_bela.owens_t(1, 2); print('scipy' in sys.modules)"
    found = subprocess.run(
        [sys.executable, "-c", code], check=False, capture_output=True, text=True
    )
    assert found.stdout.strip() == "False", found.stderr


def test_sizes():
    assert owens_t(50, 1).evalf() == pytest.approx(
        float(special.owens_t(50, 1)), rel=1e-12
    )
    assert math.isclose(
        float(owens_t(Rational(1, 10**9), 10**12).evalf()), 0.25, rel_tol=1e-8
    )


@pytest.mark.parametrize("text", [str, srepr])
def test_printed_answers_are_read_back(text):
    for e in (owens_t(h, a), integrate(exp(x**2) / (x + 1), x), owens_t(1, 2) + h):
        assert sympify(text(e)) == e
        assert sympify(text(e), locals={"unused": x}) == e
        assert parse_expr(text(e)) == e
        assert parse_expr(text(e), local_dict={"x": x}) == e
        assert parse_expr(text(e), evaluate=False).has(owens_t)
    assert parse_expr("2 owens_t(h, a)", transformations="all") == 2 * owens_t(h, a)
    assert sympify("owens_t(-h, -a)") == -owens_t(h, a)
