"""Table-fuzzer findings (docs/notes/fuzz-table-2026-11-17.md): bela gives
SymPy's result or raises its exception, through the catalog runner."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import pytest
from _native_case_types import E
from stored_compare import assert_same_as_sympy, tagged

from just.capi.gen_capi_native_tests import call


@pytest.mark.parametrize("src", ["x ** (-oo) + sin(x)", "x ** oo", "x ** nan"])
def test_pass7_glsl_pow_of_an_infinite_exponent(src, stored_sympy_reference):
    # `self._print(float(expr.exp))`: `float(oo)` is `inf`.
    assert_same_as_sympy(
        stored_sympy_reference,
        "call(lib, op, args, kwargs) of just/capi/gen_capi_native_tests.py",
        {"op": "glsl_code", "args": tagged([E(src)]), "kwargs": {}},
        lambda lib: call(lib, "glsl_code", [E(src)], {}),
    )
