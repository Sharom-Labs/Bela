"""`AntiCommutator.eval` returns `Integer(2)*a*b` for a commutative
argument: `2*a` first, which distributes over a sum (`2*x + 2`), then
times `b` (differential fuzzer)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

importlib.import_module("sympy.physics.quantum")
importlib.import_module("sympy_bela.sympy.physics.quantum")

CASES = [
    "AntiCommutator(1 + x, Ket('phi')).doit()",
    "AntiCommutator(1 + x, Ket('phi'))",
    "AntiCommutator(Ket('phi'), 1 + x)",
    "AntiCommutator(x, Operator('A'))",
    "AntiCommutator(x + 2, Operator('A') + Operator('B'))",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    ns.update(x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
