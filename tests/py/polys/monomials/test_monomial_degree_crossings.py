"""Degree reductions preserve Python arithmetic without vector conversion."""

from fractions import Fraction

import pytest
from sympy.polys import distributedmodules as oracle_sdm
from sympy.polys import monomials as oracle_monomials
from sympy_bela.sympy.polys import distributedmodules as actual_sdm
from sympy_bela.sympy.polys import monomials as actual_monomials


@pytest.mark.parametrize(
    "powers",
    [
        (),
        (0,),
        (2, 1, 7),
        (1,) * 1024,
        (2**63 - 1, 1),
        (2**64 - 1, 2**64),
        (2**512, 2**513, -(2**511)),
        (-1, -2, 5),
        (True, False, True),
        (Fraction(2, 3), Fraction(1, 3)),
    ],
)
def test_python_arithmetic_and_component_is_not_a_power(powers):
    expected = oracle_monomials.monomial_deg(powers)
    for container in (tuple, list):
        assert actual_monomials.monomial_deg(container(powers)) == expected
        # A module component is metadata, not part of the reduction. It
        # need not fit the Rust exponent type, or even be a Python integer.
        for component in (0, -1, 2**1024, object()):
            value = container((component,) + powers)
            assert actual_sdm.sdm_monomial_deg(value) == oracle_sdm.sdm_monomial_deg(
                value
            )
    assert actual_monomials.monomial_deg(iter(powers)) == expected
