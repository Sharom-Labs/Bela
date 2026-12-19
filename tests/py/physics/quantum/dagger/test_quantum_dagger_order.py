"""Basic.compare sorts `Dagger(A)` by its class name `Dagger` (SymPy
renames `adjoint` once `sympy.physics.quantum.dagger` is loaded), which
orders the arguments of commutators and anticommutators (differential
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

DB, H = "Dagger(Operator('B'))", "HermitianOperator('H')"
CASES = [
    f"{DB}.compare({H})",
    f"{H}.compare({DB})",
    f"{DB}.compare(Operator('H'))",
    f"{DB}.compare(UnitaryOperator('H'))",
    f"{DB}.compare(Ket('H'))",
    f"{DB}.compare(x)",
    f"{DB}.compare(Operator('C'))",
    f"{DB}.compare(Derivative(f(x), x))",
    "adjoint(x).compare(Operator('H'))",
    f"AntiCommutator({DB}, {H})",
    f"AntiCommutator({H}, {DB})",
    f"Commutator({H}, {DB})",
    f"Dagger(AntiCommutator(Operator('B'), {H}))",
    f"expand(Dagger(Dagger(x) + AntiCommutator(Operator('B'), {H})))",
    f"(Operator('Z')*{DB}*{H}).args",
    f"({DB} + {H} + Operator('C')).args",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    ns.update(x=M.Symbol("x"), f=M.Function("f"))
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return repr(v) if isinstance(v, int) else M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
