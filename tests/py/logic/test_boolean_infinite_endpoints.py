"""Exact witnesses for seed-877 comparisons that must survive normal forms."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize("power", [1, 3])
@pytest.mark.parametrize("endpoint", [s.oo, -s.oo])
def test_cnf_keeps_odd_translation_inside_implication(power, endpoint):
    x, y, z = s.symbols("x y z")
    o, r = s.Symbol("o", odd=True), s.Symbol("r", real=True)
    expr = s.Implies(s.Ne(x**-power, r * x * y), s.Equivalent(z, s.Eq(x + o, x)))
    # Resolve the Boolean role before arithmetic substitution.
    assert (
        s.to_cnf(expr).subs(z, s.false).subs({x: endpoint, o: 1, r: 1, y: 1}) == s.false
    )


@pytest.mark.parametrize("offset", [5, 7])
def test_cnf_keeps_shifted_inequality_outside_ite(offset):
    x = s.Symbol("x")
    k, e, m = (
        s.Symbol("k", integer=True),
        s.Symbol("e", even=True),
        s.Symbol("m", nonnegative=True, integer=True),
    )
    # Use the original nonliteral condition, which is impossible for integer k.
    expr = s.Equivalent(
        s.ITE(s.Eq(s.Rational(1, 2) - offset, k + 6), x, m + e >= 18446744073709551617),
        s.Ne(x, x + s.Rational(7, 3)),
    )
    assert s.to_cnf(expr).subs({x: s.oo, k: 0, m: 0, e: 0}) == s.true


@pytest.mark.parametrize("offset", [s.Rational(5, 6), s.Rational(1, 2)])
def test_cnf_keeps_shifted_equality_inside_xor(offset):
    x, z = s.symbols("x z")
    r = s.Symbol("r", real=True)
    expr = s.Not(s.Xor(s.Rational(9, 2) < z / r, s.Eq(x + offset, x)))
    assert s.to_cnf(expr).subs({x: s.oo, z: s.oo, r: 1}) == s.true


@pytest.mark.parametrize("power", [3, 5])
def test_cnf_keeps_positive_translation_in_ite_condition(power):
    x = s.Symbol("x")
    p, e, n = (
        s.Symbol("p", positive=True),
        s.Symbol("e", even=True),
        s.Symbol("n", negative=True),
    )
    expr = s.Equivalent(
        s.ITE(
            s.Eq(2 * p + x, x),
            x < e**power,
            s.Float("3.14159") * n <= x + s.Float("1.0"),
        ),
        s.false,
    )
    assert s.to_cnf(expr).subs({x: -s.oo, p: 1, e: 0, n: -1}) == s.false


@pytest.mark.parametrize("scale", [10, 8])
def test_simplify_logic_keeps_complex_infinity_equality(scale):
    x, z = s.symbols("x z")
    expr = s.simplify_logic(s.Eq(scale * s.zoo * x, 2 * z))
    assert expr.subs(x, 1).subs(z, s.zoo) == s.true
    assert expr.subs(z, s.zoo).subs(x, 1) == s.true
    assert expr.subs({x: 1, z: s.zoo}, simultaneous=True) == s.true
    assert expr.subs(x, 1).subs(z, 0) == s.false
