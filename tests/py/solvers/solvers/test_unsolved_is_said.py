"""An equation that `solve` can't solve is not one without solutions."""

import pytest
from sympy_bela.sympy import (
    CRootOf,
    Rational,
    Symbol,
    cbrt,
    cos,
    cosh,
    exp,
    log,
    pi,
    sin,
    solve,
    sqrt,
    symbols,
)

x, y = symbols("x y")
p = Symbol("p", positive=True)


@pytest.mark.parametrize(
    "equation",
    [
        # A power whose logarithmic form isn't solved.
        x ** (x + 1) - 3,
        (x + 1) ** x - 3,
        x**x - 2 * x,
        x**x / x - 2,
        x * log(x) + log(x) - 1,
        p * log(p) + log(p) - 1,
        # A substitution that divides by 0.
        cos(x) - x**2 - x,
        sin(x) - x**2 - x,
        sin(p) - p**2 - p,
        cosh(x) - x**2 - x,
        sqrt(x) - exp(x) + x + 1,
        # Polynomials without radicals over a field that has no order here.
        x**5 - y * x + 1,
        x**6 - pi * x**3 + x + 1,
        sin(x) ** 5 - y * sin(x) + 1,
    ],
)
def test_not_supported(equation):
    with pytest.raises(NotImplementedError):
        solve(equation, *equation.free_symbols - {y})


@pytest.mark.parametrize(
    "equation, count",
    [
        (x**5 - sqrt(2) * x + 1, 5),
        ((x - 1) * (x**5 - sqrt(2) * x + 1), 6),
        (sqrt(x) + x**3 - sqrt(2), 3),
        (cbrt(x + 1) - x**2 - sqrt(2) * x + 3, 1),
        (x**5 + sqrt(3) * x - Rational(1, 2), 5),
    ],
)
def test_coefficients_in_a_number_field(equation, count):
    found = solve(equation, x)
    assert len(found) == count
    assert any(root.has(CRootOf) for root in found)
    for root in found:
        assert abs(equation.subs(x, root).n(20, maxn=400)) < 1e-15


def test_what_is_found_stays():
    # A guess for a power, and the roots of other factors.
    assert solve(x**x - x, x) == [-1, 1]
    assert solve((x - 1) * (x**5 - y * x + 1), x) == [1]
    assert solve(x * (x**5 - y * x + 1), x) == [0]
