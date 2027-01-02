"""The parameter lists of hyper and meijerg are not expressions, so limits and
series do not ask them for an expression's methods. SymPy does, and raises an
AttributeError for each of these inputs."""

import mpmath
import pytest
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import (
    exp,
    hyper,
    limit,
    lowergamma,
    meijerg,
    oo,
    series,
    symbols,
    tanh,
    zeta,
)

x, y = symbols("x y")


@pytest.mark.parametrize(
    "e,expected",
    [
        (hyper([], [], y), True),
        (meijerg([1], [], [], [], y), True),
        # SymPy answers False for the next one, although it is exp(x).
        (hyper([], [], x), None),
        (hyper([x], [], y), None),
        (hyper([], [x], y), None),
        (meijerg([x], [], [], [], y), None),
        (meijerg([], [], [x], [], y), None),
    ],
)
@pytest.mark.parametrize("point", [0, 1])
def test_function_meromorphic_parameter_dispatch(e, expected, point):
    assert e.is_meromorphic(x, point) is expected


def test_limit_through_parameter_lists():
    assert limit(exp(lowergamma(1 + x, -y)), x, 0) == exp(1 - exp(y))
    value = limit(tanh(lowergamma(zeta(x), -1)), x, 0)
    expected = mpmath.tanh(mpmath.gammainc(-0.5, 0, -1))
    assert abs(complex(value.evalf()) - complex(expected)) < 1e-12
    assert limit(hyper([x], [2], 1), x, 0) == hyper([0], [2], 1)
    # A lower parameter that tends to 0 is a pole, not a value.
    e = hyper([1], [x], 1)
    assert limit(e, x, 0) == sympy_bela.Limit(e, x, 0)


def test_series_through_parameter_lists():
    f = lowergamma(x, 1) + x**x / y
    answer = series(f, x, 0, 2).removeO()
    at = {x: sympy_bela.Rational(1, 1000), y: 3}
    assert abs((answer - f).subs(at).evalf()) < 1e-4
    e = (-1) ** lowergamma(1 + x, 1)
    value = e.nseries(x, 0, 3).removeO().subs(x, sympy_bela.Rational(1, 100))
    expected = mpmath.mpc(-1) ** mpmath.gammainc(mpmath.mpf("1.01"), 0, 1)
    assert abs(complex(value.evalf()) - complex(expected)) < 1e-5


def test_limit_at_an_infinite_parameter_uses_the_value_there():
    # SymPy raises an AttributeError; elliptic_k(m) tends to 0 as |m| grows.
    assert limit(sympy_bela.elliptic_k(sympy_bela.log(x)), x, -oo) == 0
    assert abs(sympy_bela.elliptic_k(10.0**12)) < 1e-4
