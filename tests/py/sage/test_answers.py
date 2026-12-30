"""Bound variables, branches, and results that SageMath cannot write.

Run with `just test-sage`.
"""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import pytest

from tests.py.sage._support import bela, close, number, same  # isort:skip
import sage.all as sage
from sage.all import (
    QQ,
    SR,
    ZZ,
    abs_symbolic,
    assume,
    cos,
    exp,
    integrate,
    laplace,
    limit,
    log,
    max_symbolic,
    pi,
    product,
    sgn,
    sin,
    solve,
    sqrt,
    zeta,
)
from sage.all import sum as sage_sum
from sympy_bela import sympy as sp
from sympy_bela.sage import ConversionError, to_bela, to_sage

x, y, k, m, n, a, s, t = SR.var("x, y, k, m, n, a, s, t")
oo = sage.oo
SIDES = [lambda v: v > 0, lambda v: v < 0, lambda v: v > 7]


@pytest.fixture(params=SIDES)
def assumed(request, bela):
    """Something about each variable that its range contradicts."""
    for v in (x, k, t):
        assume(request.param(v))
    return bela


# The variable of an integral is another one than that of `assume`.


def test_bound_variables_of_integrals(assumed):
    assert integrate(sgn(x), x, -3, 3, **assumed) == 0
    assert integrate(max_symbolic(x, 0), x, -3, 3, **assumed) == QQ(9) / 2
    assert integrate(sgn(x) * exp(-(x**2)), x, -oo, oo, **assumed) == 0
    assert close(number(integrate(sgn(x), x, -1, 5, **assumed)), 4)
    inner = integrate(sgn(x), x, -y, 2 * y, hold=True)
    assert close(number(integrate(inner, y, 0, 1, **assumed)), 0.5)


def test_bound_variables_of_sums_and_products(assumed):
    assert sage_sum(sgn(k), k, -3, 3, **assumed) == 0
    assert sage_sum(max_symbolic(k, 0), k, -3, 3, **assumed) == 6
    assert product(sgn(k), k, -3, -1, **assumed) == -1
    assert product(sgn(2 * k - 5), k, 1, 4, **assumed) == 1
    assert sage_sum(k, k, QQ(1) / 2, 3, **assumed) == QQ(9) / 2


def test_bound_variables_of_limits(assumed):
    assert str(limit(sgn(x), x=0, **assumed)) == "und"
    assert limit(sgn(x), x=0, dir="+", **assumed) == 1
    assert limit(sgn(x), x=0, dir="-", **assumed) == -1
    assert limit(sgn(x), x=-oo, **assumed) == -1
    assert limit(sgn(x), x=oo, **assumed) == 1
    assert limit(sgn(x), x=-2, **assumed) == -1
    assert limit(sqrt(x**2 + 1) / x, x=-oo, **assumed) == -1
    assert limit(sqrt(x**2 + x) - x, x=-oo, **assumed) == oo


def test_bound_variables_of_transforms(assumed):
    assert bool(laplace(sgn(t), t, s, **assumed) == 1 / s)
    assert bool(laplace(max_symbolic(t, 0), t, s, **assumed) == 1 / s**2)


def test_assumptions_about_free_variables_stay(bela):
    assume(a > 0)
    assert integrate(sgn(a), x, 0, 3, **bela) == 3
    assume(n, "integer")
    assert limit(sin(pi * n), n=oo, **bela) == 0


# Something else in the place of a variable.


@pytest.mark.parametrize("wrong", [ZZ(5), x + y, 2 * x, None])
def test_no_variable(bela, wrong):
    calls = [
        lambda: integrate(x**2, wrong, 0, 1, **bela),
        lambda: integrate(x**2, wrong, **bela),
        lambda: sage_sum(k, wrong, 0, 3, **bela),
        lambda: product(k, wrong, 0, 3, **bela),
        lambda: laplace(t, wrong, s, **bela),
        lambda: laplace(t, t, wrong, **bela),
        lambda: sage.inverse_laplace(1 / s, wrong, t, **bela),
        lambda: limit(x**2, wrong, 0, **bela),
        lambda: solve(x**2 == 1, wrong, **bela),
    ]
    for call in calls:
        with pytest.raises(ValueError):
            call()


