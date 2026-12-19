"""``sympy.logic.inference``: inference in propositional logic.

``satisfiable`` is the shared native operation (``crates/bela-native``,
``ops::logic_sat``): SymPy's ``dpll2`` solver (or ``dpll``) with SymPy's
models in SymPy's hash order. SymPy's optional ``pycosat``, ``minisat22``
(``pysat``) and ``z3`` back ends fall back to ``dpll2``, as SymPy does when
the module is not installed.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import ordered

literal_symbol = _r._native_function("literal_symbol", sys.modules[__name__])


satisfiable = _r._native_function("satisfiable", sys.modules[__name__])


valid = _r._native_function("valid", sys.modules[__name__])


pl_true = _r._native_function("pl_true", sys.modules[__name__])


entails = _r._native_function("entails", sys.modules[__name__])


class KB:
    """Base class for all knowledge bases."""

    def __init__(self, sentence=None):
        self.clauses_ = set()
        if sentence:
            self.tell(sentence)

    # `tell`, `ask` and `retract` are table operations (`ops::logic_kb`),
    # abstract here.

    @property
    def clauses(self):
        return list(ordered(self.clauses_))


class PropKB(KB):
    """A knowledge base for propositional logic.

    >>> from sympy_bela.logic.inference import PropKB
    >>> from sympy_bela.abc import x, y
    >>> l = PropKB()
    >>> l.tell(x | y)
    >>> l.tell(y)
    >>> l.clauses
    [y, x | y]
    """

    # `tell`, `ask` and `retract` are table operations (`ops::logic_kb`)
    # updating `clauses_` in place.


_r._native_install(KB, "KB")
_r._native_install(PropKB, "PropKB")


__all__ = [
    "KB",
    "PropKB",
    "entails",
    "literal_symbol",
    "pl_true",
    "satisfiable",
    "valid",
]
