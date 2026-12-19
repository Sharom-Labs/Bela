"""Rule-result observations execute the same compositional fixture in both runtimes."""

import sys
from pathlib import Path

import pytest

sys.path[:0] = [
    str(Path(__file__).resolve().parents[2]),
    str(Path(__file__).resolve().parents[2] / "just"),
]


@pytest.mark.parametrize("index", range(11))
def test_executable_rule_case(index):
    import sympy
    import sympy_bela

    from just._capi_native_tests.evaluation import call
    from just.native._native_cases import GROUPS

    cases = GROUPS["strategies"][13:24]
    assert len(cases) == 11
    op, args, kwargs = cases[index]
    assert op == "strategies.identity"
    assert args[0].name == "_obj_slot"
    assert args[0].args[1] == "call"
    assert call(sympy_bela, op, args, kwargs) == call(sympy, op, args, kwargs)
