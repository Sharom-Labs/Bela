"""The Python shell shares checked native residue generation with C."""

import pytest
import sympy as reference
import sympy_bela.sympy as target


@pytest.mark.parametrize("p", [-10, -2, -1, 1, 2, 3, 4, 7, 12, 17])
def test_signed_moduli_and_primitive_cells(p):
    want = reference.quadratic_residues(p)
    got = target.quadratic_residues(p)
    assert got == want
    assert all(type(value) is int for value in got)


def test_zero_modulus_has_a_checked_error():
    with pytest.raises(ValueError, match=r"pow\(\) 3rd argument cannot be 0"):
        target.quadratic_residues(0)
