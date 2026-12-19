"""``sympy.solvers.ode.nonhomogeneous``: undetermined coefficients and
variation of parameters for the linear solvers (in Rust,
``bela_solvers::ode::nonhomogeneous``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S, sympify

__all__ = []


def _undetermined_coefficients_match(expr, x, func=None, eq_homogeneous=S.Zero):
    """``{'test': True, 'trialset': ...}`` when the method of undetermined
    coefficients suits ``expr``, else ``{'test': False}``."""
    r = _r._undetermined_coefficients_match(
        sympify(expr),
        sympify(x),
        None if func is None else sympify(func),
        sympify(eq_homogeneous),
    )
    if r is None:
        return {"test": False}
    return {"test": True, "trialset": set(r)}
