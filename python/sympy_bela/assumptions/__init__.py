"""``sympy.assumptions``: the new-style assumptions, ``Q``, ``ask`` and
``refine``.

The predicates and the inference are in Rust
(``bela_assumptions``); this package holds the Python classes of
the predicates and SymPy's module layout.
"""

import sys

import sympy_bela._sympy_bela as _r

from .ask import Q, ask, register_handler, remove_handler
from .assume import (
    AppliedPredicate,
    AssumptionsContext,
    Predicate,
    UndefinedPredicate,
    assuming,
    global_assumptions,
)
from .refine import refine
from .relation import AppliedBinaryRelation, BinaryRelation


def _register_classes():
    """Tell Rust the Python classes of the predicate expressions."""
    from . import predicates
    from .predicates import calculus, common, matrices, ntheory, order, sets
    from .relation import equality

    classes = {
        "UndefinedPredicate": UndefinedPredicate,
        "AppliedPredicate": AppliedPredicate,
        "AppliedBinaryRelation": AppliedBinaryRelation,
    }
    for mod in (calculus, common, matrices, ntheory, order, sets, equality):
        for name in mod.__all__:
            cls = getattr(mod, name)
            if _r._predicate_name_of_class(name) is not None:
                classes[name] = cls
    del predicates
    _r._register_more(classes)


_register_classes()

ask_justified = _r._native_function("assumptions.ask_justified", sys.modules[__name__])

__all__ = [
    "AppliedBinaryRelation",
    "AppliedPredicate",
    "AssumptionsContext",
    "BinaryRelation",
    "Predicate",
    "Q",
    "ask",
    "ask_justified",
    "assuming",
    "global_assumptions",
    "refine",
    "register_handler",
    "remove_handler",
]
