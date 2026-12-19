"""``sympy.solvers.pde``: first order linear PDEs in two variables and
separation of variables (in Rust, ``bela_solvers::pde``)."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Function, Symbol, sympify  # noqa: F401 - public SymPy re-exports
from sympy_bela.core.relational import Eq, Equality

__all__ = [
    "allhints",
    "checkpdesol",
    "classify_pde",
    "pde_separate",
    "pde_separate_add",
    "pde_separate_mul",
    "pdsolve",
]

allhints = (
    "1st_linear_constant_coeff_homogeneous",
    "1st_linear_constant_coeff",
    "1st_linear_constant_coeff_Integral",
    "1st_linear_variable_coeff",
)


def _is_sequence(i):
    return isinstance(i, (list, tuple, set))


def checkpdesol(pde, sol, func=None, solve_for_func=True):
    """Whether ``sol`` solves ``pde``: ``(True, 0)`` or ``(False,
    residual)``."""
    pde = sympify(pde)
    if not isinstance(pde, Equality):
        pde = Eq(pde, 0)
    if func is None:
        from sympy_bela.solvers.deutils import _preprocess

        try:
            _, func = _preprocess(pde.lhs)
        except ValueError:
            funcs = [
                s.atoms(*_applied()) for s in (sol if _is_sequence(sol) else [sol])
            ]
            funcs = set().union(funcs)
            if len(funcs) != 1:
                raise ValueError("must pass func arg to checkpdesol for this case.")
            func = funcs.pop()
    else:
        func = sympify(func)
    if _is_sequence(sol):
        return type(sol)(
            [checkpdesol(pde, i, func=func, solve_for_func=solve_for_func) for i in sol]
        )
    r = _r._checkpdesol(pde, sympify(sol), func, bool(solve_for_func))
    if len(r) == 1:
        return r[0]
    return [tuple(i) for i in r]


def _applied():
    from sympy_bela.core.function import AppliedUndef

    return (AppliedUndef,)


pde_separate = _r._native_function("pde_separate", sys.modules[__name__])
pde_separate_add = _r._native_function("pde_separate_add", sys.modules[__name__])
pde_separate_mul = _r._native_function("pde_separate_mul", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
classify_pde = _r._native_function("classify_pde", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
pdsolve = _r._native_function("pdsolve", sys.modules[__name__])
