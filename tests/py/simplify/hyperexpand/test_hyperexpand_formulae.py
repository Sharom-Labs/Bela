"""hyperexpand through the non-elementary formulas of SymPy's collection
(elliptic integrals, incomplete gamma, Bessel, error functions, Ei,
Fresnel, Shi, Chi, expint), at plain and polar arguments, and the
integrals that need them: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
import verified_sympy_bugs
from integral_answers import assert_same_or_as_good, plain_integral
from module_namespace import public

CASES = [
    "hyperexpand(hyper([S(1)/2, S(1)/2], [1], z))",
    "hyperexpand(hyper([-S(1)/2, S(1)/2], [1], z))",
    "hyperexpand(hyper([1], [3], z))",
    "hyperexpand(hyper([a], [2*a], z))",
    "hyperexpand(hyper([a], [a + 1], z))",
    "hyperexpand(hyper([S(1)/2, a], [S(3)/2, a + 1], z))",
    "hyperexpand(hyper([1, 1], [2, 2], z))",
    "hyperexpand(hyper([], [a], z))",
    "hyperexpand(hyper([], [S(5)/2], z))",
    "hyperexpand(hyper([S(3)/4], [S(3)/2, S(7)/4], z))",
    "hyperexpand(hyper([S(1)/4], [S(1)/2, S(5)/4], z))",
    "hyperexpand(hyper([S(1)/2], [S(3)/2, S(3)/2], z))",
    "hyperexpand(hyper([S(1)/2], [S(3)/2, S(3)/2], -z**2/4))",
    "hyperexpand(hyper([1, 1], [2, 2, S(3)/2], z))",
    "hyperexpand(hyper([1, 1, a], [2, 2, a + 1], z))",
    "hyperexpand(hyper([1, 1, 3], [2, 2, 4], z))",
    "hyperexpand(hyper([1], [S(3)/4, S(5)/4], z))",
    "integrate(sinh(x)/x, x)",
    "integrate(sin(2*x)/x, x)",
    "integrate(exp(x)/x, x)",
    "integrate(exp(-x)*x**a, x)",
    "integrate(exp(-x**2)*x**2, x)",
    # Fresnel bases at a negative polar argument (z**(1/4) roots)
    "hyperexpand(hyper((S(1)/4,), (S(5)/4, S(3)/2), -pi**2*x**4/16))",
    "hyperexpand(hyper((S(1)/4,), (S(1)/2, S(5)/4), -z))",
    "integrate(fresnelc(x), x)",
    "integrate(fresnels(x), x)",
    # branched functions of the basis see the polar factor
    "hyperexpand(hyper([1, 1], [2, 2, S(3)/2], -z))",
    "hyperexpand(hyper([], [S(3)/2], -z))",
    # try_lerchphi
    "hyperexpand(hyper([S(2)/3, 1], [S(5)/3], z))",
    "hyperexpand(hyper([1, 1, 1], [2, 2], z))",
    "hyperexpand(hyper([S(1)/2, 1, 1], [S(3)/2, S(3)/2], z))",
    # Slater's theorem with colliding poles (meijerint)
    "integrate(cos(x)/x, x)",
    "integrate(cosh(x)/x, x)",
    "integrate(sin(1/x), x)",
    "expand(log(x*exp_polar(I*pi/2)))",
    # a G argument's exp_polar factor
    "hyperexpand(hyper((-S(1)/2, S(3)/2), (S(5)/2,), x**2*exp_polar(I*pi)/5))",
    "hyperexpand(hyper((S(1)/2, S(1)/2), (S(3)/2,), x**2*exp_polar(I*pi)))",
    # compact support (p == q, delta <= 0) and connected domains ('nonrep')
    "hyperexpand(meijerg([], [1], [-1], [], z))",
    "integrate(x**2*sqrt(5 - x**2), x)",
    "integrate(x**4*sqrt(1 - x**2), x)",
    "integrate(sqrt(x)*(1 + x), x)",
    "integrate(asec(x), x)",
    "integrate(sqrt(sqrt(x) - 1), x)",
    "integrate(1/sqrt((x - I)**2 - 1), x)",
    "integrate(1/(x*sqrt(x**2 - 1)), (x, 1, 2))",
    "integrate(x**4*sqrt(1 - x**2), (x, -1, 1))",
]


def names(M):
    return {**public(M), "x": M.Symbol("x"), "z": M.Symbol("z"), "a": M.Symbol("a")}


def run(M, src):
    try:
        return M.srepr(eval(src, names(M)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_hyperexpand_formulae(src, sympy_reference):
    expected = sympy_reference.expected(src, lambda: run(sympy, src))
    expected = verified_sympy_bugs.corrected_srepr(
        ("test_hyperexpand_formulae", src), expected
    )
    actual = sympy_reference.measure("sympy_bela", src, lambda: run(sympy_bela, src))
    integral = plain_integral(src, names(sympy_bela))
    expected = verified_sympy_bugs.replaced(
        ("test_hyperexpand_formulae", src), expected, actual, integral
    )
    if integral:
        assert_same_or_as_good(*integral, actual, expected)
    else:
        assert actual == expected


@pytest.mark.parametrize(("a", "b"), [(2.0, 3), (2, 3.0), (2.0, 3.0)])
def test_hyperexpand_with_integral_float_parameters(a, b):
    s = sympy_bela
    z = s.Symbol("z", nonzero=True)
    result = s.hyperexpand(s.hyper([a], [b], z))
    # (2)_n / (3)_n = 2/(n+2). Integrating t*exp(z*t) from 0 to 1
    # and multiplying by 2 gives this entire function off its removable point.
    expected = 2 * ((z - 1) * s.exp(z) + 1) / z**2
    assert s.expand(result - expected) == 0
