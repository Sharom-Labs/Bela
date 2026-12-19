"""SymPy's ``sympy.polys.matrices.linsolve``: solving linear systems of
expressions (Rust: ``sympy_bela._sympy_bela._linsolve``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys.solvers import PolyNonlinearError

_sv1_linsolve = _r._native_function("slim_sv1_linsolve")

__all__ = ["_linsolve"]


def _linsolve(eqs, syms):
    """The solution of the linear equations ``eqs`` as a dict over ``syms``
    (free symbols map to themselves), or ``None`` if there is none."""
    syms = list(syms)
    try:
        sol = _sv1_linsolve(eqs, syms)
    except ValueError as e:
        if str(e).lstrip("\n").startswith("nonlinear"):
            raise PolyNonlinearError(str(e)) from None
        raise
    return None if sol is None else dict(zip(syms, sol, strict=True))


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

sympy_dict_to_dm = _r._native_function("sympy_dict_to_dm", _sys.modules[__name__])
