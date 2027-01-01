"""A linear polynomial is irreducible modulo every prime."""

import pytest
from sympy_bela.sympy import Poly, symbols

x = symbols("x")


@pytest.mark.parametrize("p", [2**61 - 1, 2**89 - 1, 2**127 - 1])
def test_constant_and_linear(p):
    assert Poly(5, x, modulus=p).factor_list() == (5, [])
    f = Poly(3 * x - 1, x, modulus=p)
    c, factors = f.factor_list()
    assert c == 3
    ((g, multiplicity),) = factors
    assert multiplicity == 1
    assert g.LC() == 1
    assert (3 * g.nth(0) + 1) % p == 0
    assert f.is_irreducible
