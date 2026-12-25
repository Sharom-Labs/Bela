"""Values on both sides of a branch cut and on it, and sums and integrals
across poles, against direct evaluation."""

import mpmath
import pytest

from sympy_bela.sympy import (
    Chi, Ci, Ei, I, Integral, LambertW, N, Rational, Sum, Symbol, acoth, besseli, besselj, besselk, bessely, conjugate, cosh, csch,
    elliptic_e, elliptic_k, exp, expand_func, expint, hankel1, hankel2, hn1, hn2, hyper, integrate, jn, li, limit, log, loggamma,
    lowergamma, nan, oo, polylog, powdenest, powsimp, sech, simplify, sinh, sqrt, symbols, uppergamma, yn, zeta,
)

x, y, a = symbols("x y a")
k = Symbol("k", integer=True)
half, third = Rational(1, 2), Rational(1, 3)

ON_CUTS = [
    (lambda z: polylog(2, z), 2), (lambda z: polylog(3, z), 2), (Ei, -1), (li, half), (li, -1), (Ci, -1), (Chi, -1),
    (lambda z: expint(1, z), -1), (lambda z: expint(2, z), -1), (lambda z: expint(half, z), -1),
    (lambda z: besselj(third, z), -1), (lambda z: besseli(third, z), -1), (lambda z: bessely(0, z), -1),
    (lambda z: besselk(0, z), -1), (lambda z: besselk(1, z), -1), (lambda z: hankel1(0, z), -1), (lambda z: hankel2(0, z), -1),
    (elliptic_k, 2), (elliptic_e, 2), (lambda z: hyper((1, 2), (3,), z), 2), (lambda z: LambertW(z, -1), -Rational(1, 4)),
    (LambertW, -1), (lambda z: LambertW(z, 1), -1), (lambda z: zeta(Rational(3, 2), z), -half),
    (lambda z: uppergamma(third, z), -1), (lambda z: lowergamma(third, z), -1), (lambda z: besselj(2, z), -1), (loggamma, -half),
    (log, -1), (lambda z: jn(1, z), -1),
]


def close(value, right, tolerance=1e-6):
    return abs(complex(N(value, 20)) - complex(right)) < tolerance


@pytest.mark.parametrize("side", [I, -I, 2 * I - 1])
@pytest.mark.parametrize("f, point", ON_CUTS, ids=range(len(ON_CUTS)))
def test_limit_onto_a_branch_cut(f, point, side):
    tiny = Rational(1, 10**9)
    # `x -> 0+`, and the same path from the other end.
    assert close(limit(f(point + side * x), x, 0), N(f(point + side * tiny), 20))
    assert close(limit(f(point + side * x), x, 0, "-"), N(f(point - side * tiny), 20))


def test_limit_of_a_product_onto_two_branch_cuts():
    tiny = Rational(1, 10**9)
    on_cut = polylog(2, 2 + I * x)
    for other in (besselj(third, -1 - I * x), besselj(third, 1 + I * x), besselj(third, 2 - x), expint(half, -1 - I * x)):
        for side in ("+", "-"):
            at = tiny if side == "+" else -tiny
            assert close(limit(on_cut * other, x, 0, side), N((on_cut * other).subs(x, at), 20))


def test_limit_along_a_branch_cut_is_the_value_there():
    assert limit(Ei(x - 1), x, 0) == Ei(-1)
    assert close(limit(polylog(2, 2 + x), x, 0), N(polylog(2, 2), 20))
    assert close(limit(polylog(2, 2 + I / x), x, oo), N(polylog(2, 2 + I / 10**9), 20))


