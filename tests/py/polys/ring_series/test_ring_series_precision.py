"""Master #30699/#30706/#30711: precision is relative to output valuation."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.polys.domains import QQ
from sympy_bela.sympy.polys.puiseux import puiseux_ring
from sympy_bela.sympy.polys.ring_series import rs_nth_root, rs_pow, rs_trunc


@pytest.mark.parametrize("case", range(12))
def test_valuation_precision(case):
    _, x = puiseux_ring("x", QQ)
    rows = [
        (
            "root",
            8 * x + x**2 + x**3,
            3,
            3,
            2 * x ** QQ(1, 3) + x ** QQ(4, 3) / 12 + 23 * x ** QQ(7, 3) / 288,
        ),
        ("root", x + x**2, -1, 3, x**-1 - 1 + x - x**2),
        ("root", x**4 + x**5, 2, 2, 0 * x),
        ("root", x**4 + x**5, 2, 3, x**2),
        ("root", x**4 + x**5, 2, 4, x**2 + x**3 / 2),
        ("pow", x + x**2, -2, 3, x**-2 - 2 * x**-1 + 3 - 4 * x + 5 * x**2),
        (
            "pow",
            x**2 + x**3,
            -2,
            3,
            x**-4 - 2 * x**-3 + 3 * x**-2 - 4 * x**-1 + 5 - 6 * x + 7 * x**2,
        ),
        ("pow", x**-5 + x**-4, -1, 3, 0 * x),
        ("pow", x**-5 + x**-4, -1, 7, x**5 - x**6),
        (
            "pow",
            x + x**2,
            S.Rational(-1, 2),
            3,
            x ** QQ(-1, 2)
            - x ** QQ(1, 2) / 2
            + 3 * x ** QQ(3, 2) / 8
            - 5 * x ** QQ(5, 2) / 16,
        ),
        ("pow", x**-3 + x**-2, S.Rational(2, 3), 1, x**-2 + 2 * x**-1 / 3 - QQ(1, 9)),
        ("pow", x**2 + x**3, S.Rational(-1, 2), 1, x**-1 - QQ(1, 2)),
    ]
    kind, p, n, prec, expected = rows[case]
    actual = (rs_pow if kind == "pow" else rs_nth_root)(p, n, x, prec)
    assert actual == expected
    assert rs_trunc(actual, x, prec) == actual


def test_low_precision_fractional_power():
    _, x = puiseux_ring("x", QQ)
    assert rs_pow(x + x**2, S.Rational(1, 2), x, 1) == x ** QQ(1, 2)
    assert rs_pow(0 * x, S.Rational(1, 2), x, 3) == 0 * x


def test_formal_binomial_coefficients():
    # Independent exact binomial theorem: x^(v*n)*(1+x)^n.
    _, x = puiseux_ring("x", QQ)
    for v in (-3, -1, 1, 2):
        for n in (S.Rational(-2), S.Rational(-1, 2), S.Rational(2, 3), S.Rational(3)):
            prec = 4
            shift = S.Rational(v) * n
            expected = x.ring.zero
            for k in range(max(0, int(S.ceiling(prec - shift)))):
                coeff = S.binomial(n, k)
                exponent = shift + k
                expected += QQ(int(coeff.p), int(coeff.q)) * x ** QQ(
                    int(exponent.p), int(exponent.q)
                )
            assert rs_pow(x**v + x ** (v + 1), n, x, prec) == expected
