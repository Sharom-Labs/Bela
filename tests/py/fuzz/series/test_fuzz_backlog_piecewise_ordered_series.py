"""O(0) cannot represent a function nonzero on a whole punctured ray."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy as S
import sympy_bela.sympy as R
from verified_sympy_bugs import corrected

from just.fuzzing._fuzz_ops import outcome

DATA = json.loads(
    Path(__file__)
    .with_name("data")
    .joinpath("piecewise_ordered_series.json")
    .read_text()
)


@pytest.mark.parametrize("label", ["original", "minimum"])
def test_ordered_series_reference_defect_is_not_a_native_zero_series(label):
    row = DATA["original"] if label == "original" else DATA
    actual_reference = tuple(outcome(row["case"], S))
    assert actual_reference == (
        "ok",
        "Order(Integer(0), Tuple(Symbol('x'), Integer(0)))",
    )
    expected = corrected(("series.piecewise-ordered", label), actual_reference)
    assert expected == ("err", "NotImplementedError")  # unknown, not a computed series
    assert tuple(outcome(row["case"], R)) == expected
