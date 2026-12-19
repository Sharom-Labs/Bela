"""A solution set in Complexes cannot contain zoo or other nonfinite points."""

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

CASES = json.loads(
    (Path(__file__).parent / "data" / "solveset_nonfinite_domain.json").read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["id"])
def test_native_excludes_reviewed_nonfinite_solutions(row):
    reference = tuple(outcome(row["case"], S))
    expected = corrected(("solveset.nonfinite-domain", row["id"]), reference)
    assert expected == tuple(row["right"]) == ("ok", "EmptySet")
    assert tuple(outcome(row["case"], R)) == expected


@pytest.mark.parametrize("kind", ["finite", "symbolic", "known-nonfinite"])
def test_valid_and_unknown_domain_memberships_are_preserved(kind):
    def observe(lib):
        x, y = lib.symbols("x y")
        f = {"finite": x**2 - 2, "symbolic": x + y, "known-nonfinite": x + lib.zoo}[
            kind
        ]
        return lib.srepr(lib.solveset(f, x))

    assert observe(R) == observe(S)
