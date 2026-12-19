"""The C test generator's matrix fixture values."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import pytest
import sympy

import just.capi.gen_capi_native_tests as cases


@pytest.mark.parametrize(
    "source", ["[[1, 2], [3, 4]]", "[[IndexedBase('a')[0], 1]]", "[]"]
)
def test_list_matrix_fixture_emits_tuple_rows(source):
    fixture = cases.M(source)
    emitted = cases.c_value(fixture)
    assert emitted.startswith('M("(')
    rows = ast.literal_eval(emitted[2:-1])
    assert sympy.Matrix(sympy.sympify(rows)) == cases.sympy_arg(sympy, fixture)


def test_explicit_empty_matrix_dimensions_are_not_reencoded():
    fixture = cases.M("zeros(0, 3)")
    assert cases.c_value(fixture) == 'M("zeros(0, 3)")'
