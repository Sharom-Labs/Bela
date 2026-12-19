"""The two legacy AST adoptions keep exact old inputs and old outcomes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from fortran_intrinsic_adoptions import DATA, fortran_intrinsic_expected


@pytest.mark.parametrize("case", DATA["cases"])
def test_old_reference_value_is_required_before_adoption(case):
    assert (
        fortran_intrinsic_expected(case["key"], case["reference"]) == case["corrected"]
    )
    with pytest.raises(AssertionError):
        fortran_intrinsic_expected(case["key"], "changed reference")
    assert (
        fortran_intrinsic_expected([case["key"][0], "different input"], "unchanged")
        == "unchanged"
    )
