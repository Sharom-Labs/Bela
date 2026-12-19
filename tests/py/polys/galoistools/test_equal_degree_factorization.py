"""Equal-degree factorization must either split the polynomial or stop."""

import pytest
from sympy_bela.sympy.polys.domains import ZZ
from sympy_bela.sympy.polys.galoistools import gf_edf_zassenhaus, gf_mul


@pytest.mark.parametrize("prime", [2, 3])
def test_zassenhaus_declines_when_no_factor_has_the_claimed_degree(prime):
    # Neither polynomial has any field root, so neither has a linear factor.
    polynomial = [1, 1, 1] if prime == 2 else [1, 0, 1]
    assert all((x * x + polynomial[1] * x + 1) % prime for x in range(prime))
    with pytest.raises(ValueError):
        gf_edf_zassenhaus(polynomial, 1, prime, ZZ)


@pytest.mark.parametrize(
    "prime, factors",
    [(2, [[1, 0, 1, 1], [1, 1, 0, 1]]), (5, [[1, 1], [1, 2], [1, 3], [1, 4]])],
)
def test_zassenhaus_recovers_a_product_of_equal_degree_factors(prime, factors):
    polynomial = [1]
    for factor in factors:
        polynomial = gf_mul(polynomial, factor, prime, ZZ)
    assert gf_edf_zassenhaus(polynomial, len(factors[0]) - 1, prime, ZZ) == factors
