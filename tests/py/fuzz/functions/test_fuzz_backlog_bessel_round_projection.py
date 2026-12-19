"""Preserve defined Bessel expressions across source numeric-round recursion."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.round_real_projection_reference import (
    reference_round_real_projection,
)
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome
from just.fuzzing._fuzz_run import _clear
from just.fuzzing._fuzz_self_check import run as check

DATA = json.loads(
    (Path(__file__).parent / "data/bessel_round_real_projection.json").read_text()
)
CASES = DATA["cases"]


@pytest.mark.parametrize("name", CASES)
def test_whole_original_and_actual_minimum(name):
    row = CASES[name]
    actual = outcome(row["case"], R)
    _clear(S)
    old = outcome(row["case"], S)
    assert old == row["old"] == ["err", "RecursionError"]
    assert actual == row["expected"]
    assert tuple(actual) == corrected(("bessel.round-real-projection", name), old)
    _clear(S)
    with reference_round_real_projection() as hits:
        assert outcome(row["case"], S) == actual
        assert hits
    _clear(S)
    assert outcome(row["case"], S) == old


@pytest.mark.parametrize("name", CASES)
def test_original_constructors_and_value_are_untouched(name):
    row = CASES[name]
    ctor_case = dict(row["case"], op="srepr")
    assert outcome(ctor_case, R) == outcome(ctor_case, S) == row["construction"]
    check_result = check(
        row["case"], {"sympy_bela": row["expected"], "sympy": row["old"]}, budget=3
    )
    assert check_result["precision_bits"] >= 334
    assert check_result["sympy_bela"]["status"] == "passed"
    assert check_result["sympy_bela"]["checked"] >= 16
    assert check_result["sympy"]["status"] == "unknown"
    # Native is literally the original constructor, not a numeric substitute;
    # these finite samples are sanity checks, not a general equivalence proof.

    # Analytically |1-exp(i)| = 2*sin(1/2)>0. Thus the order is real,
    # lies strictly between 0 and 1, and is not a half integer. Projection
    # Re(order)=order is exact when the imaginary component is zero.