@pytest.mark.parametrize(
    "f, ends",
    [
        (lambda t: Ei(-1 + I * t), (0, 1)),
        (lambda t: polylog(2, 2 + I * t), (0, 1)),
        (lambda t: polylog(2, 2 - I * t), (0, 1)),
        # Across the cut in the middle.
        (lambda t: polylog(2, 2 + I * t), (-1, 1)),
        (lambda t: Ei(-1 + I * t), (-1, 2)),
        (lambda t: Ci(-1 - I * t), (0, 1)),
    ],
    ids=range(6),
)
def test_integral_from_a_branch_cut(f, ends):
    def value(t):
        # mpmath keeps its nodes, which are complex after an integral between
        # equal complex ends.
        return complex(N(f(Rational(str(mpmath.nstr(mpmath.re(t), 20)))), 20))

    result = integrate(f(x), (x, *ends))
    points = sorted({ends[0], 0, ends[1]})
    assert result.has(Integral) or close(result, mpmath.quad(value, points), 1e-5)


REAL_POLES = [
    (1 / (x**5 - x - 1), (0, 2)), (1 / (x**4 - x - 1), (0, 2)), (1 / (x**3 - x - 1), (0, 2)), (1 / (x**3 - x - 1), (2, 0)),
    (1 / (x * (log(x) ** 3 - 3 * log(x) + 1)), (1, 2)), (exp(x) / (exp(3 * x) - exp(x) - 1), (0, 1)),
    (exp(x) / (exp(3 * x) - 3 * exp(x) + 1), (0, 1)), (1 / (x**5 - x - 1), (0, oo)),
]


@pytest.mark.parametrize("f, ends", REAL_POLES, ids=range(len(REAL_POLES)))
def test_integral_across_a_pole_at_an_unsolvable_root(f, ends):
    result = integrate(f, (x, *ends))
    assert result is nan or result.has(Integral)


@pytest.mark.parametrize(
    "f, ends",
    [(1 / (x**5 - x - 1), (2, 3)), (1 / (x**5 - x - 1), (0, 1)), (exp(x) / (exp(3 * x) - exp(x) - 1), (1, 2))],
    ids=range(3),
)
def test_integral_beside_a_pole(f, ends):
    result = integrate(f, (x, *ends))
    right = mpmath.quad(lambda t: complex(N(f.subs(x, Rational(str(mpmath.nstr(mpmath.re(t), 20)))), 20)), ends)
    assert close(result, right)


def test_root_of_a_reciprocal():
    for f in (sqrt(1 + 1 / x), sqrt(2 + 3 / x), 1 / sqrt(1 + 1 / x), x * sqrt(1 + 1 / x), sqrt(1 + 1 / x) / x,
              (1 + 1 / x) ** Rational(3, 2)):
        result = integrate(f, x)
        assert not result.has(Integral)
        for point in (-3, -third, 2, I / 2, -1 + I / 3, -third - I / 5):
            assert close(result.diff(x).subs(x, point), N(f.subs(x, point), 20)), (f, point)
    whole = integrate(sqrt(1 + 1 / x), (x, -1, 1))
    assert close(whole, 2.2955871493926382 + mpmath.pi * 0.5j)
    assert close(integrate(sqrt(1 + 1 / x), (x, -1, 0)), mpmath.pi * 0.5j)


@pytest.mark.parametrize(
    "term, first",
    [(1 / ((k - 3) * (k - 4)), 1), (1 / ((k - 3) * (k - 5)), 1), (1 / (k * (k + 1)), -3), (1 / ((k - 3) * (k - 4) * (k - 6)), 0)],
    ids=range(4),
)
def test_sum_with_an_infinite_term(term, first):
    assert Sum(term, (k, first, oo)).doit().has(Sum)
    assert not Sum(term, (k, first, 200)).doit().is_finite
    n = Symbol("n", integer=True)
    assert Sum(term, (k, first, n)).doit().has(Sum)


def test_telescoping_sums_without_a_pole():
    assert Sum(1 / (k * (k + 1)), (k, 1, oo)).doit() == 1
    assert Sum(1 / ((k - 3) * (k - 4)), (k, 5, oo)).doit() == 1
    assert Sum(1 / ((k - half) * (k + half)), (k, 0, oo)).doit() == -2


