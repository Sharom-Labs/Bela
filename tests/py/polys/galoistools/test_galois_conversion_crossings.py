"""Finite-field representation conversions preserve Python arithmetic."""

from fractions import Fraction

import pytest
import sympy_bela.sympy as sympy_bela
from sympy.polys import galoistools as oracle
from sympy_bela.sympy.polys import galoistools as actual


@pytest.mark.parametrize("p", [0, 1, 2, 5, -5, 2**63 - 1, -(2**63), 2**127 + 1])
@pytest.mark.parametrize(
    "coefficients",
    [
        [],
        [0, 0],
        [1, 0, 7, 2, 20],
        [-1, 2**64, -(2**512)],
        [0, Fraction(1, 3), Fraction(7, 3)],
        [True, False],
    ],
)
def test_values_and_errors_match(p, coefficients):
    def run(module, name, *args):
        try:
            return getattr(module, name)(*args)
        except Exception as error:  # noqa: BLE001 - compare the error
            return type(error).__name__

    for name in ["gf_from_int_poly", "gf_trunc"]:
        assert run(actual, name, coefficients, p) == run(oracle, name, coefficients, p)
    assert run(actual, "gf_to_int_poly", coefficients, p) == run(
        oracle, "gf_to_int_poly", coefficients, p
    )
    for c in coefficients:
        assert run(actual, "gf_int", c, p) == run(oracle, "gf_int", c, p)


def test_conversion_of_plain_values():
    assert actual.gf_to_int_poly([0, 10, -2], 5) == [0, 5, -2]
    for module in (actual, oracle):
        assert module.gf_from_int_poly([], object()) == []
        assert module.gf_to_int_poly([], object()) == []


def test_word_subtraction_overflow_uses_arbitrary_precision():
    for p in [-(2**63), -1, 0, 2**63 - 1]:
        for a in [-(2**63), -(2**63) + 1, 0, 2**63 - 1, 2**512]:
            assert actual.gf_int(a, p) == oracle.gf_int(a, p)


def test_symbolic_and_exact_domain_floor():
    gf = actual
    assert gf.gf_int(Fraction(4, 3), Fraction(5, 3)) == Fraction(-1, 3)
    assert gf.gf_int(sympy_bela.Rational(4, 3), sympy_bela.Rational(5, 3)) == -sympy_bela.Rational(
        1, 3
    )
    assert gf.gf_to_int_poly([10**100, 2], 10**100 + 1) == [-1, 2]


def test_gf_lshift_negative_count_is_a_noop():
    from sympy_bela.sympy import ZZ

    assert actual.gf_lshift([3, 2, 4], -2, ZZ) == [3, 2, 4]
    assert actual.gf_lshift([3, 2, 4], 2, ZZ) == [3, 2, 4, 0, 0]
