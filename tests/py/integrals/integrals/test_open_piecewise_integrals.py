"""Integrals of pieces that can't be put in order don't raise."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x, y = s.symbols("x y")
a = s.Symbol("a", positive=True)
p = s.Symbol("p", real=True)


def test_a_substitution_that_cannot_be_undone():
    value = s.integrate(s.exp(-s.Abs(x - y)), (y, 0, s.oo), (x, 0, 2))
    assert value.has(s.Integral) or abs(s.N(value) - 3 - s.exp(-2)) < 1e-12


@pytest.mark.parametrize(
    ("f", "limits"),
    [
        (s.Abs(s.sin(p + y)), (y, 0, s.pi)),
        (s.Abs(s.cos(y) - p), (y, 0, s.pi)),
        (s.Abs(s.sin(y) + p), (y, 0, 2 * s.pi)),
        (s.sqrt(s.cos(p * y) ** 2), (y, 0, 1)),
        (s.Abs(s.sin(y)), (y, 0, a)),
    ],
)
def test_pieces_with_a_parameter(f, limits):
    value = s.integrate(f, limits)
    assert y not in value.free_symbols
    for at in (s.Rational(1, 3), 2):
        there = {p: at, a: at}
        g = s.lambdify(y, f.subs(there), "mpmath")
        end = float(s.N(s.sympify(limits[2]).subs(there)))
        expected = mp.quad(g, mp.linspace(0, end, 200))
        assert abs(s.N(value.subs(there).doit()) - expected) < 5e-3
