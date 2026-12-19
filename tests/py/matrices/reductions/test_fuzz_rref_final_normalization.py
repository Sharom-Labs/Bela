"""The exact-domain shortcut retains the final expression normalization."""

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

CASES = json.loads(
    Path(__file__)
    .parents[1]
    .joinpath("data")
    .joinpath("fuzz_rref_forms_20261114.json")
    .read_text()
)
CLASSES = ["Matrix", "ImmutableMatrix", "SparseMatrix", "ImmutableSparseMatrix"]


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
@pytest.mark.parametrize("matrix_class", CLASSES)
@pytest.mark.parametrize("normalize_last", [True, False])
def test_rref_original_forms_match_live_reference(row, matrix_class, normalize_last):
    def run(module):
        original = build(row["case"]["desc"], module)
        matrix = getattr(module, matrix_class)(original)
        reduced, pivots = matrix.rref(normalize_last=normalize_last)
        return module.srepr(reduced), pivots

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
@pytest.mark.parametrize("matrix_class", CLASSES)
def test_nullspace_uses_the_same_final_rref_forms(row, matrix_class):
    def run(module):
        matrix = getattr(module, matrix_class)(build(row["case"]["desc"], module))
        basis = matrix.nullspace()
        for vector in basis:
            residual = matrix * vector
            assert all(module.cancel(entry) == 0 for entry in residual)
        return [module.srepr(vector) for vector in basis]

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("row", CASES, ids=lambda row: str(row["index"]))
@pytest.mark.parametrize("matrix_class", CLASSES)
@pytest.mark.parametrize("value", [1, 2, 3, 7, 11])
def test_finite_specializations_keep_exact_pivots(row, matrix_class, value):
    def run(module):
        matrix = getattr(module, matrix_class)(build(row["case"]["desc"], module))
        substitutions = {
            symbol: value + index
            for index, symbol in enumerate(sorted(matrix.free_symbols, key=str))
        }
        matrix = matrix.subs(substitutions)
        reduced, pivots = matrix.rref()
        assert pivots == (0, 1)
        for vector in matrix.nullspace():
            assert matrix * vector == module.zeros(matrix.rows, 1)
        return module.srepr(reduced), pivots

    assert run(sympy_bela) == run(sympy)
