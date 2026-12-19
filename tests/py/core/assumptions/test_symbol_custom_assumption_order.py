"""Basic.compare of symbols counts and sorts the assumptions beyond SymPy's
facts (`above_fermi`) among the facts of `_hashable_content`, which orders
the args of Add and Mul and so which delta `evaluate_deltas` takes first
(differential fuzzer)."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "(p*b).args",
    "(p + b).args",
    "(p*Symbol('b', positive=True)).args",
    "p.compare(b)",
    "b.compare(p)",
    "b.compare(Symbol('b', zzz=True))",
    "Symbol('b', zzz=True).compare(Symbol('b', aaa=True))",
    "(Symbol('b', zzz=True)*Symbol('b', aaa=True)).args",
    "(Symbol('c', aaa=True)*Symbol('b', positive=True)).args",
    "(Symbol('c', aaa=True)*Symbol('b', positive=True, aaa=True)).args",
    "(KroneckerDelta(p, q)*KroneckerDelta(b, q)).args",
    "(KroneckerDelta(p, q)*KroneckerDelta(b, q)*KroneckerDelta(i, q)).args",
    "evaluate_deltas(KroneckerDelta(p, q)*KroneckerDelta(b, q)*KroneckerDelta(a, q))",
    "evaluate_deltas(wicks(KroneckerDelta(b, q)*F(p)*Fd(q)))",
    "sorted([b, p, q, i, a], key=default_sort_key)",
]


def run(M, src):
    ns = public(M)
    ns.update(public(importlib.import_module(M.__name__ + ".physics.secondquant")))
    ns.update(
        p=M.Symbol("p"),
        q=M.Symbol("q"),
        a=M.Symbol("a", above_fermi=True),
        b=M.Symbol("b", above_fermi=True),
        i=M.Symbol("i", below_fermi=True),
    )
    try:
        v = eval(src, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"
    if isinstance(v, int):
        return repr(v)
    import re

    return re.sub(r"dummy_index=-?\d+", "", M.srepr(v))


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
