"""``sympy.logic.algorithms.dpll``: the recursive DPLL algorithm, on
expression clauses and on their integer representation. Every function is
a shared native operation (``crates/bela-native``, ``ops::logic_dpll``)
over ``bela_logic::sat::dpll``.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r

_here = sys.modules[__name__]

dpll_satisfiable = _r._native_function("dpll.dpll_satisfiable", _here)
dpll = _r._native_function("dpll.dpll", _here)
dpll_int_repr = _r._native_function("dpll.dpll_int_repr", _here)
pl_true_int_repr = _r._native_function("dpll.pl_true_int_repr", _here)
unit_propagate = _r._native_function("dpll.unit_propagate", _here)
unit_propagate_int_repr = _r._native_function("dpll.unit_propagate_int_repr", _here)
find_pure_symbol = _r._native_function("dpll.find_pure_symbol", _here)
find_pure_symbol_int_repr = _r._native_function("dpll.find_pure_symbol_int_repr", _here)
find_unit_clause = _r._native_function("dpll.find_unit_clause", _here)
find_unit_clause_int_repr = _r._native_function("dpll.find_unit_clause_int_repr", _here)
