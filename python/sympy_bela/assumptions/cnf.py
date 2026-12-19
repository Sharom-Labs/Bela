"""``sympy.assumptions.cnf``: the low-level CNF classes used by the
assumptions system and the SAT solvers.

``to_NNF`` and the clauses of ``CNF.to_CNF`` are computed in Rust
(``bela_logic::cnf``); the classes here hold them. Before that,
relationals become the binary predicates (``Eq(x, y)`` is ``Q.eq(x, y)``)
and predicates stay atomic (#27492); their definitions are supplied by the
Rust known-fact theory. Explicit ``to_NNF(..., composite_map)`` remains available.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela import _runtime
from sympy_bela.core import S as S  # noqa: PLC0414
from sympy_bela.core import ordered as ordered  # noqa: PLC0414
from sympy_bela.core import sympify as sympify  # noqa: PLC0414
from sympy_bela.core._boolalg import And as And  # noqa: PLC0414
from sympy_bela.core._boolalg import Not as Not  # noqa: PLC0414
from sympy_bela.core._boolalg import Or as Or  # noqa: PLC0414

_sv1_compose = _r._native_function("slim_sv1_cnf_compose")


class Literal:
    """The smallest element of a CNF object: ``lit`` or its negation."""

    arg = property(lambda self: _runtime.obj_property(self, _LITERAL, "arg"))


_LITERAL = "sympy.assumptions.cnf.Literal"
_r._native_install(Literal, "Literal")


class OR:
    """Low-level native OR expression."""

    args = property(
        lambda self: _runtime.obj_property(self, "sympy.assumptions.cnf.OR", "args")
    )


class AND:
    """Low-level native AND expression."""

    args = property(
        lambda self: _runtime.obj_property(self, "sympy.assumptions.cnf.AND", "args")
    )


class CNF:
    """A CNF: a set of clauses, each a frozenset of ``Literal`` objects.

    An ordinary Python object, as in SymPy; its state methods are the shared
    native operations (``docs/design/general-capabilities.md``)."""

    def __str__(self):
        return " & ".join(
            [
                "(" + " | ".join([str(lit) for lit in clause]) + ")"
                for clause in self.clauses
            ]
        )

    @classmethod
    def _compose(cls, op, cnfs):
        # Literal/collection transport only; clause algebra lives in Rust.
        data = [
            [[(lit.lit, lit.is_Not) for lit in clause] for clause in cnf.clauses]
            for cnf in cnfs
        ]
        return cls(
            {
                frozenset(Literal(lit, neg) for lit, neg in clause)
                for clause in _sv1_compose(op, data)
            }
        )

    def _not(self):
        return CNF._compose("not", [self])


_r._native_install(CNF, "CNF")


class EncodedCNF:
    """A CNF with its predicates numbered: ``data`` holds the clauses as
    sets of signed integers (0 for ``false``)."""

    @property
    def symbols(self):
        return self._symbols

    @property
    def variables(self):
        return range(1, len(self._symbols) + 1)


_r._native_install(EncodedCNF, "EncodedCNF")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(AND, "AND")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(OR, "OR")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

to_NNF = _r._native_function("to_NNF", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(EncodedCNF, "EncodedCNF")


# Shared-table operations (scaffolded by just/native/new_op.py).
distribute_AND_over_OR = _r._native_function(
    "distribute_AND_over_OR", _sys.modules[__name__]
)
