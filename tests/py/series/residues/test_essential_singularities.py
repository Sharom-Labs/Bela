"""Residues where the function has no pole, or one that is hard to see."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x = s.Symbol("x")


def around(f, x0, radius=0.25):
    """The residue as an integral over a circle."""
    g = s.lambdify(x, f, "mpmath")
    center = mp.mpmathify(s.N(x0))

    def integrand(t):
        d = radius * mp.expjpi(2 * t)
        return g(center + d) * d

    return mp.quad(integrand, mp.linspace(0, 1, 9))


@pytest.mark.parametrize(
    "f",
    [
        x**2 * s.exp(1 / x),
        s.exp(1 / x),
        s.exp(-1 / x**2) / x,
        s.sin(1 / x),
        s.cos(1 / x) / x,
        s.exp(1 / x) * (x + x**3) * s.cos(2 / x),
    ],
)
def test_essential_singularity(f):
    assert abs(complex(s.residue(f, x, 0)) - around(f, 0)) < 1e-8


@pytest.mark.parametrize(
    ("f", "x0"),
    [
        (1 / (x**2 + x + 1), s.exp(2 * s.I * s.pi / 3)),
        (1 / (x**2 - 2 * x * s.cos(1) + 1), s.exp(s.I)),
        (1 / (x**4 + 1), s.exp(s.I * s.pi / 4)),
        (1 / (x**3 - 2), 2 ** s.Rational(1, 3)),
    ],
)
def test_pole_at_an_irrational_point(f, x0):
    assert abs(complex(s.N(s.residue(f, x, x0))) - around(f, x0)) < 1e-8


@pytest.mark.parametrize("f", [s.sqrt(x), s.Abs(x) / x, s.log(x) / x, 1 / s.sin(1 / x)])
def test_no_isolated_singularity(f):
    with pytest.raises(NotImplementedError):
        s.residue(f, x, 0)


def test_a_residue_without_a_formula():
    # It is besseli(1, 2), which nothing here finds; it was never 0.
    with pytest.raises(NotImplementedError):
        s.residue(s.exp(x + 1 / x), x, 0)


def test_a_pole_of_high_order():
    assert s.residue(s.exp(x) / x**50, x, 0) == 1 / s.factorial(49)


@pytest.mark.parametrize(
    "f", [s.atan(1 / x), s.atan(1 / x) / x, s.acot(x) / x, s.acoth(x) / x]
)
def test_no_residue_on_a_branch_cut(f):
    # The cut from -I to I, or from -1 to 1, goes through 0.
    with pytest.raises(NotImplementedError):
        s.residue(f, x, 0)


def test_inverse_functions_away_from_their_cuts():
    # acot(1/x) is atan(x) = x - x**3/3 + ... near 0.
    assert s.residue(s.acot(1 / x) / x**2, x, 0) == 1
    assert s.residue(s.atan(x) / x**4, x, 0) == -s.Rational(1, 3)
