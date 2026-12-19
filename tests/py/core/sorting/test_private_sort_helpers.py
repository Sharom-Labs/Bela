"""SymPy's private argument sorters, which libraries import
(``sympy.core.add._addsort``, ``sympy.core.mul._mulsort``,
``sympy.core.basic._args_sortkey``; PyTorch's ``ShapeEnv`` uses them):
in-place sorts by ``Basic.compare``, as SymPy's."""

import importlib

import sympy
import sympy_bela.sympy as sympy_bela


def _sorted(m):
    add = importlib.import_module(m.__name__ + ".core.add")
    mul = importlib.import_module(m.__name__ + ".core.mul")
    basic = importlib.import_module(m.__name__ + ".core.basic")
    x, y, z = m.symbols("x y z")
    items = [y, m.Integer(3), x**2, z * x, x, m.sin(x), m.Rational(1, 2), m.pi, y + 1]
    out = []
    for sort in (add._addsort, mul._mulsort):
        args = list(items)
        assert sort(args) is None  # in place
        out.append([str(a) for a in args])
    out.append([str(a) for a in sorted(items, key=basic._args_sortkey)])
    return out


def test_private_sorters_as_sympy():
    assert _sorted(sympy_bela) == _sorted(sympy)
