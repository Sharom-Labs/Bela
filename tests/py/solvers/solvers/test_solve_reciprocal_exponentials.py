"""Independent and shared generators in sums of reciprocal exponentials."""

import pytest
import sympy_bela.sympy as s
from hypothesis import given
from hypothesis import strategies as st

x = s.Symbol("x")
r = s.Symbol("r", real=True)


@given(
    p=st.integers(-3, 3),
    gap=st.integers(1, 6),
    a=st.integers(1, 6),
    b=st.integers(1, 6),
)
def test_independent_reciprocal_exponentials_decline(p, gap, a, b):
    # The arguments have poles at p and p+gap, so neither is an affine
    # function of the other, even when their residues coincide.
    f = s.exp(-a / (x - p)) + 2 * s.exp(-b / (x - p - gap)) - s.Rational(1, 2)
    with pytest.raises(
        NotImplementedError, match="No algorithms are implemented to solve equation"
    ):
        s.solve(f, x, simplify=True)


def test_shared_reciprocal_exponential_generator_still_solves():
    u = s.exp(-1 / (r - 3))
    f = 2 * u + 3 * s.exp(-2 / (r - 3)) - 1
    (root,) = s.solve(f, r)
    assert (root - (3 + 1 / s.log(3))).simplify() == 0
    assert f.subs(r, root).simplify() == 0


@pytest.mark.parametrize("take_log", [False, True])
def test_reciprocal_sine_discards_the_infinite_formal_root(take_log):
    p = s.Symbol("p", positive=True)
    a = s.log(p) if take_log else p
    f = s.sin(a / x)
    assert s.solve(f, x) == [a / s.pi]
    assert s.solve(f, x, check=False) == [s.zoo * a, a / s.pi]


@pytest.mark.slow
def test_bubble_point_equation_declines_symbolically_and_has_a_numeric_root():
    f = (
        429133787.110874 * s.exp(-2788.51 / (x - 52.36))
        + 782687755.282661 * s.exp(-3346.65 / (x - 57.84))
        - 1.0
    )
    with pytest.raises(
        NotImplementedError, match="No algorithms are implemented to solve equation"
    ):
        s.solve(s.Eq(f, 0), x, simplify=True)
    root = s.nsolve(f, x, 200, prec=45)
    assert 192 < root < 193
    exact = f.replace(lambda value: value.is_Float, s.Rational)
    assert abs(exact.subs(x, s.Rational(root)).evalf(40)) < s.Rational(1, 10**39)
