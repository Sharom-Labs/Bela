"""At a parameter where the closed form isn't defined, the integral stays."""

import pytest

from sympy_bela.sympy import Rational, integrate, nan, symbols, zoo

x = symbols("x")
a = symbols("a", real=True)


@pytest.mark.parametrize(
    ("f", "at", "expected"),
    [
        (1 / (x**2 + a * x + 1), 2, Rational(1, 2)),
        (1 / (a * x**2 + 1), 0, 1),
        (1 / (1 + a * x), 0, 1),
        (x / (1 + a * x), 0, Rational(1, 2)),
    ],
    ids=str,
)
def test_special_parameter(f, at, expected):
    general = integrate(f, (x, 0, 1))
    value = general.subs(a, at)
    assert not value.has(nan, zoo)
    assert value.doit() == expected
    # Elsewhere the closed form is still used, and it is right.
    for other in (1, 3, Rational(1, 3)):
        direct = integrate(f.subs(a, other), (x, 0, 1))
        assert abs(complex(general.subs(a, other).evalf()) - complex(direct.evalf())) < 1e-12
