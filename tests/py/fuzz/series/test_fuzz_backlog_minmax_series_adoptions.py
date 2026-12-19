"""Whole legacy calls covered by the existing local Min/Max correction.

Reference branch inputs follow independently proved real local identities.
They are not transformations of either program's computed series output.
"""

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

from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    (Path(__file__).parent / "data/local_minmax_backlog.json").read_text()
)
CASES = DATA["cases"]


@pytest.mark.parametrize("ident", CASES)
def test_complete_original_and_actual_minimum_outcomes(ident):
    row = CASES[ident]
    old = outcome(row["case"], S)
    assert old == row["old"]
    assert old[0] == "err"
    assert outcome(row["case"], R) == adopted_expected(CASES, ident, old)


@pytest.mark.parametrize("ident", CASES)
def test_original_constructor_behavior_is_unchanged(ident):
    case = dict(CASES[ident]["case"], op="srepr")
    old = outcome(case, S)
    assert old[0] == "ok"
    assert outcome(case, R) == old
