"""MatrixSet: native matrix-shape and entry-domain membership checks."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify
from sympy_bela.sets.sets import Set

__all__ = ["MatrixSet"]


class MatrixSet(Set):
    __slots__ = ()
    is_empty = False

    def __new__(cls, n, m, set):
        return _r._set_new("MatrixSet", [_sympify(n), _sympify(m), _sympify(set)])

    shape = property(lambda self: self.args[:2])
    set = property(lambda self: self.args[2])


_r._register_more({"MatrixSet": MatrixSet})
