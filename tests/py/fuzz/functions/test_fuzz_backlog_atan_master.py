"""Two legacy consumers of the already-approved master atan(zoo) adoption."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from sympy.core.cache import clear_cache
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    (Path(__file__).parent / "data" / "fuzz_backlog_atan_master.json").read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_whole_reviewed_master_outcome(row):
    clear_cache()
    old = tuple(outcome(row["case"], S))
    assert old == tuple(row["old_reference"])
    expected = corrected(("atan.master-28361", row["id"]), old)
    assert expected == tuple(row["adopted_reference"])
    if row["case"]["op"] == "inv":
        # The determinant contains atan(zoo), which has no value: it can't be
        # told whether it is zero, and nothing is divided by it.
        expected = ("err", "ValueError")
    assert tuple(outcome(row["case"], R)) == expected


def test_generic_arguments_keep_the_existing_behavior():
    assert R.srepr(R.atan(R.Symbol("ordinary"))) == S.srepr(
        S.atan(S.Symbol("ordinary"))
    )
    assert R.atan(0) == 0
