"""collect keeps the exponent of an exponential inside it."""

import pytest

import sympy_bela.sympy as s

x, y = s.symbols("x y")


@pytest.mark.parametrize(
    "f",
    [
        x * s.exp(s.I * y / 2) + x**2,
        x * s.exp(3 * s.I * y / 2) + x * s.exp(s.I * y / 2),
        s.sqrt(s.exp(s.I * y)) * x + x**2,
    ],
)
def test_collect_keeps_the_value(f):
    got = s.collect(f, x)
    for v in (2 * s.pi, 5):
        assert abs((got - f).subs({x: 3, y: v}).n()) < 1e-12


def test_collect_still_groups_powers_of_an_exponential():
    e = s.exp(y)
    assert s.collect(x * e**2 + 3 * e**2 + x * e, e) == (x + 3) * e**2 + x * e


@pytest.mark.parametrize("evaluate", [True, False])
def test_collect_keeps_a_standalone_order_term(evaluate):
    term = s.O(x)
    got = s.collect(term, s.I, evaluate=evaluate)
    assert got == (term if evaluate else {s.S.One: term})
