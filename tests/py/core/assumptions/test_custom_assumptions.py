"""Symbols with assumptions outside SymPy's fact vocabulary (kept as given
and part of the identity), and KroneckerDelta's second-quantization
properties built on them, against SymPy."""

import pickle

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "srepr(Symbol('t', Dummy=True))",
    "Symbol('t', Dummy=True).assumptions0",
    "Symbol('t', Dummy=True)._assumptions_orig",
    "Symbol('t', Dummy=True) == Symbol('t')",
    "Symbol('t', Dummy=True) == Symbol('t', Dummy=True)",
    "Symbol('t', Dummy=None) == Symbol('t')",
    "Symbol('t', foo=1).assumptions0",
    "Symbol('a', positive=True, foo=False).assumptions0",
    "Symbol('a', positive=True, foo=False).is_positive",
    "type(i).__name__",
    "i.assumptions0",
    "i == j",
    "pickle.loads(pickle.dumps(Symbol('t', Dummy=True))) == Symbol('t', Dummy=True)",
    "D(a, i)",
]


def run(M, c):
    ns = public(M)
    ns["pickle"] = pickle
    ns["D"] = M.KroneckerDelta
    for names, kw in (
        ("i j v w", {"below_fermi": True}),
        ("a b t u", {"above_fermi": True}),
        ("p q r s", {}),
    ):
        for n, s in zip(
            names.split(), M.symbols(names, cls=M.Dummy, **kw), strict=True
        ):
            ns[n] = s
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, M.Basic):
        return M.srepr(v).split("dummy_index")[0]
    return repr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
