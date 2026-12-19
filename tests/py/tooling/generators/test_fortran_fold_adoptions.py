"""Reviewed Fortran replacements are literal, scoped and fail closed."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import code_printer_adoptions as adoption
import pytest
import sympy as s


@pytest.mark.parametrize(
    "key", sorted(adoption.FORTRAN_DATA["code"] | adoption.FORTRAN_LOGIC_DATA["code"])
)
def test_fortran_fold_reference_scope_and_literal_drift(key):
    sexpr, printer, settings = ast.literal_eval(key)
    assert settings == []
    expression = eval(sexpr, vars(s))
    record = (
        adoption.FORTRAN_DATA["code"].get(key)
        or adoption.FORTRAN_LOGIC_DATA["code"][key]
    )
    before, after = (
        ast.literal_eval(record["before"]),
        ast.literal_eval(record["after"]),
    )
    assert before != after
    assert adoption.expected_code(expression, printer, {}, before) == after
    with pytest.raises(ValueError, match="reference drift"):
        adoption.expected_code(expression, printer, {}, "unexpected")
    assert (
        adoption.expected_code(expression, printer, {"precision": 77}, before) == before
    )


def test_fortran_fold_provenance_and_nonadopted_integer_modulo():
    x = s.Symbol("x", integer=True)
    assert adoption.expected_code(2 * s.Mod(x, 3), "fortran-free", {}, "old") == "old"
