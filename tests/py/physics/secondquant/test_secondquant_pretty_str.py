"""SymPy's pretty printer has no method for the second-quantization
classes, so it draws `str(expr)` with their own `__str__` (`f+(b)`,
`:...:`); `Commutator` is a Function (differential fuzzer)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

EXPRS = [
    "Fd(b)",
    "F(b)",
    "Bd(i)",
    "B(p)",
    "Fd(b)*F(i)",
    "NO(Fd(b)*F(i))",
    "2*Fd(b)*F(p)/3",
    "Fd(b) + F(p)",
    "Commutator(Fd(b), F(i))",
    "Commutator(Fd(b), F(p)) + x",
    "AntiSymmetricTensor('v', (a, b), (i, j))",
    "FKet([a, i])",
    "BKet([1, 2])",
    "Dagger(B(p))**2",
    "x**2*Fd(b)/(1 + x)",
    "KroneckerDelta(i, j)*Fd(i)",
]
CASES = [
    f"{f}({e})" for e in EXPRS for f in ("pretty", "upretty", "str", "latex", "srepr")
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.secondquant")))
    ns.update(
        x=M.Symbol("x"),
        a=M.Symbol("a", above_fermi=True),
        b=M.Symbol("b", above_fermi=True),
        i=M.Symbol("i", below_fermi=True),
        j=M.Symbol("j", below_fermi=True),
        p=M.Symbol("p"),
        upretty=lambda e: M.pretty(e, use_unicode=True),
        pretty=lambda e: M.pretty(e, use_unicode=False),
    )
    try:
        return eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
