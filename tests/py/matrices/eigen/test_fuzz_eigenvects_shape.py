"""Shape failures keep the domain-route exception, including nonfinite entries."""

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
    .joinpath("fuzz_eigenvects_shape_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["index"])
def test_original_shape_failures_match_live_sympy(row):
    assert outcome(row["case"], sympy_bela) == outcome(row["case"], sympy)


@pytest.mark.parametrize(
    "matrix_class",
    ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"],
)
@pytest.mark.parametrize(
    "entries",
    [
        "[[oo, 0, 0], [2, x, x]]",
        "[[-1, nan, x], [0, 0, 1]]",
        "[[oo, 3, 2*y/3], [2, x, 3*x/4]]",
        "[[sqrt(2), 1, x], [0, 0, 1]]",
        "[[sin(x), 1, x], [0, 0, 1]]",
        "[[sin(x), oo, x], [0, 0, 1]]",
        "[[1, 2, 3], [4, 5, 6]]",
    ],
)
def test_nonsquare_eigenvects_exact_exception(matrix_class, entries):
    def run(module):
        namespace = {
            name: getattr(module, name) for name in ("oo", "nan", "sin", "sqrt")
        }
        namespace.update(x=module.Symbol("x"), y=module.Symbol("y"))
        matrix = getattr(module, matrix_class)(
            eval(entries, {"__builtins__": {}}, namespace)
        )
        with pytest.raises(Exception) as captured:
            matrix.eigenvects()
        error = captured.value
        return type(error).__name__, str(error)

    assert run(sympy_bela) == run(sympy)
