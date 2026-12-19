"""Cleared denominator records retain their domain and compose with matrices."""

import gc

import sympy_bela.sympy as s
from sympy_bela.sympy.polys.matrices import DM
from sympy_bela.sympy.polys.matrices.domainscalar import DomainScalar


def test_clear_denoms_record_and_numerator_compose():
    matrix = DM([[(1, 2), (1, 3)], [0, (1, 4)]], s.QQ)
    for sparse in (False, True):
        source = matrix.to_sparse() if sparse else matrix
        denominator, numerator = source.clear_denoms(convert=True)
        assert isinstance(denominator, DomainScalar)
        assert denominator.domain is s.ZZ
        assert denominator.to_sympy() == 12
        assert numerator.domain == s.ZZ
        assert numerator.to_Matrix() == s.Matrix([[6, 4], [0, 3]])


def test_existing_real_parent_identity_is_retained():
    field = s.RealField(80)
    matrix = DM([[field(1.5)]], field)
    denominator, _ = matrix.clear_denoms()
    assert denominator.domain is matrix.domain


def test_fractional_parent_survives_collection():
    x = s.Symbol("x")
    field = s.QQ.frac_field(x)
    matrix = DM([[field.from_sympy(1 / (x + 1)), field.from_sympy(x / (x + 2))]], field)
    denominator, numerator = matrix.clear_denoms(convert=True)
    del matrix, field
    gc.collect()
    assert s.expand(denominator.to_sympy()) == x**2 + 3 * x + 2
    assert numerator.to_Matrix().applyfunc(s.expand) == s.Matrix(
        [[x + 2, x * (x + 1)]]
    ).applyfunc(s.expand)
