"""A definite integral with a parameter, checked against numeric integration.

The condition of the closed form is exact: it holds at every value of the
parameter for which no pole lies between the limits, and at no other.
"""

import mpmath
import pytest

from sympy_bela.sympy import (
    I, Integral, N, Rational, S, Symbol, denom, exp, integrate, lambdify, log, nan, oo, sqrt, symbols, zoo,
)

x, a = symbols("x a")
b = Symbol("b", positive=True)
WITH_POLES = [
    1 / (x**2 + a),
    1 / (a * x**2 + 1),
    x / (x**2 + a),
    1 / (x**2 + a) ** 2,
    1 / (x**3 + a),
    1 / (x + a),
]
LIMITS = [(0, 1), (1, 2), (-1, 1), (0, b)]
VALUES = [
    Rational(1, 2), S(3), Rational(-1, 2), S(-2), Rational(-5, 2), S(-6), S(-20), S(0), S(-1), S(-4),
    1 + 2 * I, -2 + I, Rational(-1, 2) - I / 3, 3 * I, -I,
]


def has_pole(f, low, high):
    """Whether the denominator has a zero between the limits, ends included."""
    d = denom(f)
    if not d.has(x):
        return False
    roots = mpmath.polyroots([complex(c) for c in d.as_poly(x).all_coeffs()], maxsteps=500, extraprec=500, error=False)
    return any(abs(mpmath.im(r)) < 1e-6 and low - 1e-6 < mpmath.re(r) < high + 1e-6 for r in roots)


@pytest.mark.parametrize("limits", LIMITS, ids=str)
@pytest.mark.parametrize("f", WITH_POLES, ids=str)
def test_the_condition_is_exact(f, limits):
    result = integrate(f, (x, *limits))
    low, high = limits[0], limits[1] if limits[1] != b else 1
    for value in VALUES:
        there = f.subs(a, value)
        if limits[1] == b and (value == 0 or has_pole(there, low, high)):
            # With a symbol for an end the value is the generic one.
            continue
        found = result.subs({a: value, b: 1})
        if has_pole(there, low, high):
            assert found.has(Integral, oo, zoo, nan), value
        else:
            assert not found.has(Integral), value
            expected = mpmath.quad(lambdify(x, there, "mpmath"), [low, high])
            assert abs(complex(N(found, 15)) - complex(expected)) < 1e-8, value


@pytest.mark.parametrize("limits", [(0, 1), (1, 2), (-1, 1)], ids=str)
def test_an_integrable_singularity(limits):
    result = integrate(1 / sqrt(x**2 + a), (x, *limits))
    # SymPy's form compares the parameter with infinity, so it must be real.
    for value in [value for value in VALUES if value.is_real]:
        found = result.subs(a, value)
        if value == 0:
            assert found == integrate(1 / abs(x), (x, *limits))
            continue
        # The zeros of the root are where the integrand is infinite.
        singular = [r for r in (-sqrt(-value), sqrt(-value)) if r.is_real and limits[0] < r < limits[1]]
        path = [limits[0], *(mpmath.mpf(N(r, 30)) for r in singular), limits[1]]
        expected = mpmath.quad(lambda t: 1 / mpmath.sqrt(t**2 + mpmath.mpmathify(complex(value))), path)
        assert abs(complex(N(found, 15)) - complex(expected)) < 1e-6, value


def test_the_condition_is_on_the_parameter_itself():
    result = integrate(1 / (x**2 + a), (x, 0, 1))
    assert result.args[0].cond.subs(a, Rational(-1, 10**9)) == False  # noqa: E712
    assert result.args[0].cond.subs(a, Rational(1, 10**9)) == True  # noqa: E712
    real = Symbol("r", real=True)
    assert integrate(1 / (x**2 + real), (x, 0, 1)).args[0].cond == (real > 0) | (real < -1)


def test_two_parameters():
    c = Symbol("c")
    result = integrate(1 / (a * x + c), (x, 0, 1))
    for first, second in [(1, 2), (-3, 1), (2 + I, 1), (-3, 5), (0, 2)]:
        found = result.subs({a: first, c: second})
        if (first, second) == (-3, 1):
            assert found.has(Integral, oo, zoo, nan)
        else:
            assert not found.has(nan, zoo)
            expected = mpmath.quad(lambda t: 1 / (complex(first) * t + second), [0, 1])
            assert abs(complex(N(found.doit(), 15)) - complex(expected)) < 1e-10


def test_an_integral_that_is_left_has_no_condition():
    f = 1 / (a + x + log(x))
    left = integrate(f, (x, 2, 3))
    assert isinstance(left, Integral)
    assert integrate(f + exp(x), (x, 2, 3)) == left - exp(2) + exp(3)


def conditions_of(result):
    assert result.is_Piecewise
    return [pair.cond for pair in result.args]


@pytest.mark.parametrize(
    ("f", "limits", "at_zero"),
    [
        (sqrt(a + x**2), (0, 1), Rational(1, 2)),
        (1 / sqrt(x**2 + a), (0, 1), oo),
        (1 / sqrt(x**2 + a), (1, 2), log(2)),
        (1 / (x**2 + a), (1, 2), Rational(1, 2)),
        (sqrt(a * x + 1), (0, 1), 1),
        (1 / (x**2 + a), (0, oo), None),
    ],
    ids=str,
)
def test_each_case_once_and_complex_values(f, limits, at_zero):
    result = integrate(f, (x, *limits))
    conditions = conditions_of(result)
    assert len(set(conditions)) == len(conditions)
    there = result.subs(a, 0)
    assert there.has(Integral) if at_zero is None else there == at_zero
    for value in (3, 2 + I, -2 + I / 2, 3 * I):
        found = N(result.subs(a, value).doit(), 15)
        integrand = lambdify(x, f.subs(a, value), "mpmath")
        expected = mpmath.quad(integrand, [limits[0], 1, mpmath.inf] if limits[1] == oo else limits)
        assert abs(complex(found) - complex(expected)) < 1e-10
