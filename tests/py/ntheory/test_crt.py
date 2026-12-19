"""Checked CRT must describe the full solution class, not only a witness."""

from math import lcm, prod

import pytest
from sympy_bela.sympy.ntheory.modular import crt


@pytest.mark.parametrize("moduli", [(4, 6), (3, 6), (7, 7), (4, 6, 9)])
@pytest.mark.parametrize("symmetric", [False, True])
def test_checked_crt_preserves_every_solution(moduli, symmetric):
    residues = [0] * len(moduli)
    x, period = crt(moduli, residues, symmetric=symmetric)
    bound = prod(moduli)
    assert {
        i for i in range(bound) if all(i % m == r for m, r in zip(moduli, residues))
    } == {i for i in range(bound) if (i - x) % period == 0}
    assert (x, period) == (0, lcm(*moduli))
    assert crt(moduli, residues, symmetric=symmetric, check=False) == (0, bound)
