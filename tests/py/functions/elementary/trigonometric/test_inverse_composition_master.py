"""Reviewed inverse-function corrections: SymPy PRs #28382 and #28361."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "assumptions", [{"real": True}, {"positive": True}, {"integer": True}]
)
@pytest.mark.parametrize("held", [False, True])
def test_atanh_tanh_real_symbol(assumptions, held):
    # #28382: 1.14 unnecessarily required a numerical inner argument.
    x = s.Symbol("coordinate", **assumptions)
    assert s.atanh(s.tanh(x, evaluate=not held)) == x


def test_atanh_tanh_real_expression():
    x, y = s.symbols("x y", real=True)
    argument = x + y**2
    assert s.atanh(s.tanh(argument)) == argument


def test_atanh_tanh_does_not_discard_complex_branches():
    z = s.Symbol("z")
    result = s.atanh(s.tanh(z))
    assert result.func == s.atanh
    assert result.args == (s.tanh(z),)
    assert s.atanh(s.tanh(s.oo)) == s.oo
    assert s.atanh(s.tanh(-s.oo)) == -s.oo


def test_atan_complex_infinity_is_not_a_real_interval():
    # #28361: a directionless infinity does not select either real limit.
    result = s.atan(s.zoo)
    assert result.func == s.atan
    assert result.args == (s.zoo,)
    assert result == s.atan(s.zoo, evaluate=False)
    assert s.atan(s.oo) == s.pi / 2
    assert s.atan(-s.oo) == -s.pi / 2


@pytest.mark.parametrize("re", [-8, 8])
@pytest.mark.parametrize("im", [-1, 1])
def test_atan_at_infinity_along_a_ray_with_nonzero_real_part(re, im):
    assert s.atan(s.oo * (re + im * s.I)) == (s.pi / 2 if re > 0 else -s.pi / 2)


@pytest.mark.parametrize("digits", [15, 50, 100])
def test_atan_indeterminate_numeric_value_stays_symbolic(digits):
    # 1.14 raises TypeError; pinned master returns zoo. Neither is a valid
    # numeric atan value: the two real directions have distinct FINITE limits.
    expected = s.atan(s.zoo, evaluate=False)
    assert expected.evalf(digits) == expected
    assert s.atan(s.zoo).evalf(digits, strict=True) == expected
    x = s.Symbol("x")
    assert s.atan(x).evalf(digits, subs={x: s.zoo}) == expected
    assert s.atan(s.oo, evaluate=False).evalf(digits) == (s.pi / 2).evalf(digits)
    assert s.atan(-s.oo, evaluate=False).evalf(digits) == (-s.pi / 2).evalf(digits)


def test_full_upstream_atan_limits():
    # #28361's regression from the pinned master's series/tests/test_limits.py
    # test_atan (the 1.14 assertions are covered by the upstream guard).
    x = s.Symbol("x", real=True)
    k = s.Symbol("k")
    assert s.limit(s.tan(k * s.atan(x) - s.pi * (k - 1) / 2) / x, x, s.oo) == 1 / k


@pytest.mark.parametrize(
    "function,positive,negative", [(s.floor, 1, -2), (s.ceiling, 2, -1)]
)
def test_rounding_resolves_singular_substitution_direction(
    function, positive, negative
):
    x = s.Symbol("x", real=True)
    assert s.limit(function(s.atan(x)), x, s.oo) == positive
    assert s.limit(function(s.atan(x)), x, -s.oo) == negative
    expression = function(s.atan(1 / x))
    assert expression.as_leading_term(x, cdir=1) == positive
    assert expression.as_leading_term(x, cdir=-1) == negative
    assert expression.series(x, 0, 3, dir="+") == positive
    assert expression.series(x, 0, 3, dir="-") == negative


@pytest.mark.parametrize(
    "function",
    [
        s.sin,
        s.cos,
        s.tan,
        s.cot,
        s.sec,
        s.csc,
        s.sinh,
        s.cosh,
        s.tanh,
        s.coth,
        s.sech,
        s.csch,
    ],
)
@pytest.mark.parametrize("target", [s.oo, -s.oo, s.zoo])
def test_periodic_inverse_does_not_return_poles_as_complex_solutions(function, target):
    x = s.Symbol("x")
    assert s.solveset(function(x) - target, x, domain=s.S.Complexes) == s.S.EmptySet


def test_periodic_inverse_preserves_finite_and_unknown_targets():
    x, parameter = s.symbols("x parameter")
    zero_family = s.solveset(s.tan(x), x, domain=s.S.Complexes)
    assert zero_family.contains(0) is s.S.true
    assert zero_family.contains(s.pi) is s.S.true
    assert s.solveset(s.tan(x) - parameter, x, domain=s.S.Complexes) != s.S.EmptySet


@pytest.mark.parametrize(
    "assumptions", [{"integer": True}, {"even": True}, {"rational": True}]
)
def test_arctangent_does_not_assume_a_rational_symbol_is_nonzero(assumptions):
    from sympy_bela.sympy import Abs, Symbol, atan

    k = Symbol("k", **assumptions)
    value = atan(k)
    assert value.is_zero is value.is_irrational is None
    assert value.subs(k, 0) == 0
    assert value.subs(k, 2).is_irrational is True
    magnitude = atan(Abs(k))
    assert magnitude.is_nonnegative is True
    assert magnitude.is_positive is magnitude.is_nonzero is None
    assert magnitude.subs(k, 0) == 0
    assert abs(float(magnitude.subs(k, -2)) - 1.1071487177940904) < 1e-15
