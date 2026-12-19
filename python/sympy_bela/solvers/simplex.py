"""SymPy's ``sympy.solvers.simplex``: linear programming by the simplex
method (the algorithms are in Rust, ``bela_solvers::simplex``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify

__all__ = [
    "InfeasibleLPError",
    "UnboundedLPError",
    "linprog",
    "lpmax",
    "lpmin",
]


class UnboundedLPError(Exception):
    """A linear programming problem is said to be unbounded if its
    objective function can assume arbitrarily large values."""


class InfeasibleLPError(Exception):
    """A linear programming problem is considered infeasible if its
    constraint set is empty."""


def _rows(M):
    return [list(M.row(i)) for i in range(M.rows)]


_simplex = _r._native_function("_simplex", _sys.modules[__name__])


def _abcd(M, list=False):
    """The blocks ``A, b, c, d`` of ``M = [[A, b], [c, d]]``."""

    def aslist(i):
        l = i.tolist()
        if len(l[0]) == 1:  # col vector
            return [i[0] for i in l]
        return l

    m = M[:-1, :-1], M[:-1, -1], M[-1, :-1], M[-1:, -1:]
    if not list:
        return m
    return tuple([aslist(i) for i in m])


def _m(a, b, c, d=None):
    """The matrix ``[[a, b], [c, d]]`` of the blocks."""
    from sympy_bela.matrices import Matrix

    a, b, c, d = [Matrix(i) for i in (a, b, c, d or [0])]
    return Matrix([[a, b], [c, d]])


_sv1_primal_dual = _r._native_function("slim_sv1_primal_dual")
_sv1_lp = _r._native_function("slim_sv1_lp")


def _primal_dual(M, factor=True):
    """``((F, primal), (f, dual))``: the primal and dual problems of
    ``M = [[A, b], [c, d]]`` in the symbols ``x1, ...`` and ``y1, ...``."""
    if not M:
        return (None, []), (None, [])
    if not hasattr(M, "shape"):
        if len(M) not in (3, 4):
            raise ValueError("expecting Matrix or 3 or 4 lists")
        M = _m(*M)
    A, b, c, d = _abcd(M)
    return _sv1_primal_dual(_rows(A), list(b), list(c), d[0], bool(factor))


def _lp(min_max, f, constr):
    """``(optimum, {symbol: value})`` of minimizing or maximizing ``f``
    (``min_max`` is ``min`` or ``max``) subject to ``constr``."""
    o, p = _sv1_lp(str(min_max).lower(), sympify(f), [sympify(c) for c in constr])
    return o, dict(p)


lpmin = _r._native_function("lpmin", _sys.modules[__name__])
lpmax = _r._native_function("lpmax", _sys.modules[__name__])


_handle_bounds = _r._native_function("_handle_bounds", _sys.modules[__name__])

linprog = _r._native_function("linprog", _sys.modules[__name__])
