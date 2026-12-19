"""`Mul(..., evaluate=False)` runs the quantum constructor postprocessors
too (`AssocOp.__new__` calls `_exec_constructor_postprocessors` on the
unevaluated product): a bra times a ket is an inner product, tensor
products of states multiply factor by factor, and a ket squared raises."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

importlib.import_module("sympy.physics.quantum")
importlib.import_module("sympy_bela.sympy.physics.quantum")

CASES = [
    "Mul(Bra('a'), Ket('b'), evaluate=False)",
    "Mul(Ket('a'), Bra('b'), evaluate=False)",
    "Mul(Operator('A'), Ket('b'), evaluate=False)",
    "Mul(2, Bra('a'), Ket('b'), evaluate=False)",
    "Mul(TensorProduct(Ket('a'), Ket('b')), TensorProduct(Bra('a'), Bra('b')), evaluate=False)",
    "Mul(TensorProduct(Bra('a'), Bra('b')), TensorProduct(Ket('a'), Ket('b')), evaluate=False)",
    "Mul(TensorProduct(Ket('a'), Ket('b')), TensorProduct(Ket('a'), Ket('b')), evaluate=False)",
    "Mul(IdentityOperator(), Ket('b'), evaluate=False)",
    "Mul(x, Ket('b'), evaluate=False)",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    ns.update(x=M.Symbol("x"))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected


def test_global_evaluate_false():
    def go(M):
        q = importlib.import_module(M.__name__ + ".physics.quantum")
        with M.evaluate(False):
            return M.srepr(q.Bra("a") * q.Ket("b"))

    assert go(sympy_bela) == go(sympy)