def test_no_variable_of_integration(bela):
    with pytest.raises(ValueError, match="name the variable of integration"):
        integrate(sin(x), **bela)


# Numeric values, compared with quadrature or with Bela's own numbers.


@pytest.mark.parametrize(
    ("integrand", "low", "high"),
    [
        (x / (exp(x) - 1), 1, 3),
        (log(x) / (x - 1), 2, 5),
        (log(x - 1) / x, 9, 12),
        (x**2 / (exp(x) + 1), 0, 7),
        (x**3 / (exp(x) - 1), 1, 6),
        (abs_symbolic(x) * exp(sin(x)), -1, 1),
    ],
)
def test_numbers_of_integrals(bela, integrand, low, high):
    expected, _ = sage.numerical_integral(integrand, low, high)
    assert close(number(integrate(integrand, x, low, high, **bela)), expected, 1e-9)


def test_antiderivative_with_a_dilogarithm(bela):
    result = integrate(log(1 - x) / x, x, **bela)
    for low, high in ((-3, -1), (QQ(1) / 9, QQ(1) / 2)):
        expected, _ = sage.numerical_integral(log(1 - x) / x, low, high)
        assert close(number(result.subs(x=high)) - number(result.subs(x=low)), expected)


REAL = [sp.Rational(*r) for r in ((-13, 2), (-2, 1), (-1, 3), (1, 3), (5, 2), (21, 1))]
COMPLEX = [sp.Rational(1, 3) + 2 * sp.I / 3, sp.Rational(5, 2) - 3 * sp.I / 2]
WITH_CUTS = [
    "acos",
    "acosh",
    "asin",
    "asec",
    "acsc",
    "asech",
    "atanh",
    "acoth",
    "asinh",
    "acsch",
    "log",
    "sign",
    "Ei",
    "li",
    "loggamma",
    "Ci",
    "Chi",
    "airyai",
    "airybi",
    "digamma",
    "erfc",
]
WITH_ORDER = [
    *((sp.polylog, order) for order in (1, 2, 3, sp.Rational(5, 2))),
    *((sp.bessely, order) for order in (0, 1, 2, -1, sp.S.Half)),
    *((sp.besselj, order) for order in (0, 1, sp.S.Half)),
    *((sp.besselk, order) for order in (0, 1, sp.S.Half)),
    *((sp.uppergamma, order) for order in (0, -1, sp.S.Half)),
    *((sp.expint, order) for order in (1, 2, sp.S.Half)),
]


def right_number(value):
    assert close(number(to_sage(value)), complex(value.evalf(20)), 1e-9), value


@pytest.mark.parametrize("name", WITH_CUTS)
def test_values_of_exact_real_arguments(name):
    for argument in REAL + COMPLEX:
        if name in ("loggamma", "digamma") and argument == -2:
            continue  # a pole
        right_number(getattr(sp, name)(argument, evaluate=False))


@pytest.mark.parametrize(("kind", "order"), WITH_ORDER, ids=str)
def test_values_beyond_a_branch_point(kind, order):
    for argument in REAL + COMPLEX:
        right_number(kind(order, argument, evaluate=False))


def test_other_functions():
    half = sp.S.Half
    for value in (
        sp.binomial(half, sp.Rational(1, 3), evaluate=False),
        sp.binomial(sp.Rational(-13, 2), 2, evaluate=False),
        sp.lerchphi(1, 3, half),
        sp.lerchphi(-1, 2, sp.Rational(1, 3)),
        sp.lerchphi(half, 2, 1),
        sp.dirichlet_eta(3),
        sp.dirichlet_eta(half),
    ):
        right_number(value)


# Functions of a variable stay as they are, so that SageMath can use them.


