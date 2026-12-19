"""solveset keeps the parameter fibers where a coefficient or offset vanishes."""

import pytest
from hypothesis import given, strategies as st

import sympy_bela.sympy as s


def test_solveset_preserves_zero_multiplier_fiber():
    x, y = s.symbols("x y")
    r = s.Symbol("r", real=True)
    f = (r * y**2 + 1 - s.E) * (x**4 - 1)
    roots = s.solveset(f, x)
    assert roots.xreplace({y: s.S.One, r: s.E - 1}) == s.S.Complexes
    ordinary = roots.xreplace({y: s.S.One, r: s.S.Zero})
    assert ordinary.contains(1) == s.true
    assert ordinary.contains(0) == s.false


@pytest.mark.parametrize("n", [6, 9])
def test_reciprocal_binomial_excludes_the_zero_offset_fiber(n):
    x, z = s.symbols("x z")
    result = s.solveset(z + 3 + x ** (-n), x)
    assert result.subs(z, -3) == s.S.EmptySet
    assert result.subs(z, -2) == s.solveset(1 + x ** (-n), x)


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
def test_zero_base_still_equals_a_nonzero_base_at_exponent_zero(domain):
    x, a = s.symbols("x a")
    expr = a**x - 2**x
    assert s.solveset(expr.subs(a, 0), x, domain) == s.FiniteSet(0)
    assert s.solveset(expr, x, domain).subs(a, 0).contains(0) == s.true
    assert s.solveset(0**x - a**x, x, domain).contains(0) == s.true


@pytest.mark.parametrize("assumptions", [{"positive": True}, {"nonnegative": True}, {}])
@given(c=st.integers(0, 4), t=st.integers(-4, 6), data=st.data())
def test_exponential_fibers_commute_with_base_specialization(assumptions, c, t, data):
    x = s.Symbol("x")
    b = s.Symbol("b", **assumptions)
    values = [1, 2, 3, s.Rational(1, 2)]
    if not assumptions.get("positive"):
        values.append(0)
    if not assumptions:
        values.extend((-1, -2))
    base = s.sympify(data.draw(st.sampled_from(values)))
    for exponent in (0, c):
        expression = b**x - b**exponent
        numeric = expression.subs(b, base)
        expected = s.Eq(numeric.subs(x, t), 0)
        assert s.solveset(numeric, x, s.S.Reals).contains(t) == expected
        result = s.solveset(expression, x, s.S.Reals)
        assert result.subs(b, base).contains(t) == expected


@pytest.mark.parametrize("domain", [s.S.Reals, s.S.Complexes])
def test_equal_powers_return_the_diagonal_and_regular_fibers(domain):
    a, b, x = s.symbols("a b x")
    roots = s.solveset(a**x - b**x, x, domain)
    assert not isinstance(roots, s.ConditionSet)
    assert roots.subs({a: 2, b: 2}) == domain
    regular = roots.subs({a: 2, b: 3})
    assert regular.contains(0) == s.true
    assert regular.contains(1) == s.false
    if domain == s.S.Reals:
        assert regular == s.FiniteSet(0)


def test_power_fiber_uses_requested_domain_not_symbol_assumptions():
    x, b = s.symbols("x b", positive=True)
    domain = s.Interval(-2, -1)
    roots = s.solveset(b**x - 1, x, domain)
    assert roots.subs(b, 1) == domain
    assert roots.subs(b, 2) == s.S.EmptySet


def test_positive_ratio_with_target_two_has_no_degenerate_fiber():
    a, b = s.symbols("a b", positive=True)
    x = s.Symbol("x")
    result = s.solveset((a / b) ** x - 2, x, s.S.Reals)
    assert not isinstance(result, s.Union)
    assert result.subs({a: 2, b: 2}) == s.S.EmptySet
    assert result.subs({a: 4, b: 2}) == s.FiniteSet(1)
