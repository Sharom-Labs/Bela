"""``sympy.assumptions.ask``: ``ask`` and ``Q``.

``ask`` runs in Rust (``bela_assumptions::ask``): the known facts
about a single predicate, then the predicate's handlers, then the SAT
solver.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.utilities.exceptions import (
    SymPyDeprecationWarning,
    ignore_warnings,
    sympy_deprecation_warning,
)

from ._keys import AssumptionKeys, Q
from .assume import Predicate
from .cnf import CNF, Literal

__all__ = ["AssumptionKeys", "Q", "ask", "register_handler", "remove_handler"]


ask = _r._native_function("ask", sys.modules[__name__])


def _cnf_clauses(cnf):
    return [[(sympify(lit.lit), lit.is_Not) for lit in c] for c in cnf.clauses]


def _cnf(clauses):
    return CNF({frozenset(Literal(e, n) for e, n in c) for c in clauses})


def _extract_all_facts(assump, exprs):
    """The clauses of ``assump`` made only of unary predicates applied to
    one of ``exprs``, over the bare predicates.

    >>> from sympy_bela.sympy import Q
    >>> from sympy_bela.assumptions.cnf import CNF
    >>> from sympy_bela.assumptions.ask import _extract_all_facts
    >>> from sympy_bela.abc import x, y
    >>> _extract_all_facts(CNF.from_prop(Q.positive(x) & Q.integer(y)), (x,)).clauses
    {frozenset({Literal(Q.positive, False)})}
    """
    return _cnf(_r._extract_all_facts(_cnf_clauses(assump), list(exprs)))


def register_handler(key, handler):
    """Register a (deprecated) ``AskHandler`` class for ``key``."""
    sympy_deprecation_warning(
        """
        The AskHandler system is deprecated. The register_handler() function
        should be replaced with the multipledispatch handler of Predicate.
        """,
        deprecated_since_version="1.8",
        active_deprecations_target="deprecated-askhandler",
    )
    if isinstance(key, Predicate):
        key = key.name.name
    Qkey = getattr(Q, key, None)
    if Qkey is not None:
        Qkey.add_handler(handler)
    else:
        setattr(Q, key, Predicate(key, handlers=[handler]))


def remove_handler(key, handler):
    """Remove a (deprecated) ``AskHandler`` class from ``key``."""
    sympy_deprecation_warning(
        """
        The AskHandler system is deprecated. The remove_handler() function
        should be replaced with the multipledispatch handler of Predicate.
        """,
        deprecated_since_version="1.8",
        active_deprecations_target="deprecated-askhandler",
    )
    if isinstance(key, Predicate):
        key = key.name.name
    # Don't show the same warning again recursively
    with ignore_warnings(SymPyDeprecationWarning):
        getattr(Q, key).remove_handler(handler)


from .ask_generated import get_all_known_facts, get_known_facts_dict  # noqa: F401
