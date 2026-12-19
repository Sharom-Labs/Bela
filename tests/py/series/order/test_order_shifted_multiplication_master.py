"""#30575: preserve the valuation of whole factors multiplying shifted O."""

import pytest
import sympy_bela.sympy as s


def test_complete_original_issue_29832():
    x = s.Symbol("x")
    assert ((1 + s.O((x - 5) ** 3, (x, 5))) * (x - 5)).expand() == -5 + x + s.O(
        (x - 5) ** 4, (x, 5)
    )
    assert ((1 + s.O((x + 4) ** 2, (x, -4))) * (x + 4)).expand() == 4 + x + s.O(
        (x + 4) ** 3, (x, -4)
    )
    assert ((1 + s.O((x - 5) ** 3, (x, 5))) * (x + 2)).expand() == 2 + x + s.O(
        (x - 5) ** 3, (x, 5)
    )
    assert ((1 + s.O((x - 5) ** 2, (x, 5))) * (x - 5) ** 3).expand() == (
        (x - 5) ** 3
    ).expand() + s.O((x - 5) ** 5, (x, 5))


@pytest.mark.parametrize("point", [-4, 5, s.Rational(3, 2)])
@pytest.mark.parametrize("order", [2, 3, 4])
@pytest.mark.parametrize("vanishing", [1, 2, 3])
def test_independent_polynomial_valuation_is_preserved(point, order, vanishing):
    x = s.Symbol("x")
    h = x - point
    factor = 3 * h**vanishing + 2 * h ** (vanishing + 1)
    # Independent exact derivative certificate for the factor's valuation.
    assert all(s.diff(factor, x, j).subs(x, point) == 0 for j in range(vanishing))
    assert s.diff(factor, x, vanishing).subs(x, point) == 3 * s.factorial(vanishing)
    actual = ((1 + s.O(h**order, (x, point))) * factor).expand()
    assert actual == factor.expand() + s.O(h ** (order + vanishing), (x, point))


@pytest.mark.parametrize("error_on_left", [False, True])
def test_noncommuting_factor_order_is_not_changed_like_master(error_on_left):
    x = s.Symbol("x")
    a, b = s.symbols("A B", commutative=False)
    error = s.O((x - 5) ** 3, (x, 5))
    original = (a + error) * b * (x - 5) if error_on_left else a * (b + error) * (x - 5)
    actual = original.expand()
    assert actual == x * a * b - 5 * a * b + s.O((x - 5) ** 4, (x, 5))
    # Pin moves the selected B+O group in front of A. The matrix commutator
    # is nonzero, so its erroneous linear term cannot be absorbed in O(h**4).
    left = s.Matrix([[1, 1], [0, 1]])
    right = s.Matrix([[1, 0], [1, 1]])
    assert left * right - right * left == s.diag(1, -1)


def test_zero_point_infinity_and_nonvanishing_controls():
    x = s.Symbol("x")
    assert ((1 + s.O(x**3)) * x**2).expand() == x**2 + s.O(x**5)
    assert ((1 + s.O(x**-3, (x, s.oo))) * (x - 5)).expand() == x - 5 + s.O(
        x**-2, (x, s.oo)
    )
    assert ((1 + s.O((x - 5) ** 3, (x, 5))) * (x + 2)).expand() == x + 2 + s.O(
        (x - 5) ** 3, (x, 5)
    )
