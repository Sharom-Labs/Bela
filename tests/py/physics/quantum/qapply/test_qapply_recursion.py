"""`qapply` that never terminates (a bra times the inverse of an outer
product keeps expanding) raises RecursionError as SymPy's Python recursion
does, instead of overflowing the native stack; and `qapply` sympifies its
argument strictly (a None power is a SympifyError) (differential fuzzer)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

importlib.import_module("sympy.physics.quantum")
importlib.import_module("sympy_bela.sympy.physics.quantum")

CASES = [
    "qapply(Commutator(Bra('phi'), OuterProduct(Ket('psi'), Bra('phi'))**-1).doit())",
    "qapply(TensorProduct(Ket('phi'), Ket('psi'))**-1)",
    "qapply(None)",
    "qapply(2)",
    "qapply('x')",
    "qapply([Ket('a')])",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
