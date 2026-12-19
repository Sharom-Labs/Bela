"""Limits at infinity of oscillating functions."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.series.limitseq import limit_seq

x = s.Symbol("x")
B = s.AccumBounds


@pytest.mark.parametrize(
    "f, value",
    [
        (s.sin(x) - s.sin(x + 1 / x), 0),
        (x * (s.sin(x + 1 / x) - s.sin(x)), B(-1, 1)),
        (s.cos(x) * s.exp(-x), 0),
        (s.sin(x) / x, 0),
        ((s.sin(x) ** 2 / x) ** (1 / x), B(0, 1)),
        (3 * s.sin(x) + 4 * s.cos(x + 1 / x), B(-5, 5)),
    ],
)
def test_one_phase(f, value):
    assert s.limit(f, x, s.oo) == value


# None of these tends to a number: there are poles, or growing swings, at
# arbitrarily large x.
@pytest.mark.parametrize(
    "f",
    [
        s.exp(-x) / s.sin(x),
        s.exp(-x) / s.cos(x),
        s.exp(-x) * s.tan(x),
        x**2 * s.Ci(x),
        s.sin(x) * s.log(x),
    ],
)
def test_no_limit(f):
    got = s.limit(f, x, s.oo)
    assert got.has(s.Limit) or isinstance(got, B)
    assert got.free_symbols <= {x}


def test_limit_seq_needs_a_growing_denominator():
    n = s.Symbol("n", integer=True, positive=True)
    got = limit_seq((s.sin(n) ** 2 / n) ** (1 / n), n)
    assert got in (None, 1) or isinstance(got, B)
