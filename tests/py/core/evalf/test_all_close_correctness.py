"""Exact nonnumeric structure and bijections for approximate unordered operands."""

from fractions import Fraction
from itertools import combinations, permutations

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.core.numbers import all_close


@pytest.mark.parametrize("kind", ["symbol", "assumptions", "dummy", "nested", "tuple"])
def test_distinct_nonnumeric_atoms_are_not_close(kind):
    x, y = s.symbols("x y")
    pairs = {
        "symbol": (x, y),
        "assumptions": (x, s.Symbol("x", positive=True)),
        "dummy": (s.Dummy("x"), s.Dummy("x")),
        "nested": (s.sin(x), s.sin(y)),
        "tuple": (s.Tuple(x, 1), s.Tuple(y, 1)),
    }
    a, b = pairs[kind]
    assert a != b
    assert all_close(a, b) is False
    assert all_close(b, a) is False


@pytest.mark.parametrize("scale", [1, 2, s.Rational(2, 3)])
@pytest.mark.parametrize("held", [False, True])
def test_missing_product_factor_is_not_an_identity(scale, held):
    x, y = s.symbols("x y")
    a = scale * x
    b = s.Mul(scale, x, y, evaluate=not held)
    assert all_close(a, b) is False
    assert all_close(b, a) is False
    # Concrete independent counterexample, not the comparator under test.
    assert a.subs({x: 1, y: 2}).doit() != b.subs({x: 1, y: 2}).doit()


def test_held_product_multiplicities_are_not_discarded():
    x = s.Symbol("x")
    a = s.Mul(x, x, evaluate=False)
    assert all_close(a, x) is False
    assert all_close(x, a) is False
    assert all_close(a, s.Mul(x, x, evaluate=False)) is True


def test_add_matching_cannot_reuse_a_target_term():
    x = s.Symbol("x")
    a = s.exp(1.0 * x) + s.exp(1.001 * x)
    b = s.exp(1.002 * x) + s.exp(2.0 * x)
    assert all_close(a, b, rtol=0, atol=0.01) is False
    assert all_close(b, a, rtol=0, atol=0.01) is False


def test_add_matching_can_reassign_an_exact_key():
    x = s.Symbol("x")
    a = s.exp(1.0 * x) + 2 * s.exp(1.02 * x)
    b = 2 * s.exp(1.0 * x) + s.exp(0.99 * x)
    # The coefficient-1 terms must match each other, as must coefficient-2.
    assert all_close(a, b, rtol=0, atol=0.03) is True
    assert all_close(b, a, rtol=0, atol=0.03) is True


POINTS = ((10, 10), (12, 10), (11, 9), (9, 11), (8, 12), (13, 9))
SETS = list(combinations(POINTS, 2)) + list(combinations(POINTS, 3))


@pytest.mark.parametrize("a", SETS)
@pytest.mark.parametrize("b", SETS)
def test_finite_sets_against_independent_exhaustive_bijections(a, b):
    x, y = s.symbols("x y")
    left = s.FiniteSet(*(s.Rational(p, 10) * x + s.Rational(q, 10) * y for p, q in a))
    right = s.FiniteSet(*(s.Rational(p, 10) * x + s.Rational(q, 10) * y for p, q in b))
    # Fraction/permutation arithmetic is independent of every native comparator.
    expected = len(a) == len(b) and any(
        all(
            all(abs(Fraction(u - v, 10)) <= Fraction(11, 100) for u, v in zip(p, q))
            for p, q in zip(a, order)
        )
        for order in permutations(b)
    )
    assert all_close(left, right, rtol=0, atol=0.11) is expected


def test_original_trig_solution_set_without_changing_any_expected_member():
    x = s.Symbol("x")
    actual = s.solveset(s.cos(2 * x) - 0.5, x, s.Interval(0, 2 * s.pi))
    expected = s.FiniteSet(
        0.523598775598299,
        -0.523598775598299 + 1.0 * s.pi,
        -0.523598775598299 + 2.0 * s.pi,
        0.523598775598299 + 1.0 * s.pi,
    )
    assert all_close(actual, expected) is True
    assert all_close(expected, actual) is True
    # The four analytic roots of cos(2*x)=1/2 on [0,2*pi] are independent
    # certificates for the solver output, not merely another all_close call.
    assert len(actual) == 4
    for angle in (s.pi / 6, 5 * s.pi / 6, 7 * s.pi / 6, 11 * s.pi / 6):
        assert any(abs(float((value - angle).evalf())) < 1e-14 for value in actual)


def test_lists_and_tuples_stay_ordered_and_tolerances_stay_relative_to_expected():
    assert (
        all_close([s.Rational(3, 2), 1], [1, s.Rational(3, 2)], rtol=0, atol=0.1)
        is False
    )
    assert all_close((1, 2), (2, 1), rtol=0, atol=0.1) is False
    assert all_close(1, 2, rtol=0.6, atol=0) is True
    assert all_close(2, 1, rtol=0.6, atol=0) is False


def test_product_matching_can_reassign_an_exact_factor():
    x = s.Symbol("x")
    a = s.Mul(s.exp(x), s.exp(1.1 * x), evaluate=False)
    b = s.Mul(s.exp(x), s.exp(0.9 * x), evaluate=False)
    assert all_close(a, b, rtol=0, atol=0.11) is True
    assert all_close(b, a, rtol=0, atol=0.11) is True


def test_noncommuting_factor_order_is_preserved():
    a, b = s.symbols("A B", commutative=False)
    assert all_close(a * b, b * a) is False
    assert all_close(a * b, 1.0 * a * b) is True
    left = s.Matrix([[1, 1], [0, 1]])
    right = s.Matrix([[1, 0], [1, 1]])
    assert left * right != right * left
