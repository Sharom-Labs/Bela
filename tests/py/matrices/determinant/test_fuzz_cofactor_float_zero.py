"""Cofactor signs use numeric operators, not the Mul constructor."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.fuzzing._fuzz_gen import build
from just.fuzzing._fuzz_ops import text

CASES = json.loads(
    Path(__file__)
    .parents[1]
    .joinpath("data")
    .joinpath("fuzz_cofactor_float_zero_20261114.json")
    .read_text()
)


@pytest.mark.parametrize("row", CASES, ids=lambda row: row["signature"])
def test_original_cofactor_findings_match_live_reference(row):
    case = row["case"]

    def run(module):
        expression = build(case["desc"], module)
        assert case["op"] == "cofactor_matrix"
        return text(expression.cofactor_matrix(), module)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize(
    "cls",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize("value", ["0.0", "-0.0", "1e-20", "-2.5"])
@pytest.mark.parametrize("position", range(4))
@pytest.mark.parametrize("method", ["berkowitz", "bareiss", "lu"])
def test_cofactor_numeric_zero_and_nonzero_controls(cls, value, position, method):
    def run(module):
        data = [module.Integer(1)] * 4
        data[position] = module.Float(value)
        matrix = getattr(module, cls)(2, 2, data)
        row, col = 1 - position // 2, 1 - position % 2
        # A raw zero Float and its singleton minor/determinant stay Float;
        # multiplication by the cofactor sign uses Float._new's exact zero.
        return tuple(
            text(result, module)
            for result in (
                matrix[row ^ 1, col ^ 1],
                matrix.minor(row, col, method=method),
                matrix.cofactor(row, col, method=method),
                matrix.cofactor_matrix(method=method),
                matrix.adjugate(method=method),
            )
        )

    assert run(sympy_bela) == run(sympy)
