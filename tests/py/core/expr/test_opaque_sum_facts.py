"""A sum with an `Expr` subclass of unknown commutativity, built by
subtraction, has no deducible facts (SymPy: `-Foo(x)` from `__neg__` has
commutativity None)."""

import sympy
import sympy_bela.sympy as sympy_bela


def _facts(m):
    class Foo(m.Expr):
        pass

    x = m.Symbol("x")
    e = 1 - Foo(x)
    return [
        e.is_zero,
        e.is_extended_real,
        e.is_complex,
        e.is_commutative,
        (Foo(x) + x).is_zero,
        (2 * Foo(x)).is_zero,
    ]


def test_facts_as_sympy():
    assert _facts(sympy_bela) == _facts(sympy)
