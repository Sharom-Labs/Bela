"""A variable known to be negative has the limits of a plain one at -oo."""

import pytest
from sympy_bela.sympy import Abs, Max, Rational, Symbol, exp, gruntz, limit, log, oo, sqrt

n = Symbol("n", negative=True)
p = Symbol("p", positive=True)


@pytest.mark.parametrize(
    "f, value",
    [
        (lambda x: sqrt(x**2 + 1) / x, -1),
        (lambda x: sqrt(x**2 + x) + x, -Rational(1, 2)),
        (lambda x: sqrt(x**2 + x) - x, oo),
        (lambda x: sqrt(4 * x**2 - 1) / (x + 1), -2),
        (lambda x: sqrt(x**4 + x) / x**2, 1),
        (lambda x: x * exp(x), 0),
        (lambda x: log(1 + exp(-x)) / x, -1),
        (lambda x: Abs(x) / (x + 1), -1),
        (lambda x: Max(x, -1), -1),
    ],
)
def test_negative_variable_at_minus_infinity(f, value):
    assert limit(f(n), n, -oo) == value
    assert limit(f(-p), p, oo) == value


def test_gruntz():
    assert gruntz(sqrt(n**2 + 1) / n, n, -oo) == -1
    assert gruntz(sqrt((n + 3) ** 2) / (n + 3), n, -3, "+") == 1
    assert gruntz(sqrt((n + 3) ** 2) / (n + 3), n, -3, "-") == -1
