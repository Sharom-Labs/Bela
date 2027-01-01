"""Domains and spaces of something else are ordinary errors."""

import pytest
from sympy_bela.sympy import symbols
from sympy_bela.sympy.stats.crv import ProductContinuousDomain
from sympy_bela.sympy.stats.frv import IndependentProductPSpace, ProductFiniteDomain

x = symbols("x")


@pytest.mark.parametrize(
    "call",
    [
        lambda: IndependentProductPSpace(x),
        lambda: ProductContinuousDomain(x**2),
        lambda: ProductFiniteDomain(x**2),
    ],
)
def test_not_a_stats_object(call):
    with pytest.raises((TypeError, AttributeError)):
        call()
