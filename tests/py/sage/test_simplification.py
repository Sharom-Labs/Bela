"""`simplify` with `algorithm="bela"`. Run with `just test-sage`."""

# The fixture `bela` is imported by name.
# ruff: noqa: F401, F811

import pytest

from tests.py.sage._support import bela, same  # isort:skip
from sage.all import (
    SR,
    Ei,
    assume,
    cos,
    exp,
    gamma,
    log,
    matrix,
    simplify,
    sin,
    solve,
    sqrt,
    struve_H,
    tan,
    vector,
)
from sympy_bela.sage import ConversionError, to_bela

x, y = SR.var("x, y")
POINTS = [{"x": 0.7, "y": 1.9}, {"x": 1.3 + 0.4j, "y": -0.8}]


@pytest.mark.parametrize(
    ("expression", "expected"),
    [
        (cos(x) ** 4 - sin(x) ** 4, cos(2 * x)),
        ((x**3 - 8) / (x - 2), x**2 + 2 * x + 4),
        (gamma(x + 2) / gamma(x), x * (x + 1)),
        (tan(x) * cos(x), sin(x)),
        (y / (x * y + y**2), 1 / (x + y)),
    ],
)
def test_expressions(bela, expression, expected):
    for result in (
        expression.simplify(**bela),
        expression.simplify("bela"),
        simplify(expression, **bela),
    ):
        assert same(result, expression, POINTS)
        assert bool(result == expected)
        assert len(str(result)) <= len(str(expression))


def test_assumptions(bela):
    root, logarithm = sqrt(x**2), log(exp(x))
    assert bool(root.simplify(**bela) != x)
    assert same(logarithm.simplify(**bela), logarithm, [{"x": 7j}])
    assume(x > 0)
    assert str(root.simplify(**bela)) == "x"
    assert str(logarithm.simplify(**bela)) == "x"


def test_relations_stay_relations(bela):
    one = sin(x) ** 2 + cos(x) ** 2
    always, never = (one == 1).simplify(**bela), (one == 2).simplify(**bela)
    assert always.is_relational() and bool(always)
    assert never.is_relational() and not bool(never)
    assert solve([never, x == 3], x, **bela) == []
    assert str((3 * x == 21).simplify(**bela)) == "x == 7"


def test_other_objects(bela):
    mapped = (x * y / y + sin(x) / tan(x)).function(x).simplify(**bela)
    assert mapped.arguments() == (x,)
    assert bool(mapped(x) == x + cos(x))
    one = sin(x) ** 2 + cos(x) ** 2
    assert simplify(vector([one, x]), **bela) == vector([SR(1), x])
    assert simplify(matrix([[one, x]]), **bela) == matrix([[SR(1), x]])
    assert simplify(5, **bela) == 5
    assert simplify([x], **bela) == [x]


def test_errors(bela):
    with pytest.raises(ConversionError):
        struve_H(2, x).simplify(**bela)
    with pytest.raises(TypeError):
        x.simplify(nosuch=3, **bela)
    with pytest.raises(TypeError):
        simplify(to_bela(x), **bela)
