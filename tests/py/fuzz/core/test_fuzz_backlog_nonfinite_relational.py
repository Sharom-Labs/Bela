"""Attribute complete backlog outcomes to the existing master safety subset."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from support.references.relational_nonfinite_reference import (
    reference_safety_subset,
)
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome

FIXTURE = json.loads(
    (
        Path(__file__).resolve().parent / "data/relational_nonfinite_backlog.json"
    ).read_text()
)
CASES = FIXTURE["cases"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_complete_original_and_actual_shrunk_adoption(row):
    raw = outcome(row["case"], S)
    native = outcome(row["case"], R)
    assert raw == row["sympy"]
    assert native == row["adopted"]
    assert corrected(("relational.nonfinite-master", row["id"]), raw) == tuple(native)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_constructor_phase_and_metadata_are_unchanged(row):
    case = dict(row["case"], op="srepr")
    before = outcome(case, S)
    assert before[0] == "ok"
    assert outcome(case, R) == before
    with reference_safety_subset():
        assert outcome(case, S) == before


def test_invalid_concrete_substitutions_are_not_waived():
    for lib in (S, R):
        with pytest.raises(TypeError):
            lib.Ge(lib.zoo, 0)
        with pytest.raises(TypeError):
            lib.Ge(lib.nan, 0)
