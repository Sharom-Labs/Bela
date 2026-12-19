"""secondquant's `Commutator.eval` starts with `if not (a and b): return
S.Zero` on the sympified arguments: a None (which sympify keeps) or a zero
gives 0, and an unevaluated relational's truth value raises, which the cached
`Function.__new__` turns into an AttributeError."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from reference_outcome import expected_outcome

CASES = [
    "sq.Commutator(sq.F(a), None)",
    "sq.Commutator(None, sq.F(a))",
    "sq.Commutator(sq.F(a), 0)",
    "sq.Commutator(Eq(x, 1), None)",
    "sq.Commutator(None, Eq(x, 1))",
    "sq.Commutator(Eq(x, 1), sq.F(a))",
    "sq.Commutator(sq.F(a), Eq(x, 1))",
    "sq.Commutator(0, Eq(x, 1))",
    "sq.Commutator(Eq(x, 1), 0)",
    "sq.Commutator(false, Eq(x, 1))",
    "sq.Commutator.eval(Eq(x, 1), sq.F(a))",
    "sq.Commutator(sq.F(a), Lt(x, 1))",
    "sq.Commutator(sq.B(a), sq.Bd(b))",
]


def run(M, src):
    ns = public(M)
    ns.update(sq=importlib.import_module(M.__name__ + ".physics.secondquant"))
    ns.update({s: M.Symbol(s) for s in "xab"})
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src, sympy_reference):
    expected = expected_outcome(sympy_reference, src, lambda: run(sympy, src))
    assert run(sympy_bela, src) == expected
