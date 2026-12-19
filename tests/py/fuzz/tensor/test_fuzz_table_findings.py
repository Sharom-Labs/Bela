"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from _native_case_types import ST
from stored_compare import assert_same_as_sympy, tagged

from just.capi.gen_capi_native_tests import call

CASES = [
    # bsgs_direct_product's gens[0] of a rank 0 tableau is an IndexError.
    ("tensorsymmetry", [[10], [0]], {}),
    ("tensorsymmetry", [[1], [1, 1], [-1]], {}),
    ("bsgs_direct_product", [[], [], [], []], {}),
    ("perm_af_direct_product", [[], [[0, 1]]], {}),
    # PermuteDims checks its permutation first (was a panic printing it).
    (
        "permutedims",
        [
            ST("tensor.array.expressions.array_expressions.ArraySymbol", "X", (2, 1)),
            [10, 0],
        ],
        {},
    ),
]


@pytest.mark.parametrize("op,args,kwargs", CASES)
def test_fuzz_table_finding(op, args, kwargs, stored_sympy_reference):
    assert_same_as_sympy(
        stored_sympy_reference,
        "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py",
        {"op": op, "args": tagged(args), "kwargs": tagged(kwargs)},
        lambda lib: call(lib, op, args, kwargs),
    )


@pytest.mark.parametrize("comm", ["None", "0", "1"])
def test_pass6_tensorhead_comm_srepr(comm, stored_sympy_reference):
    # sympify(None) is None: srepr shows `None`, not Symbol('None').
    def run(lib):
        t = __import__(f"{lib.__name__}.tensor.tensor", fromlist=["x"])
        L = t.TensorIndexType("L")
        return lib.srepr(t.TensorHead("A", [L], comm=eval(comm)))

    assert_same_as_sympy(
        stored_sympy_reference,
        "srepr(TensorHead('A', [TensorIndexType('L')], comm=eval(comm)))",
        {"comm": comm},
        run,
    )
