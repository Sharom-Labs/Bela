"""Continuous fuzz seed 186, case 2: a symbolic power can precede the cutoff."""

import pytest
import sympy_bela.sympy as sr


def test_archived_series_keeps_symbolic_power_and_constant():
    x = sr.Symbol("x")
    k = sr.Symbol("k", integer=True)
    r = sr.Symbol("r", real=True)
    constant = sr.assoc_legendre(5 / r, 1, sr.I * k)
    expression = sr.sin(-2) * (constant + (x / sr.GoldenRatio) ** k)
    expected = -sr.sin(2) * constant - x**k * sr.GoldenRatio**(-k) * sr.sin(2)
    assert sr.series(expression, x, 0, 2) == expected


def test_series_does_not_discard_a_power_with_unknown_degree():
    x = sr.Symbol("x")
    k = sr.Symbol("k", integer=True)
    for n in range(4):
        assert sr.series(x**k, x, 0, n) == x**k
        assert sr.series(x + x**k, x, 0, n) == x + x**k
        with pytest.raises(NotImplementedError):
            sr.O(x**n, x).contains(x**k)
    expanded = sr.series(x**k, x, 0, 2)
    for degree in (-2, -1, 0, 1):
        assert expanded.subs(k, degree) == sr.series(x**degree, x, 0, 2) == x**degree


def test_series_keeps_proved_order_comparisons():
    x = sr.Symbol("x")
    p = sr.Symbol("p", integer=True, positive=True)
    assert sr.series(x**-p, x, 0, 2) == x**-p
    remainder = sr.O(x**2, x)
    for degree in (2, 3, p + 1):
        assert sr.series(x**degree, x, 0, 2) == remainder
        assert remainder.contains(x**degree) is True
    assert remainder.contains(x) is False