def test_hurwitz_zeta_with_a_negative_factor():
    power = -Rational(3, 2)
    right = 2 * mpmath.sqrt(2) + 1j * mpmath.zeta(1.5, 0.5)
    assert close(Sum((half - k) ** power, (k, 0, oo)).doit(), right)
    assert close(Sum((k + half) ** power, (k, 0, oo)).doit(), mpmath.zeta(1.5, 0.5))
    general = Sum((y - k) ** power, (k, 0, oo)).doit()
    assert general.subs(y, half).has(Sum)
    assert close(general.subs(y, -half), 1j * mpmath.zeta(1.5, 0.5))


@pytest.mark.parametrize("n", [0, 1, 2])
def test_spherical_bessel_functions_of_negative_numbers(n):
    for point in (-1, 1, -Rational(5, 2), -1 + I, -1 - I):
        for f in (jn, yn):
            right = N(expand_func(f(n, x)).subs(x, point), 20)
            assert close(f(n, N(point, 25)), right)
            assert close(f(n, x).rewrite(besselj).subs(x, point), right)
        parts = N(expand_func(jn(n, x)).subs(x, point), 20), N(expand_func(yn(n, x)).subs(x, point), 20)
        assert close(hn1(n, N(point, 25)), N(parts[0] + I * parts[1], 20))
        assert close(hn2(n, N(point, 25)), N(parts[0] - I * parts[1], 20))
        assert close(hn1(n, x).rewrite(hankel1).subs(x, point), N(parts[0] + I * parts[1], 20))


def test_powdenest_keeps_the_principal_logarithm():
    general = powdenest(exp(a * (log(x) + log(y))))
    values = {x: -Rational(31, 10) + I / 2, y: -Rational(17, 10), a: -Rational(17, 10)}
    right = mpmath.exp(-1.7 * (mpmath.log(mpmath.mpc(-3.1, 0.5)) + mpmath.log(mpmath.mpc(-1.7))))
    assert close(general.subs(values), right)
    assert powdenest(exp(a * log(x))) == x**a
    assert powdenest(exp(2 * (log(x) + log(y)))) == x**2 * y**2
    p, q = symbols("p q", positive=True)
    assert powdenest(exp(a * (log(p) + log(q)))) == (p * q) ** a


@pytest.mark.parametrize("f", [sinh, cosh, sech, csch], ids=lambda f: f.__name__)
def test_hyperbolic_functions_of_acoth(f):
    for point in (-Rational(3, 10), Rational(3, 10), -3, 3, I / 2, -1 - I / 3):
        inner = N(acoth(point, evaluate=False), 25)
        assert close(f(acoth(x)).subs(x, point), N(f(inner), 20))


def test_conjugate_on_a_branch_cut():
    for f, point in ((loggamma, -half), (li, -2), (lambda z: uppergamma(third, z), -1), (lambda z: lowergamma(third, z), -1)):
        for at in (point, point + I / 3, -point):
            assert close(conjugate(f(x)).subs(x, at), complex(N(f(at), 20)).conjugate())
    p = Symbol("p", positive=True)
    assert conjugate(loggamma(p)) == loggamma(p)
    assert conjugate(li(1 + I)) == li(1 - I)


def test_powers_of_opposite_bases_combine_on_the_right_side():
    p = Symbol("p", positive=True)
    for base in (1 + I * p, 1 - I * p, -2 + I * p, -2 - I * p):
        for quotient in ((-base) ** third / base**third, (-base) ** third * base**third, sqrt(-base) / sqrt(base)):
            for combined in (powsimp(quotient), powdenest(quotient), simplify(quotient)):
                assert close(combined.subs(p, 2), N(quotient.subs(p, 2), 20))
    assert powsimp((-1 - I * p) ** third / (1 + I * p) ** third) == (-1) ** (-third)
    assert powsimp((-p) ** a * p**a, combine="exp") == (-1) ** a * p ** (2 * a)
