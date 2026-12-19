"""SymPy's ``sympy.codegen.abstract_nodes``: containers for Python objects
that are valid printing targets (``List``)."""

import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.core.containers import Tuple


class List(Tuple):
    """Represents a (frozen) (Python) list (for code printing purposes)."""

    __slots__ = ()
    __new__ = _cg.codegen_new

    def __eq__(self, other):
        if isinstance(other, list):
            return self == List(*other)
        else:
            return self.args == other

    def __hash__(self):
        return super().__hash__()


_cg.register_classes("abstract_nodes", {"List": List})
