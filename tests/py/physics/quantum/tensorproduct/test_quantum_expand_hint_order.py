"""`expand(commutator=True, tensorproduct=True)` applies each hint once in
SymPy's order (by name, `mul` right after `multinomial`), so `mul` expands
a product inside a tensor product before `tensorproduct` distributes it;
`qapply` expands that way first (differential fuzzer)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

# Both libraries load physics.quantum with this file, which renames
# `adjoint` (the conftest keeps the name per file).
importlib.import_module("sympy.physics.quantum")
importlib.import_module("sympy_bela.sympy.physics.quantum")

A, B, C, H = "Operator('A')", "Operator('B')", "Operator('C')", "HermitianOperator('H')"
TP1 = f"TensorProduct({A}*({A} + {B}), 1)"
TP2 = f"TensorProduct({A}*({A} + {B}), {C})"
CASES = [
    f"{TP1}.expand(tensorproduct=True)",
    f"{TP1}.expand(commutator=True, tensorproduct=True)",
    f"{TP1}.expand()",
    f"{TP2}.expand(tensorproduct=True)",
    f"{TP2}.expand(tensorproduct=True, mul=False)",
    f"{TP2}.expand(tensorproduct=True, deep=False)",
    f"TensorProduct(({A} + {B})**2, {C}).expand(tensorproduct=True)",
    f"TensorProduct(x*(x + 1)*{A}, {C}).expand(tensorproduct=True)",
    f"TensorProduct(exp(x + y)*{A}, {C}).expand(tensorproduct=True)",
    f"TensorProduct(log(x*y)*{A}, {C}).expand(tensorproduct=True, force=True)",
    f"TensorProduct(sin(x + y)*{A}, {C}).expand(tensorproduct=True, trig=True)",
    f"TensorProduct(re(x + I*y)*{A}, {C}).expand(tensorproduct=True, complex=True)",
    f"Commutator({A}*({A} + {B}), {C}).expand(commutator=True)",
    f"Commutator({A} + {B}, {C}*({A} + x)).expand(commutator=True, tensorproduct=True)",
    f"qapply({TP2})",
    f"qapply(x*{TP1})",
    f"qapply(TensorProduct({H}*AntiCommutator({H}, {B}), x).doit())",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    ns.update(x=M.Symbol("x", positive=True), y=M.Symbol("y", positive=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
