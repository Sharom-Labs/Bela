"""``sympy.solvers.deutils``: the order of a differential equation and its
preprocessing (in Rust, ``bela_solvers::ode::deutils``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify

__all__ = ["ode_order"]


def _preprocess(expr, func=None, hint="_Integral"):
    """Evaluate the derivatives of ``expr`` that involve ``func`` (found
    when not given): ``(expr, func)``."""
    expr = sympify(expr)
    if func is not None:
        func = sympify(func)
    return _r._ode_preprocess(expr, func)


ode_order = _r._native_function("ode_order", sys.modules[__name__])
