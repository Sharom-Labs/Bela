"""``sympy.logic.algorithms.dpll2``: DPLL with watched literals and the
VSIDS heuristic. The solver runs in Rust
(``bela_logic::sat::dpll2``); ``dpll_satisfiable`` is the shared
native operation (``ops::logic_sat``), which numbers the predicates in
SymPy's hash order (so which model comes first follows
``PYTHONHASHSEED``, as SymPy's does).
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

dpll_satisfiable = _r._native_function("dpll2.dpll_satisfiable", sys.modules[__name__])
_sv1_models = _r._native_function("slim_sv1_sat_models")


class SATSolver:
    """A SAT solver for clauses of integer literals over ``variables``
    (``1..n``). Only the VSIDS heuristic without clause learning (SymPy's
    defaults) is available."""

    def __init__(
        self,
        clauses,
        variables,
        var_settings,
        symbols=None,
        heuristic="vsids",
        clause_learning="none",
        INTERVAL=500,
        lra_theory=None,
    ):
        if heuristic != "vsids" or clause_learning != "none" or var_settings:
            raise NotImplementedError
        if lra_theory is not None:
            raise NotImplementedError("dpll2 with the LRA theory")
        self.clauses = [list(clause) for clause in clauses]
        self.variables = variables
        self.symbols = sorted(variables) if symbols is None else symbols

    def _find_model(self):
        """A generator of the models, as dicts over ``symbols``."""
        symbols = self.symbols
        for lits in _sv1_models(self.clauses, len(self.variables)):
            # Empty native assignment denotes the trivially true formula.
            yield {symbols[abs(lit) - 1]: lit > 0 for lit in lits} or {True: True}
