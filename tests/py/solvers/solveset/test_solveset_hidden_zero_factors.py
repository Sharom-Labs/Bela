"""A number that is zero in another form is neither divided by nor dropped."""

import pytest
from sympy_bela.sympy import (
    Complement,
    EmptySet,
    FiniteSet,
    Interval,
    S,
    cos,
    exp,
    linsolve,
    log,
    nonlinsolve,
    sin,
    solveset,
    sqrt,
    symbols,
)

x, y = symbols("x y")


@pytest.mark.parametrize(
    "zero",
    [
        log(6) - log(2) - log(3),
        sin(1) ** 2 + cos(1) ** 2 - 1,
        sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6)),
    ],
)
def test_hidden_zeros(zero):
    for domain in (S.Complexes, S.Reals, Interval(0, 3)):
        assert solveset(zero * (x - 1), x, domain) == domain
        assert solveset(zero * sin(x), x, domain) == domain
        assert solveset(zero * (x - 1) + 1, x, domain) == EmptySet
        assert solveset(zero * x**2 + x - 1, x, domain) == FiniteSet(1)
        assert solveset(zero * exp(x) + x - 1, x, domain) == FiniteSet(1)
        # Nothing holds where there is no value.
        assert solveset(zero * (x - 1) / (x - 2), x, domain) == Complement(domain, {2})
    assert solveset(zero * (x - 1) > 0, x, S.Reals) == EmptySet
    assert solveset(zero * (x - 1) >= 0, x, S.Reals) == S.Reals
    assert linsolve([zero * (x - 1), y - 1], x, y) == FiniteSet((x, 1))
    assert nonlinsolve([zero * (x - 1)], x) == FiniteSet((S.Complexes,))


def test_other_numbers_are_divided_by():
    number = log(6) - log(2) - 1
    assert solveset(number * (x - 1), x) == FiniteSet(1)
    (root,) = solveset(number * x - 1, x)
    assert abs((root * number - 1).n()) < 1e-12