@pytest.mark.parametrize(
    "expression",
    [
        *(sage.dilog(v) for v in (x, -x, 3 * x + 1, x**2)),
        *(sage.polylog(order, x) for order in (3, QQ(5) / 2)),
        *(sage.bessel_J(order, x) for order in (0, QQ(1) / 3)),
        *(sage.bessel_Y(order, x) for order in (0, QQ(1) / 3)),
        sage.bessel_I(QQ(1) / 3, x),
        *(sage.binomial(x, 3), sage.binomial(5, x)),
        *(sage.arccos(x), sage.arccosh(x), sage.arcsech(x)),
        *(sage.arctanh(x), sage.arccoth(x), sgn(x)),
    ],
    ids=str,
)
def test_functions_of_a_variable_keep_their_form(bela, expression):
    assert bool(to_sage(to_bela(expression)) == expression)
    assert str(sage_sum(expression, k, 1, 1, **bela)) == str(expression)


def test_bessel_functions_of_half_integer_order_keep_their_form():
    for order in (sp.S.Half, sp.Rational(5, 2)):
        for kind, name in ((sp.besselj, "bessel_J"), (sp.bessely, "bessel_Y")):
            found = to_sage(kind(order, sp.Symbol("x")))
            assert str(found) == f"{name}({order}, x)"


@pytest.mark.parametrize(
    ("integrand", "low", "high"),
    [(log(1 + x) / x, 1, 2), (sage.dilog(x), 0.1, 0.9), (sage.dilog(-x), 1, 2)],
)
def test_what_sagemath_does_with_antiderivatives(bela, integrand, low, high):
    found = integrate(integrand, x, **bela)
    # Simpson's rule on values that are computed one by one.
    steps = 200
    width = (high - low) / steps
    values = [number(found, x=low + j * width).real for j in range(steps + 1)]
    expected = values[0] + values[-1]
    expected += 4 * sum(values[1:-1:2]) + 2 * sum(values[2:-1:2])
    value, _ = sage.numerical_integral(found, low, high)
    assert close(value, expected * width / 3, 1e-7)
    curve = sage.plot(found, (x, low, high))
    assert len(curve[0].xdata) > 100
    assert limit(found, x=0, dir="+", **bela).is_zero()
    for at in (low, high):
        assert close(number(found.diff(x), x=at), number(integrand, x=at))
    assert "integrate" not in str(integrate(found, x, **bela))


@pytest.mark.parametrize("other", [log(x + 5), log(x**2 + 3)])
def test_antiderivatives_with_several_dilogarithms(bela, other):
    integrand = sage.arctan(3 * x) * other
    found = integrate(integrand, x, **bela)
    assert "hypergeometric" not in str(found)
    for at in (0.4, 1.7):
        assert close(number(found.diff(x), x=at), number(integrand, x=at), 1e-9)


# Arguments that belong to Bela.


def test_objects_of_bela_as_arguments(bela):
    there, step, end = to_bela(x), to_bela(k), to_bela(y)
    assert to_bela(there) is there and to_bela([there]) == [there]
    assert bool(integrate(x**2, there, 0, end, **bela) == y**3 / 3)
    assert bool(integrate(there**2, there, **bela) == x**3 / 3)
    assert limit(1 / x, there, sp.oo, **bela) == 0
    assert bool(limit(there**2, x=end, **bela) == y**2)
    assert bool(sage_sum(step, step, sp.Integer(1), end, **bela) == y * (y + 1) / 2)
    assert product(k, step, sp.Integer(2), 4, **bela) == 24
    assert bool(laplace(to_bela(t), to_bela(t), to_bela(s), **bela) == 1 / s**2)
    found = sage.inverse_laplace(1 / to_bela(s) ** 2, to_bela(s), to_bela(t), **bela)
    assert bool(found == t)
    assert solve(sp.Eq(there, 3), there, **bela) == [x == 3]
    with pytest.raises(ValueError):
        integrate(x, sp.Integer(5), **bela)


# Results that SageMath cannot write.


def test_sums_that_need_another_form(bela):
    found = sage_sum(1 / ((3 * k + 1) * (3 * k + 2)), k, 0, oo, **bela)
    assert close(number(found), 0.60459978807807261686)
    tail = sage_sum(1 / k**2, k, n, oo, **bela)
    for start in (1, 5):
        expected = number(pi**2 / 6) - sum(1 / j**2 for j in range(1, start))
        assert close(number(tail.subs(n=start)), expected)


