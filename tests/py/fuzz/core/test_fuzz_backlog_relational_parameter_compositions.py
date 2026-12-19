"""Whole simplify calls inheriting the existing parameter-domain guard."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from core_adoption_expectations import adopted_expected
from support.references.relational_parameter_reference import (
    reference_relational_parameter_safety,
)

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear

DATA = json.loads(
    (
        Path(__file__).resolve().parent / "data/relational_parameter_compositions.json"
    ).read_text()
)
CASES = DATA["cases"]


def _reference(case, stored_sympy_reference):
    def compute():
        _clear(S)
        return outcome(case, S)

    return stored_sympy_reference(
        "unpatched relational-parameter witness: normalised text or exception class",
        case,
        compute,
    )


@pytest.mark.parametrize("ident", CASES)
def test_complete_outcomes_change_only_by_the_existing_reference_guard(
    ident, stored_sympy_reference
):
    row = CASES[ident]
    actual = outcome(row["case"], R)
    old = _reference(row["case"], stored_sympy_reference)
    assert old == row["old"]
    assert actual == adopted_expected(CASES, ident, old)


@pytest.mark.parametrize("ident", CASES)
def test_unchanged_constructor_calls_keep_their_full_snapshots(
    ident, stored_sympy_reference
):
    row = CASES[ident]
    constructor = dict(row["case"], op="srepr")
    assert row["construction_native"] == row["construction_sympy"]
    assert outcome(constructor, R) == row["construction_native"]
    assert _reference(constructor, stored_sympy_reference) == row["construction_sympy"]


@pytest.mark.parametrize("lib", [S, R])
@pytest.mark.parametrize("degree", [1, 2, 3])
def test_valid_associated_legendre_domains_remain_available(lib, degree):
    assert lib.assoc_legendre(degree, 1, 1) == 0
    x = lib.Symbol("x")
    assert lib.chebyshevt(degree, x).is_polynomial(x)


@pytest.mark.parametrize("lib", [S, R])
def test_invalid_concrete_degree_and_nan_comparison_still_raise(lib):
    with reference_relational_parameter_safety():
        with pytest.raises(ValueError, match="2nd index"):
            lib.assoc_legendre(0, 1, 1)
        with pytest.raises(TypeError):
            lib.Gt(lib.nan, 1)


@pytest.mark.parametrize("lib", [S, R])
def test_exact_zero_and_finite_order_normalization_are_unchanged(lib):
    x = lib.Symbol("x")
    with reference_relational_parameter_safety():
        assert lib.simplify(lib.Ge(2 * x, 4)) == lib.Ge(x, 2)
        assert (
            lib.simplify(lib.Eq((x + 1) ** 2, x**2 + 2 * x + 1, evaluate=False))
            == lib.true
        )
