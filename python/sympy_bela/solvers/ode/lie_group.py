"""``sympy.solvers.ode.lie_group``: infinitesimals of first order ODEs and
the Lie group method (in Rust, ``bela_solvers::ode::lie_group``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Function, sympify  # noqa: F401 - public SymPy re-export

__all__ = ["infinitesimals", "lie_heuristics"]

lie_heuristics = (
    "abaco1_simple",
    "abaco1_product",
    "abaco2_similar",
    "abaco2_unique_unknown",
    "abaco2_unique_general",
    "linear",
    "function_sum",
    "bivariate",
    "chi",
)


def _func_of(eq, func):
    if func is not None:
        return sympify(func)
    from sympy_bela.solvers.deutils import _preprocess

    return _preprocess(eq.lhs - eq.rhs if hasattr(eq, "lhs") else eq)[1]


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

infinitesimals = _r._native_function("infinitesimals", _sys.modules[__name__])

checkinfsol = _r._native_function("checkinfsol", _sys.modules[__name__])
