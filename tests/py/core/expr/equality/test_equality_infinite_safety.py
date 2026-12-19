"""Sign compatibility and additive cancellation are not equality proofs at infinity."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.core.relational import is_eq, is_neq


@pytest.mark.parametrize("offset", [1, -2, s.I])
@pytest.mark.parametrize("reverse", [False, True])
def test_unknown_finiteness_prevents_complete_additive_cancellation(offset, reverse):
    x = s.Symbol("x")
    left, right = (x, x + offset)
    if reverse:
        left, right = right, left
    assert is_eq(left, right) is None
    assert is_neq(left, right) is None
    assert s.Eq(left, right) == s.Eq(left, right, evaluate=False)


@pytest.mark.parametrize(
    "assumptions", [{"real": True}, {"complex": True}, {"finite": True}]
)
def test_finite_terms_can_still_cancel(assumptions):
    x = s.Symbol("x", **assumptions)
    assert is_eq(x, x + 1) is False
    assert s.Eq(x, x + 1) is s.S.false


@pytest.mark.parametrize(
    "infinity,property_name",
    [(s.oo, "extended_positive"), (-s.oo, "extended_nonpositive")],
)
@pytest.mark.parametrize("reverse", [False, True])
def test_compatible_sign_with_unknown_finiteness_is_not_equality(
    infinity, property_name, reverse
):
    x = s.Symbol("x", **{property_name: True})
    left, right = (infinity, x) if not reverse else (x, infinity)
    assert is_eq(left, right) is None
    assert is_neq(left, right) is None


@pytest.mark.parametrize(
    "infinite_name,other_name,expected",
    [
        ("negative_infinite", "extended_nonpositive", None),
        ("positive_infinite", "extended_positive", None),
        ("positive_infinite", "extended_nonpositive", False),
        ("negative_infinite", "extended_nonnegative", False),
    ],
)
@pytest.mark.parametrize("reverse", [False, True])
def test_assumption_aware_infinite_equality(
    infinite_name, other_name, expected, reverse
):
    x, y = s.symbols("x y")
    assumptions = getattr(s.Q, infinite_name)(x) & getattr(s.Q, other_name)(y)
    left, right = (x, y) if not reverse else (y, x)
    assert is_eq(left, right, assumptions) is expected


@pytest.mark.parametrize("coefficient", [2, -3, s.Rational(2, 3)])
def test_shared_terms_with_numeric_coefficients_remain_undecided(coefficient):
    x = s.Symbol("x")
    term = coefficient * x
    assert is_eq(term + 1, term + 2) is None


def test_unevaluated_additive_coefficients_are_accumulated():
    x = s.Symbol("x")
    left = s.Add(x, x, evaluate=False)
    assert is_eq(left, 2 * x + 1) is None
    left = s.Add(x, -x, 1, evaluate=False)
    right = s.Add(x, -x, 2, evaluate=False)
    assert is_eq(left, right) is None


def test_piecewise_integral_preserves_its_original_problem():
    x, y = s.symbols("x y")
    integrand = s.Piecewise((0, s.Eq(s.cos(x - y), 0)), (x, True))
    # The safety correction must not manufacture an antiderivative.
    assert s.integrate(integrand, x) == s.Integral(integrand, x)


def test_assumed_finiteness_permits_cancellation():
    x = s.Symbol("x")
    assert is_eq(x, x + 1, s.Q.finite(x)) is False


def test_known_infinities_keep_exact_comparisons():
    assert is_eq(s.oo, s.oo) is True
    assert is_eq(-s.oo, -s.oo) is True
    assert is_eq(s.oo, -s.oo) is False
    assert is_eq(s.oo, s.Integer(1)) is False


def test_piecewise_affine_equality_distinguishes_finite_and_infinite_inputs():
    x = s.Symbol("x")
    f = s.Piecewise((1, s.Eq(x, x - 1)), (0, True))
    assert f.subs(x, s.oo) == 1
    assert f.subs(x, 0) == 0
