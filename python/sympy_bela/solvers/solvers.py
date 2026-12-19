"""``sympy.solvers.solvers``: ``solve`` and its helpers (``solve_linear``,
``checksol``, ``unrad``, ...); the algorithms are in Rust
(``bela_solvers::solve``)."""

from __future__ import annotations

import sys
from collections import namedtuple as _namedtuple
import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r
from sympy_bela.core import Basic, Dummy, Symbol, sympify
from sympy_bela.core.relational import Eq  # noqa: F401 - public SymPy re-export
from sympy_bela.core.sympify import _sympify
from sympy_bela.simplify.simplify import posify  # noqa: F401 (SymPy's import path)


_WithConditions = _namedtuple("_WithConditions", "result conditions")

__all__ = [
    "checksol",
    "denoms",
    "det_minor",
    "det_perm",
    "det_quick",
    "inv_quick",
    "minsolve_linear_system",
    "solve",
    "solve_linear",
    "solve_linear_system",
    "solve_linear_system_LU",
    "solve_undetermined_coeffs",
    "unrad",
]


def _iterable(i):
    """SymPy's ``iterable``: strings and dicts are not."""
    if isinstance(i, (str, dict)):
        return False
    if hasattr(i, "_iterable"):
        return bool(i._iterable)
    try:
        iter(i)
    except TypeError:
        return False
    return True


solve = _r._native_function("solve", sys.modules[__name__])


_sv1_tsolve = _r._native_function("slim_sv1_solve_tsolve")
_sv1_invert = _r._native_function("slim_sv1_solve_invert")


def _tsolve(eq, sym, **flags):
    """Transcendental solver helper; None means the native method is undecided."""
    return _sv1_tsolve(_sympify(eq), _sympify(sym), flags)


checksol = _r._native_function("checksol", sys.modules[__name__])


def _simple_dens(f, symbols):
    dens = set()
    for d in denoms(f, symbols):
        if d.is_Pow and d.exp.is_Number:
            if d.exp.is_zero:
                continue
            d = d.base
        dens.add(d)
    return dens


def _ispow(e):
    """Whether ``e`` is a ``Pow`` or ``exp``."""
    from sympy_bela.functions.elementary.exponential import exp

    return isinstance(e, Basic) and (e.is_Pow or isinstance(e, exp))


def _invert(eq, *symbols, **kwargs):
    """``(rhs, lhs)`` with ``eq = 0`` reduced to ``lhs = rhs``."""
    if kwargs.get("integer_power"):
        raise NotImplementedError("_invert with integer_power=True")
    return _sv1_invert(sympify(eq), [sympify(s) for s in symbols])


def recast_to_symbols(eqs, symbols):
    """The equations with non-symbol "symbols" replaced by dummies, the
    new symbols and the map back."""
    from sympy_bela.core import ordered

    if not _iterable(eqs) and _iterable(symbols):
        raise ValueError("Both eqs and symbols must be iterable")
    orig = list(symbols)
    symbols = list(ordered(symbols))
    swap_sym = {}
    i = 0
    for s in symbols:
        if not isinstance(s, Symbol) and s not in swap_sym:
            swap_sym[s] = Dummy(f"X{i}")
            i += 1
    new_f = []
    for e in eqs:
        isubs = getattr(e, "subs", None)
        new_f.append(isubs(swap_sym) if isubs is not None else e)
    restore = {v: k for k, v in swap_sym.items()}
    return new_f, [swap_sym.get(i, i) for i in orig], restore


def _rows(system):
    return [list(system.row(i)) for i in range(system.rows)]


solve_linear = _r._native_function("solve_linear", sys.modules[__name__])
denoms = _r._native_function("denoms", sys.modules[__name__])
unrad = _r._native_function("unrad", sys.modules[__name__])

det_perm = _native_r._native_function("det_perm", _native_sys.modules[__name__])
det_minor = _native_r._native_function("det_minor", _native_sys.modules[__name__])
det_quick = _native_r._native_function("det_quick", _native_sys.modules[__name__])
inv_quick = _native_r._native_function("inv_quick", _native_sys.modules[__name__])
solve_linear_system = _native_r._native_function(
    "solve_linear_system", _native_sys.modules[__name__]
)
minsolve_linear_system = _native_r._native_function(
    "minsolve_linear_system", _native_sys.modules[__name__]
)
solve_linear_system_LU = _native_r._native_function(
    "solve_linear_system_LU", _native_sys.modules[__name__]
)
solve_undetermined_coeffs = _native_r._native_function(
    "solve_undetermined_coeffs", _native_sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
nsolve = _r._native_function("nsolve", sys.modules[__name__])
