"""A rounded divisor can vanish throughout one side of a limit point."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    ("rounding", "undefined_side", "regular_side", "value"),
    [(s.floor, "+", "-", 5), (s.ceiling, "-", "+", 7)],
)
def test_limit_preserves_domain_of_rounded_divisor(
    rounding, undefined_side, regular_side, value
):
    x = s.Symbol("x")
    f = rounding(x)
    expr = (f**2 - 9) / (f - 3)
    assert s.limit(expr, x, 3, dir=regular_side) == value
    for side in (undefined_side, "+-"):
        assert s.limit(expr, x, 3, dir=side) == s.Limit(expr, x, 3, dir=side)


@pytest.mark.parametrize(
    "expression,point,left,right",
    [
        (lambda x: 2 ** s.floor(x), 2, 2, 4),
        (lambda x: x ** s.floor(x), 2, 2, 4),
        (lambda x: s.floor(x) ** x, 2, 1, 4),
        (lambda x: 3 ** s.ceiling(1 - s.sin(x)), 0, 9, 3),
        (lambda x: s.frac(x) ** x, 1, 1, 0),
        (lambda x: s.frac(x) ** (1 / x), 0, s.E, 0),
    ],
)
def test_powers_use_the_punctured_rounding_germ(expression, point, left, right):
    x = s.Symbol("x")
    assert s.limit(expression(x), x, point, dir="-") == left
    assert s.limit(expression(x), x, point, dir="+") == right


@pytest.mark.parametrize("direction", ["-", "+"])
def test_floor_power_uses_a_continuous_nonanalytic_germ(direction):
    x = s.Symbol("x")
    t = -x if direction == "-" else x
    # On the requested side both arguments lie in (-1, 0).
    for argument in (-s.sqrt(t), -s.Abs(x)):
        assert s.limit(2 ** s.floor(argument), x, 0, dir=direction) == s.S.Half


@pytest.mark.parametrize(
    "expression,point,left,right",
    [
        (lambda x: 2 ** s.floor(s.sqrt(x)), 4, 2, 4),
        (lambda x: 2 ** s.floor((x**2 - 1) / (x - 1)), 1, 2, 4),
        (lambda x: 2 ** s.floor(s.tan(x)), s.pi / 4, 1, 2),
        (lambda x: 2 ** s.floor(s.atan(1 / x)), 0, s.Rational(1, 4), 2),
        (lambda x: 3 ** s.Mod(x, 2), 2, 9, 1),
        (lambda x: 2 ** s.Heaviside(s.log(x)), 1, 1, 2),
        (lambda x: s.exp(s.Piecewise((1, s.sqrt(x) < 2), (5, True))), 4, s.E, s.exp(5)),
        (
            lambda x: s.Piecewise((2, s.sqrt(x) > 2), (5, s.sqrt(x) >= 2), (7, True)),
            4,
            7,
            2,
        ),
    ],
)
def test_jumps_of_compound_arguments_inside_other_functions(
    expression, point, left, right
):
    x = s.Symbol("x")
    assert s.limit(expression(x), x, point, dir="-") == left
    assert s.limit(expression(x), x, point, dir="+") == right


def test_a_jump_that_depends_on_a_parameter_stays_open():
    x, a = s.symbols("x a", real=True)
    assert s.limit(2 ** s.floor(x + a), x, 0).has(s.Limit)


@pytest.mark.parametrize(
    "expression,point,left,right",
    [
        (lambda x: s.exp(s.acot(x)), 0, s.exp(-s.pi / 2), s.exp(s.pi / 2)),
        (lambda x: s.exp(s.atan(1 / (x**2 - 1))), 1, s.exp(-s.pi / 2), s.exp(s.pi / 2)),
        (lambda x: (s.acot(x) + s.pi / 2) / x, 0, -1, s.oo),
        (lambda x: s.exp(s.acot(-(x**2))), 0, s.exp(-s.pi / 2), s.exp(-s.pi / 2)),
    ],
)
def test_jumps_of_acot_and_atan_inside_other_functions(expression, point, left, right):
    x = s.Symbol("x")
    assert s.limit(expression(x), x, point, dir="-") == left
    assert s.limit(expression(x), x, point, dir="+") == right


def test_a_piecewise_that_occurs_twice_keeps_one_branch():
    x = s.Symbol("x")
    q = s.Piecewise((1, x < 0), (2, x < 1), (3, True))
    assert s.limit(s.exp(q) - q, x, 1, dir="-") == s.exp(2) - 2
    assert s.limit(s.exp(q) - q, x, 1, dir="+") == s.exp(3) - 3
