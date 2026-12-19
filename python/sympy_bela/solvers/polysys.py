"""SymPy's ``sympy.solvers.polysys``: solvers of systems of polynomial
equations (the algorithms are in Rust, ``bela_solvers::polysys``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r

__all__ = [
    "SolveFailed",
    "factor_system",
    "factor_system_bool",
    "factor_system_cond",
    "factor_system_poly",
    "solve_biquadratic",
    "solve_generic",
    "solve_poly_system",
    "solve_triangulated",
]


class SolveFailed(Exception):
    """Raised when solver's conditions were not met."""


def _factor_sets_call(eqs, slow):
    items = []
    index = {}
    eqs_idx = []
    for eq in eqs:
        row = []
        for f in eq:
            if f not in index:
                index[f] = len(items)
                items.append(f)
            row.append(index[f])
        eqs_idx.append(row)
    return {frozenset(items[i] for i in s) for s in _r._factor_sets(eqs_idx, slow)}


def _factor_sets(eqs):
    """The minimal sets taking one factor of each equation."""
    return _factor_sets_call(eqs, False)


def _factor_sets_slow(eqs):
    """``_factor_sets`` through the cartesian product."""
    return _factor_sets_call(eqs, True)


factor_system = _native_r._native_function(
    "factor_system", _native_sys.modules[__name__]
)
factor_system_bool = _native_r._native_function(
    "factor_system_bool", _native_sys.modules[__name__]
)
factor_system_cond = _native_r._native_function(
    "factor_system_cond", _native_sys.modules[__name__]
)
factor_system_poly = _native_r._native_function(
    "factor_system_poly", _native_sys.modules[__name__]
)
solve_poly_system = _native_r._native_function(
    "solve_poly_system", _native_sys.modules[__name__]
)
solve_triangulated = _native_r._native_function(
    "solve_triangulated", _native_sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

solve_biquadratic = _r._native_function("solve_biquadratic", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
solve_generic = _r._native_function("solve_generic", _sys.modules[__name__])
