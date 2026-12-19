"""LCM is a comparison of powers, not a fixed-width integer conversion."""

from fractions import Fraction

import pytest
from sympy.polys.distributedmodules import sdm_monomial_lcm as oracle_sdm
from sympy.polys.monomials import monomial_lcm as oracle
from sympy_bela.sympy.polys.distributedmodules import sdm_monomial_lcm
from sympy_bela.sympy.polys.monomials import monomial_lcm


@pytest.mark.parametrize("container", [tuple, list, iter])
@pytest.mark.parametrize(
    "left,right",
    [
        ([], []),
        ([1, 4, 2], [3, 2, 0]),
        ([1, 2], []),
        ([1, 2], [4]),
        ([1], [4, 2]),
        ([2**512, -(2**128)], [2**513, 7]),
        ([Fraction(1, 3), Fraction(7, 2)], [Fraction(2, 3), 3]),
        ([1.5, 4.0], [2.5, 1]),
    ],
)
def test_values_and_selected_object_identity(container, left, right):
    expected = oracle(container(left), container(right))
    actual = monomial_lcm(container(left), container(right))
    assert actual == expected
    assert all(a is b for a, b in zip(actual, expected))


def test_module_metadata_and_unused_right_component():
    component = object()
    left = (component, 2**512, Fraction(1, 3))
    right = (object(), 2**513, Fraction(2, 3))
    result = sdm_monomial_lcm(left, right)
    expected = oracle_sdm(left, right)
    assert all(a is b for a, b in zip(result, expected))
    assert result[0] is component


def test_nan_selection_and_comparison_errors():
    for left, right in [(float("nan"), 1.0), (1.0, float("nan"))]:
        assert monomial_lcm((left,), (right,))[0] is oracle((left,), (right,))[0]
