"""Mul.flatten combines adjacent noncommutative powers of one base with
`b1**new_exp`; when a quantum Pow postprocessor makes that None (a tensor
product of states squared), SymPy reads its `is_commutative` and raises
AttributeError, as in `qapply` of a commutator power (differential
fuzzer)."""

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

CASES = [
    "qapply((Commutator(TensorProduct(Operator('B'), Rational(1, 3)), HermitianOperator('H')*Ket('psi')))**3)",
    "qapply((Commutator(TensorProduct(Operator('B'), 2), Ket('psi')))**2)",
    "TensorProduct(Ket('a'), Ket('b'))*TensorProduct(Ket('a'), Ket('b'))",
    "Operator('A')*TensorProduct(Ket('a'), Ket('b'))*TensorProduct(Ket('a'), Ket('b'))",
    "TensorProduct(Operator('A'), Operator('B'))*TensorProduct(Operator('A'), Operator('B'))",
    "x**Ket('a')*x**Ket('a')",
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
