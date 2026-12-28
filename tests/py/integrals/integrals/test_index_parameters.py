"""An `Idx` or an indexed element is an ordinary parameter of an integral."""

import pytest
import sympy_bela.sympy as s

x, L = s.symbols("x L", real=True)
label = s.Symbol("n", integer=True)
m = s.Symbol("m", integer=True)
B = s.IndexedBase("B")


@pytest.mark.parametrize("n", [s.Idx(label, (0, s.oo)), s.Idx(label), s.Idx("n", 9)])
def test_trigonometric_products_over_a_period(n):
    first, second = s.sin(m * s.pi * x / L), s.sin(n * s.pi * x / L)
    value = s.integrate(first * second, (x, -L, L))
    assert value.has(n)
    for at_m, at_n, expected in [(2, 3, 0), (2, 2, L), (0, 1, 0), (-2, 2, -L)]:
        assert s.simplify(value.subs({m: at_m, n: at_n}) - expected) == 0


def test_moments_with_an_index_in_the_frequency():
    n = s.Idx(label, (0, s.oo))
    moment = s.integrate(x**2 * s.cos(n * x), (x, 0, s.pi))
    # 2*pi*(-1)**n/n**2, and pi**3/3 at n = 0.
    assert moment.subs(n, 0) == s.pi**3 / 3
    assert moment.subs(n, 2) == s.pi / 2
    assert moment.subs(n, 3) == -2 * s.pi / 9


def test_indexed_coefficients_and_sums_over_an_index():
    n, i = s.Idx(label, (0, s.oo)), s.Idx("i")
    assert s.integrate(B[n] * x * n, (x, 0, 2)) == 2 * n * B[n]
    total = s.integrate(s.Sum(B[i] * x, (i, 0, 2)), (x, 0, 2)).doit()
    assert total == 2 * (B[0] + B[1] + B[2])
    assert s.integrate(B[n] ** 2, B[n]) == B[n] ** 3 / 3
