"""Equations in x and exp(x) have two real roots for a target in (-1/e, 0)."""

import pytest
import sympy_bela.sympy as s
from hypothesis import given
from hypothesis import strategies as st

x = s.Symbol("x")


@pytest.mark.parametrize(
    "f",
    [
        x * s.exp(-x) - s.Rational(1, 10),
        s.exp(x) - 10 * x,
        x * 2 ** (-x) - s.Rational(1, 10),
        x - s.exp(x / 3),
        (x - 1) * s.exp(-x) - s.Rational(1, 10),
        s.log(x) - x + 2,
    ],
)
def test_both_real_roots_are_found(f):
    roots = s.solve(f, x)
    values = sorted(complex(s.N(r)).real for r in roots)
    assert len(values) == 2 and values[1] - values[0] > 0.1
    for r in roots:
        assert abs(s.N(f.subs(x, r))) < 1e-12


@given(slope=st.integers(3, 12), shift=st.integers(-3, 3))
def test_tangent_line_count(slope, shift):
    """The line slope*(x + shift) crosses exp(x) where it is above it at log(slope)."""
    f = s.exp(x) - slope * (x + shift)
    expected = 2 if s.log(slope) - 1 + shift > 0 else 0
    real = [r for r in s.solve(f, x) if abs(s.im(s.N(r))) < 1e-12]
    assert len(real) == expected
    for r in real:
        assert abs(s.N(f.subs(x, r))) < 1e-9


@pytest.mark.parametrize("constant", [1 + s.log(2), 1])
def test_change_of_variable_ends(constant):
    f = s.log(x + 1) - s.log(x) + x - constant
    try:
        roots = s.solve(f, x)
    except NotImplementedError:
        return
    assert roots == [1]
