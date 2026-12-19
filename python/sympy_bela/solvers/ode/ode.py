"""``sympy.solvers.ode.ode``: ``dsolve``, ``classify_ode`` and the
constant handling of ODE solutions (in Rust,
``bela_solvers::ode``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.core.containers import Tuple  # noqa: F401 - retained public re-export
from sympy_bela.core.expr import Expr
from sympy_bela.core.relational import Equality
from sympy_bela.utilities.iterables import iterable

__all__ = [
    "allhints",
    "checkinfsol",
    "classify_ode",
    "classify_sysode",
    "constant_renumber",
    "constantsimp",
    "dsolve",
    "get_numbered_constants",
    "homogeneous_order",
    "iter_numbered_constants",
    "ode_sol_simplicity",
    "odesimp",
    "solve_ics",
]

#: The hints ``classify_ode`` can return, most preferred first.
allhints = tuple(_r._ode_allhints())


def _ics_pairs(ics):
    if ics is None:
        return None
    ics = sympify(ics)
    return [(sympify(k), sympify(v)) for k, v in ics.items()]


def _as_list(eq):
    if isinstance(eq, (Expr, Equality)):
        return [eq]
    if not iterable(eq):
        raise ValueError(f"Expected Expr or iterable but got {eq}")
    return [sympify(e) for e in eq]


def iter_numbered_constants(eq, start=1, prefix="C"):
    """An iterator of the constants not in ``eq``."""
    eqs = _as_list(eq)
    n = 0
    while True:
        n += 16
        cs = get_numbered_constants(eqs, n, start, prefix)
        yield from cs[n - 16 :]


dsolve = _r._native_function("dsolve", sys.modules[__name__])
# bela-only operation: keep it out of the SymPy wildcard exports.
dsolve_native = _r._native_function("dsolve_native", sys.modules[__name__])


def _remove_redundant_solutions(eq, solns, order, var):
    return _r._remove_redundant_solutions(
        sympify(eq), [sympify(s) for s in solns], order, sympify(var)
    )


from sympy_bela.solvers.ode.lie_group import checkinfsol, infinitesimals  # noqa: F401

constant_renumber = _r._native_function("constant_renumber", sys.modules[__name__])
constantsimp = _r._native_function("constantsimp", sys.modules[__name__])
homogeneous_order = _r._native_function("homogeneous_order", sys.modules[__name__])
ode_sol_simplicity = _r._native_function("ode_sol_simplicity", sys.modules[__name__])

solve_ics = _r._native_function("solve_ics", sys.modules[__name__])
odesimp = _r._native_function("odesimp", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
classify_ode = _r._native_function("classify_ode", sys.modules[__name__])
get_numbered_constants = _r._native_function(
    "get_numbered_constants", sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
classify_sysode = _r._native_function("classify_sysode", sys.modules[__name__])
