"""Residues of the gamma functions at a pole with a symbolic number."""

import mpmath
import pytest
from sympy_bela.sympy import (
    Rational,
    Symbol,
    digamma,
    factorial,
    gamma,
    polygamma,
    residue,
    simplify,
)

z = Symbol("z")
n = Symbol("n", integer=True, nonnegative=True)
k = Symbol("k", integer=True, positive=True)


@pytest.mark.parametrize(
    "f, pole",
    [
        (gamma(z), -n),
        (gamma(z) * z, -n),
        (gamma(z) * 2**z / (z - Rational(1, 2)), -n),
        (gamma(z + 1), -k),
        (factorial(z), -k),
        (gamma(z) ** 2, -n),
        (digamma(z) * (z - 3), -n),
        (polygamma(2, z) * z**3, -k),
        (1 / gamma(z), -n),
    ],
)
def test_residue_at_a_pole_with_a_symbolic_number(f, pole):
    answer = residue(f, z, pole)
    for number in (1, 2, 5):
        at = pole.subs({n: number, k: number})
        value = complex(answer.subs({n: number, k: number}).evalf())
        # The integral around the pole.
        points = 64
        total = 0
        for j in range(points):
            step = mpmath.expjpi(mpmath.mpf(2 * j) / points) / 4
            total += complex(f.subs(z, at + complex(step)).evalf()) * step
        assert abs(value - complex(total / points)) < 1e-10 * (1 + abs(value))


def test_residue_of_gamma_is_a_sign_over_a_factorial():
    answer = residue(gamma(z), z, -n)
    assert simplify(answer - (-1) ** n / gamma(n + 1)) == 0
    assert residue(gamma(z), z, k) == 0
    assert residue(gamma(z), z, n) == 0


def test_an_integer_of_either_sign_decides_no_residue():
    i = Symbol("i", integer=True)
    with pytest.raises(NotImplementedError):
        residue(gamma(z), z, i)
    assert residue(gamma(z), z, Symbol("a")) == 0
