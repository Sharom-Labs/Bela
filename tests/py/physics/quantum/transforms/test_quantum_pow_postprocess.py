"""The quantum Pow postprocessors run on any power with a state or tensor
product argument, evaluated or not: a bra or ket base raises, a tensor
product of operators to a positive integer power multiplies out, and
otherwise SymPy's postprocessor returns None, so `Pow(...)` is None and an
operation using it fails (differential fuzzer)."""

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

A, B, H = "Operator('A')", "Operator('B')", "HermitianOperator('H')"
TP = f"TensorProduct({A}, {B})"
CASES = [
    f"{TP}**-1",
    f"{TP}**2",
    f"{TP}**x",
    f"{TP}**S.Half",
    f"{TP}**0",
    f"{TP}**1",
    f"x**{TP}",
    f"2**{TP}",
    f"Pow({TP}, -1, evaluate=False)",
    f"Pow({TP}, 2, evaluate=False)",
    f"(2*{TP})**-1",
    "TensorProduct(Ket('a'), Ket('b'))**2",
    f"TensorProduct(Ket('a'), {B})**2",
    "Ket('a')**2",
    "Ket('a')**-1",
    "Bra('a')**2",
    "x**Ket('a')",
    "Pow(Ket('a'), 2, evaluate=False)",
    "Pow(x, Ket('a'), evaluate=False)",
    f"latex(TensorProduct(Commutator({B}, {A}), {A})**-1)",
    "expand(TensorProduct(Dagger(Bra('psi')), AntiCommutator(Ket('phi'), x))**2)",
    f"represent(TensorProduct({H}, Ket('psi'))**-1)",
    f"(Dagger({TP})**2).expand(commutator=True)",
    f"{TP}*{TP}",
    # The kinds the tensor-product postprocessor checks: Mul's dispatcher
    # reduces the set of kinds, and Dagger has its argument's kind.
    f"str(({A}*{B}).kind)",
    f"str((2*{A}*{B}).kind)",
    f"str(({A}*Ket('k')).kind)",
    f"str((Bra('b')*{A}).kind)",
    f"str(Dagger({A}).kind)",
    f"str(TensorProduct(Dagger({A}), Dagger({B})).kind)",
    f"str(TensorProduct({A}*{B}, {B}).kind)",
    f"TensorProduct({A}*{B}, {B})**2",
    f"Dagger({TP})**2",
    # `represent` returns what is not a SymPy object (such a None power) as
    # it is.
    "represent(None)",
    "type(represent(5)).__name__",
    "represent(S(5))",
    "represent(Matrix([[1, 2]]))",
    # (Anti)Commutator.eval returns 0 for a falsy argument as given.
    f"Commutator(Ket('psi'), TensorProduct(Ket('phi'), {H})**3)",
    f"Commutator({B}, TensorProduct(UnitaryOperator('U'), {H})**-1)",
    f"Commutator({A}, None)",
    f"AntiCommutator(None, {A})",
    f"Commutator({A}, 0)",
    f"AntiCommutator(S.Zero, {A})",
    f"Commutator(Eq(x, 1), {A})",
    f"AntiCommutator({A}, Eq(x, 1))",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.quantum")))
    ns.update(x=M.Symbol("x"))
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    return v if isinstance(v, str) else M.srepr(v)


# SymPy makes None of a power of a tensor product that no rule expands, and
# fails on it or drops terms. Here it stays a power.
KEPT_POWERS = {
    "TensorProduct(Operator('A'), Operator('B'))**-1": "AxB**(-1)",
    "TensorProduct(Operator('A'), Operator('B'))**x": "AxB**x",
    "TensorProduct(Operator('A'), Operator('B'))**S.Half": "sqrt(AxB)",
    "x**TensorProduct(Operator('A'), Operator('B'))": "x**AxB",
    "2**TensorProduct(Operator('A'), Operator('B'))": "2**AxB",
    "Pow(TensorProduct(Operator('A'), Operator('B')), -1, evaluate=False)": "AxB**(-1)",
    "(2*TensorProduct(Operator('A'), Operator('B')))**-1": "AxB**(-1)/2",
    "TensorProduct(Ket('a'), Ket('b'))**2": "|a>x|b>**2",
    "TensorProduct(Ket('a'), Operator('B'))**2": "|a>xB**2",
    "latex(TensorProduct(Commutator(Operator('B'), Operator('A')), Operator('A'))**-1)": "- \\left({\\left[A,B\\right]}\\otimes {A}\\right)^{-1}",
    "expand(TensorProduct(Dagger(Bra('psi')), AntiCommutator(Ket('phi'), x))**2)": "4*x**2*|psi>x|phi>**2",
    "represent(TensorProduct(HermitianOperator('H'), Ket('psi'))**-1)": "ERR NotImplementedError",
    "Commutator(Ket('psi'), TensorProduct(Ket('phi'), HermitianOperator('H'))**3)": "-[|phi>xH**3,|psi>]",
    "Commutator(Operator('B'), TensorProduct(UnitaryOperator('U'), HermitianOperator('H'))**-1)": "-[UxH**(-1),B]",
}


@pytest.mark.parametrize("src", [src for src in CASES if src not in KEPT_POWERS])
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("src", KEPT_POWERS)
def test_a_power_of_a_tensor_product_stays(src):
    namespace = {}
    exec("from sympy_bela.sympy import *", namespace)  # noqa: S102
    exec("from sympy_bela.sympy.physics.quantum import *", namespace)  # noqa: S102
    namespace["x"] = sympy_bela.Symbol("x")
    try:
        outcome = str(eval(src, namespace))
    except NotImplementedError:
        outcome = "ERR NotImplementedError"
    assert outcome == KEPT_POWERS[src]
