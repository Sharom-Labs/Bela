"""Sparse oracle fixtures pair stored cells with explicit sparse indices."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib

import pytest
import sympy

sys.path.insert(0, str((Path(__file__).resolve().parents[4] / "just")))
arguments = importlib.import_module("_capi_native_tests.arguments")
fixtures = importlib.import_module("_native_cases_data.tensor.tensor_factories34.cases")
AV = importlib.import_module("_native_case_types").AV


@pytest.mark.parametrize("library", ["sympy", "sympy_bela"])
def test_tensor_product_sparse_fixture_contents(library):
    lib = importlib.import_module("sympy_bela.sympy" if library == "sympy_bela" else library)
    sparse = [
        value
        for _, args, _ in fixtures.CASES
        for value in args
        if isinstance(value, AV) and value.indices is not None
    ]
    assert len(sparse) == 3
    for fixture, expected in zip(sparse, ([0, 2], [0, 2], [3, 0]), strict=True):
        assert len(fixture.cells) == len(fixture.indices)
        array = arguments.sympy_arg(lib, fixture)
        assert array.tolist() == expected
        reference = arguments.sympy_arg(sympy, fixture)
        assert str(array) == str(reference)
