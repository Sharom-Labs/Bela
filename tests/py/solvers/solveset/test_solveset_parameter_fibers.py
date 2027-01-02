"""solveset must not divide by, or drop, a parameter coefficient that may be
zero (T0446 F8): the answer has to stay right on the parameter's zero fiber."""

import pytest
import sympy_bela.sympy as s

x, a, b = s.symbols("x a b")


@pytest.mark.parametrize(
    "f, domain",
    [
        (a * x**2 - 1, s.S.Complexes),
        (a * x**2 - 1, s.S.Reals),
        (a * x**3 + 8, s.S.Complexes),
        (a * s.exp(x) - 1, s.S.Complexes),
    ],
)
def test_divided_coefficient_keeps_its_zero_fiber(f, domain):
    result = s.solveset(f, x, domain)
    # a = 0: the equation is a nonzero constant, so there is no solution.
    assert result.subs(a, 0) == s.EmptySet
    # a != 0: every member solves the equation.
    for value in (2, s.Rational(1, 3)):
        specialized = result.subs(a, value)
        assert specialized != s.EmptySet
        if isinstance(specialized, s.FiniteSet):
            for root in specialized:
                assert abs(complex(f.subs({a: value, x: root}).evalf())) < 1e-12


def test_constant_term_on_zero_fiber_gives_whole_domain():
    result = s.solveset(a * x**2 - b, x, s.S.Reals)
    assert result.subs({a: 0, b: 0}) == s.S.Reals
    assert result.subs({a: 0, b: 1}) == s.EmptySet


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
def test_dropped_coefficient_keeps_its_zero_fiber(domain):
    result = s.solveset(a * s.sin(x), x, domain)
    assert result.subs(a, 0).contains(s.Rational(1, 2)) == s.S.true
    assert result.subs(a, 2).contains(s.pi) == s.S.true


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
@pytest.mark.parametrize(
    "f",
    [
        s.exp(a * x) - 1,
        s.sin(a * x),
        s.cos(a * x),
        s.log(a * x),
        a * x**2 + x,
        a * x**2 + x - 1,
        a * x**2 + b * x - 3,
        a * x**2 + b * x,
        (a - b) * x**2 - x,
        a * b * x**2 - x,
    ],
)
def test_zero_fiber_is_the_solution_of_the_specialized_equation(f, domain):
    result = s.solveset(f, x, domain)
    for values in ({a: 0, b: 0}, {a: 0, b: 2}, {a: 2, b: 2}, {a: 2, b: 0}):
        expected = s.solveset(f.subs(values), x, domain)
        answer = result.subs(values)
        assert answer == expected or answer.dummy_eq(expected)


@pytest.mark.parametrize("as_equation", [False, True])
def test_generic_quadratic_keeps_linear_and_constant_cases(as_equation):
    c = s.Symbol("c")
    lhs = a * x**2 + b * x
    result = s.solveset(s.Eq(lhs, -c) if as_equation else lhs + c, x)
    assert result.subs({a: 1, b: 0, c: -4}) == s.FiniteSet(-2, 2)
    assert result.subs({a: 0, b: 2, c: -6}) == s.FiniteSet(3)
    assert result.subs({a: 0, b: 0, c: 1}) == s.S.EmptySet
    assert result.subs({a: 0, b: 0, c: 0}) == s.S.Complexes


def test_pole_of_the_equation_adds_no_condition():
    # At a = 0 the equation is undefined: there is nothing to solve.
    assert s.solveset(x - 1 / a, x) == s.FiniteSet(1 / a)


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
def test_equal_exponential_bases_preserve_the_whole_domain(domain):
    answer = s.solveset(a**x - 2**x, x, domain)
    assert answer.subs(a, 2) == domain
    assert answer.contains(1).subs(a, 3) == s.false


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
@pytest.mark.parametrize(
    ("factor", "singular", "regular"), [(s.log(b), 1, s.E), (s.sin(b), 0, s.pi / 2)]
)
def test_nonpolynomial_divisor_gets_its_own_zero_fiber(
    domain, factor, singular, regular
):
    equation = a * factor * x**2 + x - 1
    result = s.solveset(equation, x, domain)
    assert result.subs(b, singular) == s.FiniteSet(1)
    specialized = result.subs(a, 1).subs(b, regular)
    assert isinstance(specialized, s.FiniteSet) and len(specialized) == 2
    assert all((root**2 + root - 1).simplify() == 0 for root in specialized)


def test_already_guarded_logarithmic_and_exponential_coefficients():
    logarithmic = s.solveset(x * s.log(b) - 1, x)
    assert logarithmic.subs(b, 1) == s.EmptySet
    assert logarithmic.subs(b, s.E).contains(1) == s.true
    exponential = s.solveset(b**x - 2, x)
    assert exponential.subs(b, 2).contains(1) == s.true


def test_zero_parameter_fiber_keeps_the_original_reciprocal_pole():
    y = s.Symbol("y")
    result = s.solveset(y - b * s.exp(a / x), x, s.S.Reals)
    vanished = result.subs({a: 1, b: 0, y: 0}, simultaneous=True)
    assert vanished.contains(1) == s.true
    assert vanished.contains(0) == s.false


def test_tangent_coefficient_vanishes_in_both_terms():
    t, r = s.symbols("t r")
    coeff = s.tan(t)
    expr = s.sqrt(r) * s.Abs(coeff) / s.sqrt(coeff**2 + 1) + x * coeff
    assert s.solveset(expr, x, s.S.Reals).subs({r: 1, t: 0}) == s.S.Reals


def test_scaled_equal_exponentials_guard_the_log_difference():
    u, v = s.symbols("u v", positive=True)
    result = s.solveset(2 * u**x - 4 * v**x, x, s.S.Reals)
    assert result.subs(u, v) == s.EmptySet
    assert result.subs({u: 2, v: 1}).contains(1) == s.true


@pytest.mark.parametrize("slope, offset", [(3, 2), (-2, 1), (2, -1)])
def test_equal_exponentials_keep_complex_periods(slope, offset):
    symbolic = s.solveset(s.exp(x) - s.exp(a * x + offset), x)
    concrete = s.solveset(s.exp(x) - s.exp(slope * x + offset), x)
    first = s.Rational(-offset, slope - 1)
    period = 2 * s.pi * s.I / (slope - 1)
    for result in (concrete, symbolic.subs(a, slope)):
        assert isinstance(result, s.ImageSet)
        assert result.base_set == s.S.Integers
        assert result.lamda(0) == first
        assert result.lamda(1) - first in (period, -period)
        assert not result.has(s.nan)
    assert symbolic.subs(a, 1) == s.S.EmptySet


def test_equal_exponentials_cover_the_equal_slope_and_intercept_fiber():
    result = s.solveset(s.exp(x) - s.exp(a * x + b), x)
    assert result.subs({a: 1, b: 0}) == s.S.Complexes
    assert result.subs({a: 1, b: 2 * s.pi * s.I}) == s.S.Complexes


def test_exponential_coefficients_without_assumptions_are_finite():
    result = s.solveset(s.exp(x) - s.exp(a * x + 2), x)
    assert isinstance(result, s.ConditionSet)
    assert not result.has(s.Contains)
    assert result.condition == s.Ne(1 - a, 0)
    y = s.Symbol("y", extended_real=True)
    assert s.solveset(s.exp(x) - s.exp(y * x + 2), x).has(s.Contains)
