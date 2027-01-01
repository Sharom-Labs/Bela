"""Limits that depend on the sign of a parameter or of a sum of parameters."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
a, b = s.symbols("a b", positive=True)
p = s.Symbol("p", real=True)
R = s.Rational


@pytest.mark.parametrize(
    ("f", "at", "values"),
    [
        ((x**a + x) / x**a, s.oo, {R(1, 2): s.oo, 1: 2, 2: 1}),
        ((x**a + x**2) / x**2, s.oo, {1: 1, 2: 2, 3: s.oo}),
        ((x**a - x**2) / x, 0, {R(1, 2): s.oo, 1: 1, R(3, 2): 0, 2: 0, 3: 0}),
        ((s.exp(a * x) + s.exp(x)) / s.exp(x), s.oo, {R(1, 2): 1, 1: 2, 2: s.oo}),
    ],
)
def test_positive_exponent(f, at, values):
    general = s.limit(f, x, at)
    for value, expected in values.items():
        assert s.limit(f.subs(a, value), x, at) == expected
        assert general.subs(a, value) == expected


@pytest.mark.parametrize(
    ("f", "at", "values"),
    [
        (s.sqrt(p**2 * x**2 + x) - p * x, s.oo, {2: R(1, 4), 0: s.oo, -1: s.oo}),
        (x**p * s.log(x), 0, {1: 0, 0: -s.oo, -1: -s.oo}),
        (
            (s.exp(p * x) + 1) / (s.exp(p * x) + 2),
            s.oo,
            {1: 1, 0: R(2, 3), -1: R(1, 2)},
        ),
    ],
)
def test_real_parameter(f, at, values):
    general = s.limit(f, x, at)
    for value, expected in values.items():
        assert general.subs(p, value) == expected


@pytest.mark.parametrize(
    "f",
    [
        x**a - x**b,
        s.log(s.exp(a * x) + s.exp(b * x)) / x,
        (s.exp(a * x) + s.exp(b * x)) ** (1 / x),
    ],
)
def test_two_parameters(f):
    general = s.limit(f, x, s.oo)
    for one, two in [(1, 2), (2, 1), (2, 2)]:
        values = {a: one, b: two}
        assert general.subs(values) == s.limit(f.subs(values), x, s.oo)


@pytest.mark.parametrize(
    ("f", "at", "value"),
    [
        (x**a + x**b, s.oo, s.oo),
        ((x**a + 1) / x**a, s.oo, 1),
        (s.sqrt(a**2 * x**2 + x) - a * x, s.oo, 1 / (2 * a)),
        ((x ** (a + 1) + x) / (x ** (a + 1) - x), s.oo, 1),
        (s.sin(x) ** a / x**a, 0, 1),
        (((x + x**2) ** a - x**a) / x ** (a + 1), 0, a),
    ],
)
def test_one_value_for_all_signs(f, at, value):
    assert s.limit(f, x, at) == value


def test_waves_that_come_together():
    assert s.limit(s.sin(s.sqrt(x + 1)) - s.sin(s.sqrt(x)), x, s.oo) == 0
    assert s.limit(s.cos(x + 1 / x) - s.cos(x), x, s.oo) == 0


def test_an_oscillating_factor():
    assert s.limit(x * (2 + s.sin(x)), x, s.oo) == s.oo
    assert s.limit(x * s.sin(x), x, s.oo) == s.AccumBounds(-s.oo, s.oo)


def test_a_zero_that_is_not_written_as_one():
    w = s.exp(2 * s.I * s.pi / 3)
    quotient = s.limit((x - w) / (x**2 + x + 1), x, w)
    assert abs(s.N(quotient - 1 / (2 * w + 1))) < 1e-14
    r = 1 + s.sqrt(2)
    assert s.limit((x - s.sqrt(3 + 2 * s.sqrt(2))) / (x - r), x, r) == 1
    slope = s.limit((x**2 - 2 * x * s.cos(1) + 1) / (x - s.exp(s.I)), x, s.exp(s.I))
    assert abs(s.N(slope - 2 * s.I * s.sin(1))) < 1e-14


def test_a_floor_does_not_depend_on_what_was_computed_before():
    values = {2: 0, 0: 0, -2: -1}
    for before in (None, x**a / x):
        if before is not None:
            s.limit(before, x, s.oo)
        general = s.limit(s.floor(p * x), x, 0)
        for value, expected in values.items():
            assert general.subs(p, value).doit() == expected


def test_a_parameter_that_cannot_be_zero():
    # Mod(x, 0) has no value.
    a = s.symbols("a", real=True)
    with pytest.raises(NotImplementedError, match="sign of"):
        s.limit(s.Mod(s.Symbol("x"), a), s.Symbol("x"), a)
