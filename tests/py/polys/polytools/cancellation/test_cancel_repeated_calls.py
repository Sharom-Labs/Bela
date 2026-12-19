"""Repeated cancel calls (commutative and noncommutative) give SymPy's answers."""

import sympy
import sympy_bela.sympy as sympy_bela


def _run(m):
    x, y = m.symbols("x y")
    A, B = m.symbols("A B", commutative=False)
    exprs = [(x**2 - y**2) / (x - y), (x * A + x * B) / x, A * x / (x * y + x) + B]
    out = []
    for _ in range(2):
        for e in exprs:
            out.append(m.srepr(m.cancel(e)))
    return out


def test_repeated_cancel_matches_sympy():
    assert _run(sympy_bela) == _run(sympy)
