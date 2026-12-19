"""nonlinsolve must check roots introduced by squaring (unrad) against the
original radical equations, also when other equations mention other symbols."""

import pytest
import sympy_bela.sympy as s

x, y = s.symbols("x y")


@pytest.mark.parametrize(
    "system",
    [
        [s.sqrt(x) + 1, y],
        [s.sqrt(x) + 1, y - 1],
        [s.sqrt(x) + 1, x - y],
        [x ** s.Rational(1, 3) + 1, y - x],
        [s.sqrt(x) + 2, y**2 - x],
    ],
)
def test_no_spurious_unrad_roots(system):
    assert s.nonlinsolve(system, [x, y]) == s.EmptySet


@pytest.mark.parametrize(
    "system",
    [
        [s.sqrt(x) - 2, y - x],
        [s.sqrt(x) - 1, y**2 - x],
        [s.sqrt(x + 3) - x - 1, y - 2 * x],
    ],
)
def test_every_returned_tuple_satisfies_the_system(system):
    result = s.nonlinsolve(system, [x, y])
    assert result != s.EmptySet
    for values in result:
        point = dict(zip((x, y), values))
        for eq in system:
            assert abs(complex(eq.subs(point).evalf())) < 1e-12
