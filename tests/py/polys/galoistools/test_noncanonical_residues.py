"""Strict helpers retain input representatives only where the reference does."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from sympy_bela.sympy import ZZ
from sympy_bela.sympy.polys.galoistools import gf_factor_sqf, gf_sub_ground, gf_zassenhaus


# Noncanonical residue representatives are deliberate Python API behavior.
@pytest.mark.parametrize("leading, factors", [(-1, [[1, 3, 1]]), (11, [[1, 2, 4]])])
def test_square_free_factorization_returns_original_leading_coefficient(
    leading, factors
):
    assert gf_factor_sqf([leading, 2, 4], 5, ZZ, "berlekamp") == (leading, factors)


def test_ground_subtraction_does_not_reduce_the_unchanged_prefix():
    f = [2**63, 2, 4]
    assert gf_sub_ground(f, 2, 5, ZZ) == [2**63, 2, 2]
    assert gf_sub_ground([4], 4, 5, ZZ) == []
    assert gf_sub_ground([], 2, 5, ZZ) == [3]


def test_irreducible_zassenhaus_keeps_input_representatives():
    f = [1, 4, -(2**31)]
    assert gf_zassenhaus(f, 5, ZZ) == [f]
    assert gf_zassenhaus([1, 0, 4], 5, ZZ) == [[1, 1], [1, 4]]


@pytest.mark.parametrize("modulus", [0, 1, 2, 3, 5, 7])
@pytest.mark.parametrize("coefficient", [1, -1, 7, 2**64 + 1, 10**100 + 3])
def test_factor_preserves_unreduced_leading_coefficient(modulus, coefficient):
    def outcome(lib):
        gf = importlib.import_module(lib.__name__ + ".polys.galoistools")
        try:
            return ("ok", gf.gf_factor([coefficient], modulus, lib.ZZ))
        except (ZeroDivisionError, lib.polys.polyerrors.NotInvertible) as error:
            return ("error", type(error).__name__, str(error))

    assert outcome(sympy_bela) == outcome(sympy)


@pytest.mark.parametrize(
    "coefficients,modulus",
    [([], 1), ([0], 1), ([7, 1], 3), ([-7, 1], 3), ([12, 4, 1], 5)],
)
def test_factor_retains_leading_coefficient_with_factors(coefficients, modulus):
    def run(lib):
        return importlib.import_module(lib.__name__ + ".polys.galoistools").gf_factor(
            coefficients, modulus, lib.ZZ
        )

    assert run(sympy_bela) == run(sympy)


def add_ground_outcome(lib, coefficients, value, modulus):
    function = importlib.import_module(
        lib.__name__ + ".polys.galoistools"
    ).gf_add_ground
    try:
        result = function(coefficients, value, modulus, lib.ZZ)
        return type(result).__name__, result
    except Exception as error:  # noqa: BLE001 - compare exact source failures
        return type(error).__name__, str(error)


@pytest.mark.parametrize(
    "coefficients", [[], [0], [3, 2, 4], [0, 2, 4], [3, 2, 0], (), (1,), (3, 2, 4)]
)
@pytest.mark.parametrize(
    "value,modulus", [(2, 2), (-7, 5), (2**80, 2**70 + 3), (2, -5), (1, 0)]
)
def test_unreduced_coefficients_and_sequence_types(coefficients, value, modulus):
    assert add_ground_outcome(
        sympy_bela, coefficients, value, modulus
    ) == add_ground_outcome(sympy, coefficients, value, modulus)


def test_untouched_prefix_keeps_identity():
    lib = sympy_bela
    marker = object()
    function = importlib.import_module(
        lib.__name__ + ".polys.galoistools"
    ).gf_add_ground
    source = [marker, 4]
    result = function(source, 2, 2, lib.ZZ)
    assert result[0] is marker
    assert result[1] == 0
    assert source == [marker, 4]
