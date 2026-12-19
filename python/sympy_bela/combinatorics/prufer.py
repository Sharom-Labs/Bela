"""Prufer sequences of labelled trees (``sympy.combinatorics.prufer``).

A ``Prufer`` is a ``Basic`` over the ``Array`` of its edges or sequence;
the conversions and ranks are in Rust (``bela_combinatorics::prufer``).
"""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Tuple
from sympy_bela.core.sympify import _sympify

__all__ = ["Prufer"]


class Prufer(Basic):
    """A labelled tree, from its edges (and node count) or its Prufer
    sequence."""

    __slots__ = ("_s",)

    def __new__(cls, *args, **kw_args):
        from sympy_bela.tensor.array import Array

        arg0 = Array(args[0]) if args[0] else Tuple()
        args = (arg0,) + tuple(_sympify(arg) for arg in args[1:])
        obj = Basic.__new__(cls, *args, **kw_args)
        obj._s = _r._PruferState(list(arg0))
        return obj

    def _state(self):
        try:
            return self._s
        except AttributeError:
            self._s = _r._PruferState(list(self.args[0]))
            return self._s

    @property
    def prufer_repr(self):
        return self._state().prufer_repr()

    @property
    def tree_repr(self):
        return self._state().tree_repr()

    @property
    def nodes(self):
        return self._state().nodes

    @property
    def rank(self):
        return self._state().rank()

    @property
    def size(self):
        return self._state().size()


_r._native_install(Prufer, "Prufer")
