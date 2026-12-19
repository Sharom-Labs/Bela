"""``sympy.assumptions.satask``: ``ask`` by satisfiability over the known
facts and the class facts of the expressions involved, in Rust
(``bela_assumptions::satask``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import oo, sympify  # noqa: F401 - native default binding
from sympy_bela.core.kind import NumberKind, UndefinedKind  # noqa: F401
from sympy_bela.logic.inference import satisfiable  # noqa: F401
from sympy_bela.matrices.kind import MatrixKind  # noqa: F401

from .ask_generated import (  # noqa: F401
    get_all_known_matrix_facts,
    get_all_known_number_facts,
)
from .cnf import CNF, EncodedCNF  # noqa: F401

__all__ = [
    "extract_predargs",
    "get_all_relevant_facts",
    "get_relevant_clsfacts",
    "satask",
]


satask = _r._native_function("satask", sys.modules[__name__])
get_all_relevant_facts = _r._native_function(
    "get_all_relevant_facts", sys.modules[__name__]
)


def _clauses(cnf):
    if cnf is None:
        return []
    return [[(sympify(lit.lit), lit.is_Not) for lit in c] for c in cnf.clauses]


def extract_predargs(proposition, assumptions=None, context=None):
    """The arguments of the predicates of the CNF ``proposition``, and of
    the predicates of ``assumptions`` and ``context`` that share symbols
    with them.

    >>> from sympy_bela.sympy import Q, Abs
    >>> from sympy_bela.assumptions.cnf import CNF
    >>> from sympy_bela.assumptions.satask import extract_predargs
    >>> from sympy_bela.abc import x, y
    >>> props = CNF.from_prop(Q.zero(Abs(x*y)))
    >>> assump = CNF.from_prop(Q.zero(x) & Q.zero(y))
    >>> sorted(extract_predargs(props, assump), key=str)
    [x, x*y, y, Abs(x*y)]
    """
    return set(
        _r._extract_predargs(
            _clauses(proposition), _clauses(assumptions), _clauses(context)
        )
    )


# Shared-table operations (scaffolded by just/native/new_op.py).
get_relevant_clsfacts = _r._native_function(
    "get_relevant_clsfacts", sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
check_satisfiability = _r._native_function(
    "check_satisfiability", sys.modules[__name__]
)
