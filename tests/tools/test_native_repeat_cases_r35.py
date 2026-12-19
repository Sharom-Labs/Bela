"""Execute first-changing and fixed-point catalog fixtures in both runtimes."""

import sys
from pathlib import Path

import pytest

sys.path[:0] = [
    str(Path(__file__).resolve().parents[2]),
    str(Path(__file__).resolve().parents[2] / "just"),
]


@pytest.mark.parametrize("index", range(8))
def test_executable_repeat_case(index):
    import sympy
    import sympy_bela

    from just._capi_native_tests.evaluation import call
    from just.native._native_cases import GROUPS

    cases = GROUPS["strategies"][24:32]
    assert len(cases) == 8
    op, args, kwargs = cases[index]
    assert op == "strategies.identity"
    assert args[0].name == "_obj_slot"
    assert args[0].args[1] == "call"
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)
