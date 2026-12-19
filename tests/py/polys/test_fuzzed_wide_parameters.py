"""Keep exact polynomial cutoffs until the operation has used them."""

import pytest
from sympy_bela.sympy import QQ, ZZ, Rational, ring
from sympy_bela.sympy.polys.distributedmodules import sdm_deg, sdm_ecart
from sympy_bela.sympy.polys.factortools import dup_zz_cyclotomic_poly
from sympy_bela.sympy.polys.puiseux import puiseux_ring
from sympy_bela.sympy.polys.ring_series import rs_cot, rs_trunc


def test_sparse_module_degree_uses_wide_exponents_but_not_the_component():
    f = [((2**63, 2, 0), ZZ(2)), ((1, 0, 1), ZZ(-1)), ((0, 0, 0), ZZ(3))]
    assert sdm_ecart(f) == 0 and sdm_deg(f) == 2
    f = [((0, 1), ZZ(1)), ((1, 2**80), ZZ(1))]
    assert sdm_ecart(f) == 2**80 - 1
    assert sdm_deg(f) == 2**80


def test_monomial_quotient_outside_dividend_support():
    _, x = ring("x", ZZ)
    f = 2 * x**3 + 6 * x + 1
    assert f.quo_term(((50 * 10**18,), 2)) == 0
    with pytest.raises(ZeroDivisionError, match="polynomial division"):
        f.quo_term(((50 * 10**18,), 0))
    assert f.quo_term(((1,), 2)) == x**2 + 3


def test_truncation_compares_wide_degree_and_precision():
    r, x, y = ring("x,y", ZZ)
    p = x**3 + 2 * x + y
    assert rs_trunc(p, x, 2**63) == p
    assert rs_trunc(p, x, -(2**70)) == 0
    assert rs_trunc(p, x, 3) == 2 * x + y
    wide = r.from_dict({(2**63, 0): 1, (2**63 - 1, 0): 1})
    assert rs_trunc(wide, x, 2**63).to_dict() == {(2**63 - 1, 0): 1}


def test_cotangent_negative_precision_that_removes_the_whole_input():
    _, x = puiseux_ring("x", QQ)
    with pytest.raises(
        ValueError, match=r"^not enough values to unpack \(expected 2, got 0\)$"
    ):
        rs_cot(x, x, -2)
    assert rs_cot(x, x, 0) == x**-1


@pytest.mark.parametrize(
    ("n", "message"), [(1.0, "1.0"), (Rational(3, 2), "3/2"), (True, "True")]
)
def test_cyclotomic_index_rejects_nonintegers(n, message):
    with pytest.raises(ValueError) as exc:
        dup_zz_cyclotomic_poly(n, ZZ)
    assert str(exc.value) == f"{message} is not an integer"
    assert dup_zz_cyclotomic_poly(1, ZZ) == [1, -1]
    with pytest.raises(IndexError, match="'m' must be positive, got -1"):
        dup_zz_cyclotomic_poly(-1, ZZ)
