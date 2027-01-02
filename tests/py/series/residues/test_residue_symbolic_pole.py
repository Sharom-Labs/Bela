"""Residues of the gamma functions at a pole with a symbolic number."""

import mpmath
import pytest
from sympy_bela.sympy import (
    Function,
    Rational,
    Symbol,
    beta,
    betainc,
    binomial,
    catalan,
    cot,
    digamma,
    factorial,
    ff,
    gamma,
    harmonic,
    hyper,
    lowergamma,
    pi,
    polygamma,
    residue,
    rf,
    simplify,
    sin,
    tan,
    uppergamma,
    zeta,
)

z = Symbol("z")
n = Symbol("n", integer=True, nonnegative=True)
k = Symbol("k", integer=True, positive=True)
i = Symbol("i", integer=True)
w = Symbol("w")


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
    with pytest.raises(NotImplementedError):
        residue(gamma(z), z, i)
    assert residue(gamma(z), z, Symbol("a")) == 0


@pytest.mark.parametrize(
    "f, pole",
    [
        (beta(z, w), -n),
        (beta(w, z) * (z - 3), -n),
        (beta(z / 2, w), -2 * n),
        (lowergamma(z, w), -n),
        (binomial(z, w), -n - 1),
        (ff(z, w), -k),
        (harmonic(z), -n - 1),
        (harmonic(z) * z**2, -k),
        (catalan(z), -n - Rational(1, 2)),
        (gamma(z / 2), -2 * n),
    ],
)
@pytest.mark.parametrize("symbolic", [True, False])
def test_residue_of_a_quotient_of_gammas(f, pole, symbolic):
    other = Rational(7, 3)
    reference = f.replace(ff, lambda a, b: gamma(a + 1) / gamma(a - b + 1))
    reference = reference.rewrite(gamma)
    for number in (1, 2, 4):
        at = pole.subs({n: number, k: number})
        answer = residue(f, z, pole if symbolic else at)
        value = complex(answer.subs({n: number, k: number, w: other}).evalf())
        # The integral around the pole: the next one is 1/3 away.
        points = 64
        total = 0
        for j in range(points):
            step = mpmath.expjpi(mpmath.mpf(2 * j) / points) / 8
            near = reference.subs({w: other, z: at + complex(step)})
            total += complex(near.evalf()) * step
        assert abs(total / points) > 1e-6
        assert abs(value - complex(total / points)) < 1e-9 * (1 + abs(value))


@pytest.mark.parametrize(
    "f, pole",
    [
        (gamma(z / 2), -n),
        (gamma(z), -n / 2),
        (beta(z, w), i),
        (beta(z / 2, w), -n),
        (binomial(z, w), i),
        (harmonic(z), i),
        (harmonic(z, w), -k),
        (polygamma(w, z), -n),
        (zeta(w, z), -n),
        (hyper([w], [z], Rational(1, 2)), -n),
        (hyper([w], [z], Rational(1, 2)), -2),
        (betainc(z, w, 0, Rational(1, 2)), -n),
        (tan(z), pi * n / 2),
        (1 / sin(z), pi * i / 2),
    ],
)
def test_a_point_that_can_be_a_pole_decides_no_residue(f, pole):
    with pytest.raises(NotImplementedError):
        residue(f, z, pole)


@pytest.mark.parametrize(
    "f, point",
    [
        (beta(z, w), k),
        (beta(z, w), w),
        (lowergamma(z, w), k),
        (uppergamma(z, w), -n),
        (rf(z, w), -n),
        (rf(z, 3), -n),
        (binomial(z, 3), -n),
        (binomial(z, k), i),
        (binomial(z, w), n),
        (harmonic(z), n),
        (gamma(z / 2), k),
        (gamma(z), -n - Rational(1, 2)),
        (hyper([z], [w], Rational(1, 2)), -n),
        (betainc(z, w, Rational(1, 4), Rational(1, 2)), -n),
        (zeta(z), i),
        (tan(z), pi * n),
        (sin(z) / (z - w), i),
        (Function("f")(z), -n),
    ],
)
def test_residue_at_a_regular_point_is_zero(f, point):
    assert residue(f, z, point) == 0


def test_residue_of_polygamma_and_factorial_at_numbers():
    assert residue(digamma(z), z, -3) == -1
    assert residue(polygamma(2, z) * z**3, z, -1) == 6
    assert residue(factorial(z), z, -3) == Rational(1, 2)


def test_residue_of_a_periodic_function_at_any_pole():
    assert residue(cot(z), z, pi * i) == 1
    assert simplify(residue(1 / sin(z), z, pi * i) - (-1) ** i) == 0
