"""Frozen cast corrections are reference-only, source-pinned and fail closed."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import ast

import code_printer_adoptions as adoption
import pytest
import sympy


@pytest.mark.parametrize(
    "section,key",
    [
        (section, key)
        for section in ["code", "rust"]
        for key in adoption.RUST_CAST_DATA[section]
    ],
)
def test_literal_reference_replacement_and_drift_rejection(section, key):
    record = adoption.RUST_CAST_DATA[section][key]
    before, after = [ast.literal_eval(record[name]) for name in ["before", "after"]]
    assert before != after
    assert adoption._rust_cast_replace(section, key, before) == after
    with pytest.raises(ValueError, match="reference drift"):
        adoption._rust_cast_replace(section, key, "unreviewed output")


def test_unknown_input_stays_unchanged():
    x = sympy.Symbol("x")
    assert adoption.expected_code(x, "c89", {}, "x") == "x"
    assert (
        adoption._rust_cast_replace("code", "unreviewed expression", "untouched")
        == "untouched"
    )
    for case in ["not a reviewed case", "not a reviewed cast case"]:
        assert adoption.expected_rust(case, "untouched") == "untouched"
