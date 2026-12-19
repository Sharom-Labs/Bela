"""A ``LatticeOp`` subclass without ``__slots__`` may set ``_argset`` on
the instance, as SymPy's ``LatticeOp.__new__`` does (PyTorch's own
``MinMaxBase`` does ``obj._argset = args``); SymPy's lattices still compute
it."""

import sympy
import sympy_bela.sympy as sympy_bela


def _report(m):
    x, y, z = m.symbols("x y z")

    class Lattice(m.Expr, m.core.operations.LatticeOp):
        identity = m.S.Zero
        zero = m.S.Infinity

        def __new__(cls, *args):
            args = frozenset(m.sympify(a) for a in args)
            obj = m.Expr.__new__(cls, *m.ordered(args))
            obj._argset = args
            obj.note = "kept"
            return obj

    e = Lattice(x, y)
    return [
        sorted(map(str, e._argset)),
        e._argset == frozenset([x, y]),
        str(e.args),
        e.note,
        sorted(map(str, m.Max(x, y, z)._argset)),
        sorted(map(str, m.Min(x, y)._argset)),
        sorted(map(str, m.Or(x < 1, y < 2)._argset)),
        sorted(map(str, Lattice.make_args(e))),
    ]


def test_instance_argset_as_sympy():
    assert _report(sympy_bela) == _report(sympy)
