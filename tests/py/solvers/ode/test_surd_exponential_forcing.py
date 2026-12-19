"""First-order linear ODEs with exact square roots in their forcing."""

import pytest
from sympy_bela.sympy import (
    Eq,
    Function,
    Integral,
    Rational,
    Symbol,
    checkodesol,
    classify_ode,
    dsolve,
    exp,
    sqrt,
)


@pytest.mark.parametrize("hint", ["default", "factorable"])
def test_linear_ode_with_two_surd_exponentials(hint):
    t = Symbol("t")
    y = Function("y")(t)
    u, v = sqrt(2), sqrt(3)
    w = 3 - sqrt(6)
    forcing = (
        -67 * u * exp(-v * t / 10) / (200 * w)
        + v * exp(-v * t / 10) / (10 * w)
        + 47 * u * exp(-u * t / 10) / (200 * w)
    )
    ode = Eq(y.diff(t), -3 * y / (10 * w) + sqrt(6) * y / (10 * w) + forcing)

    assert "factorable" not in classify_ode(ode)
    solution = dsolve(ode, hint=hint, simplify=hint == "default")
    assert solution.lhs == y
    assert not solution.rhs.has(Integral)
    assert checkodesol(ode, solution) == (True, 0)
    constants = solution.free_symbols - {t}
    assert len(constants) == 1
    (c,) = constants
    assert solution.rhs.diff(c).subs(t, 0).is_zero is False
    residual = solution.rhs.diff(t) + solution.rhs / 10 - forcing
    for point in (0, Rational(5, 7), -2):
        for initial in (0, 2):
            error = residual.subs({t: point, c: initial}).evalf(45)
            assert abs(complex(error)) < 1e-35
