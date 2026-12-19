"""``continued_fraction_reduce`` against SymPy, including periods with
symbolic terms (the period's value is the largest root ``solve`` finds)."""

from importlib import import_module

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "[[2*s]]",
    "[[1]]",
    "[1, 2, [3, 4]]",
    "[3, [1, 2]]",
    "continued_fraction_periodic(3, 2, 7)",
    "continued_fraction_periodic(-2, 3, 13)",
    "[[s, 2*s]]",
    "[1, [s]]",
    "[4, [1, 3, 1, 8]]",
    "[[2, 1, 3]]",
    "[1, 2, 3]",
    "[s, 2]",
]


def run(M, src):
    ns = public(import_module(f"{M.__name__}.ntheory.continued_fraction"))
    ns["s"] = M.symbols("s", integer=True, positive=True)
    try:
        return str(ns["continued_fraction_reduce"](eval(src, ns)))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_reduce_as_sympy(src, sympy_reference):
    want = sympy_reference.expected_value(("cf-reduce", src), lambda: run(sympy, src))
    assert run(sympy_bela, src) == want
