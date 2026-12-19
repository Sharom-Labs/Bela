"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "just"))


import pytest
import sympy
import sympy_bela.sympy as sympy_bela

from just.capi.gen_capi_native_tests import call

CASES = [
    # `if not a or not b: return []` comes first.
    ("covering_product", [0, [1]], {}),
    ("intersecting_product", [[1], 0], {}),
    # A list times a negative count is empty.
    ("linrec_coeffs", [[3], -1], {}),
    ("linrec_coeffs", [[1, 2], -3], {}),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs):
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding_through_c(op, args, kwargs):
    from just.native import native_parity

    outcomes = native_parity.case_outcomes(op, args, kwargs)
    if outcomes is not None:
        py, c = outcomes
        assert py == c
