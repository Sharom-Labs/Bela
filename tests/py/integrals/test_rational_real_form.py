"""The logarithmic part of a rational integral ends when its real form would be huge."""

import time

import pytest

from sympy_bela.sympy import I, N, Rational, Symbol, integrate

x = Symbol("x")


@pytest.mark.parametrize(
    "denominator, elementary",
    [(x**5 + x + 1, True), (x**5 + x**4 + 1, True), ((x**3 - 3 * x + 1) * (x**2 + 2), False), ((x**2 + x + 1) * (x**4 + x + 1), False)],
)
def test_reducible_denominators(denominator, elementary):
    # The first took more than 25 s.
    start = time.process_time()
    answer = integrate(1 / denominator, x)
    assert time.process_time() - start < 10
    if elementary:
        assert not answer.has(I)
    derivative = answer.diff(x)
    for point in (Rational(5, 2), Rational(17, 5)):
        assert abs(N((derivative - 1 / denominator).subs(x, point), 15)) < 1e-12