def test_unevaluated_instead_of_an_error(bela):
    for integrand, v, low, high in (
        (abs(x) * exp(sin(x)), x, -1, 1),
        (sqrt(1 - x**2 - y**2), y, -sqrt(1 - x**2), sqrt(1 - x**2)),
    ):
        found = integrate(integrand, v, low, high, **bela)
        assert bool(found == integrate(integrand, v, low, high, hold=True))
    with pytest.raises(ConversionError):
        to_sage(sp.Interval(0, 1))
    with pytest.raises(ConversionError):
        integrate(sage.struve_H(1, x), x, **bela)


@pytest.mark.parametrize("whole", [True, False])
@pytest.mark.parametrize(("left", "right"), [(sin, sin), (cos, cos), (sin, cos)])
def test_products_of_waves(bela, whole, left, right):
    if whole:
        assume(m, "integer")
        assume(n, "integer")
    found = SR(integrate(left(m * x) * right(n * x), x, 0, 2 * pi, **bela))
    numbers = (-2, 0, 1, 2) if whole else (-1, 0, 1, QQ(1) / 2, QQ(5) / 3)
    for first in numbers:
        for second in numbers:
            wave = left(first * x) * right(second * x)
            expected = number(integrate(wave, x, 0, 2 * pi))
            assert abs(number(found.subs({m: first, n: second})) - expected) < 1e-10


# Assumptions with other numbers than 0.


def test_assumptions_decide_between_cases(bela):
    assume(a > 1)
    assert bool(sage_sum(1 / k**a, k, 1, oo, **bela) == zeta(a))
    sage.forget()
    assume(abs(a) < 1)
    assert bool(sage_sum(a**k, k, 0, oo, **bela) == 1 / (1 - a))
    sage.forget()
    assume(n > -1)
    found = integrate(x**n, x, **bela)
    assert bool(found == x ** (n + 1) / (n + 1))
    sage.forget()
    # This leaves both cases open.
    assume(n > -3)
    found = integrate(x**n, x, **bela)
    assert same(found.subs(n=2), x**3 / 3, [{"x": 1.3}])
    assert same(found.subs(n=-1), log(x), [{"x": 1.3}])


def test_assumptions_do_not_decide_about_bound_variables(bela):
    assume(k > 1)
    found = sage_sum(a**k, k, 0, oo, **bela)
    assert close(number(found.subs(a=QQ(1) / 2)), 2)
    assert "sum" in str(found.subs(a=3))


# Small things.


def test_equations_are_integrated_on_both_sides(bela, recwarn):
    assert str(integrate(x == 2, x, **bela)) == "1/2*x^2 == 2*x"
    assert not recwarn.list


def test_hold(bela):
    assert str(limit(sin(x) / x, x=0, hold=True, **bela)) == "limit(sin(x)/x, x, 0)"
    hold = SR.var("hold")
    assert limit(hold**2, hold=3, **bela) == 9


def test_more_inputs():
    values = [ZZ(1), QQ(1) / 2, sage.RR(2), oo, pi]
    assert to_sage(values) == values
    ring = sage.PolynomialRing(QQ, "u, w")
    u, w = ring.gens()
    there = to_bela(u**2 * w / 3 + 1)
    assert there.subs({"u": 3, "w": 5}) == 16
    [v] = sage.PolynomialRing(ZZ, "v").gens()
    assert to_bela(v**3 - 2).subs({"v": 3}) == 25
    with pytest.raises(ConversionError):
        to_bela(sage.PolynomialRing(sage.GF(5), "v").gen())
    vector = sage.vector([1, x])
    assert sage.vector(to_sage(to_bela(vector)).column(0)) == vector


def test_arithmetic_with_sagemath():
    there = to_bela(x)
    three, two = ZZ(3), ZZ(2)
    for value, expected in (
        (two * there, 6),
        (there / two, QQ(3) / 2),
        (1 / there, QQ(1) / 3),
        (ZZ(1) / there, QQ(1) / 3),
        (x - 5 * there, -12),
        (there**two, 9),
        (SR(there**2 + 1), 10),
        (sage.matrix(SR, [[there, 2]])[0, 0], 3),
        (sin(SR(there)) - sin(x), 0),
    ):
        assert to_sage(value).subs(x=three) == expected
