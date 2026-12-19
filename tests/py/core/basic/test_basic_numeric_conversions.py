"""Only ``Expr`` converts to ``float``, ``complex`` and ``int``: in SymPy a
Boolean, a relational, a set or a ``Tuple`` has no ``__float__``, so
``isinstance(sympy.false, typing.SupportsFloat)`` is False (PyTorch's value
range analysis relies on it)."""

import typing

import sympy
import sympy_bela.sympy as sympy_bela

METHODS = ("__float__", "__complex__", "__int__")


def _objects(m):
    x = m.Symbol("x")
    return [
        m.true,
        m.false,
        x < 1,
        m.Eq(x, 2),
        m.And(x < 1, x > 0),
        m.FiniteSet(1, 2),
        m.Interval(0, 1),
        m.Tuple(1, 2),
        m.Integer(3),
        m.Rational(1, 2),
        m.Float(2.5),
        m.pi,
        x,
        m.sqrt(2),
    ]


def _report(m):
    out = []
    for o in _objects(m):
        row = [type(o).__name__, [n for n in METHODS if hasattr(o, n)]]
        row.append(isinstance(o, typing.SupportsFloat))
        for conv in (float, complex, int):
            try:
                row.append(repr(conv(o)))
            except TypeError:
                row.append("TypeError")
        out.append(row)
    return out


def test_numeric_conversions_as_sympy():
    got = _report(sympy_bela)
    assert got == _report(sympy)
    assert not isinstance(sympy_bela.false, typing.SupportsFloat)
