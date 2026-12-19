"""SymPy's ``sympy.core.facts``: the rule compiler (``FactRules``,
``Prover``, ...) and the knowledge bases of assumptions. The compilation
and deduction are Rust's."""

from __future__ import annotations

from collections import defaultdict  # noqa: F401
from collections.abc import Iterator  # noqa: F401

import sympy_bela._sympy_bela.core.basic as _b
from sympy_bela._sympy_bela.core.facts import (  # noqa: F401
    FactRules,
    Prover,
    _as_pair,
    _base_fact,
    apply_beta_to_alpha_route,
    deduce_alpha_implications,
    rules_2prereq,
    transitive_closure,
)
from sympy_bela.core.logic import And, Logic, Not, Or  # noqa: F401


class TautologyDetected(Exception):
    """(internal) Prover uses it for reporting detected tautology"""


class InconsistentAssumptions(ValueError):
    """Raised for contradictory assumptions, as ``positive=True,
    negative=True``: its arguments are ``(kb, fact, value)``."""


class FactKB(dict):
    """A propositional knowledge base relying on compiled inference rules."""


class StdFactKB(FactKB):
    """The deduced closure of ``facts``, as SymPy's ``StdFactKB``: what a
    class's ``default_assumptions`` is."""

    def __init__(self, facts=None):
        super().__init__(None)
        if not facts:
            self._generator = {}
        elif isinstance(facts, FactKB):
            self._generator = facts.generator
        else:
            self._generator = dict(facts)
        if facts:
            self.deduce_all_facts(facts)

    def deduce_all_facts(self, facts):
        # This legacy specialization remains until its built-in FactRules
        # graph has a native construction path. FactKB itself uses the table.
        if self.rules is None:
            _b._kb_deduce(self, facts)
        else:
            self.rules._deduce(self, facts)

    def copy(self):
        return self.__class__(self)

    @property
    def generator(self):
        """The facts it was built from."""
        return self._generator.copy()


# Install before Basic's bootstrap constructs its default StdFactKB.
from sympy_bela import _sympy_bela as _r

_r._native_install(FactKB, "FactKB")
_r._native_install(InconsistentAssumptions, "InconsistentAssumptions")

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.sympify")
