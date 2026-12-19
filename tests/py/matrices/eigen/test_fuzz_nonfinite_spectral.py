"""Original 2026-11-14 fuzz inputs, not simplified scalar substitutes."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_ops import outcome

CASES = json.loads(
    Path(__file__)
    .parents[1]
    .joinpath("data")
    .joinpath("fuzz_nonfinite_spectral_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
def test_nonfinite_spectral_input_matches_live_sympy(row):
    assert outcome(row["case"], sympy_bela) == outcome(row["case"], sympy)
