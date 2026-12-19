"""``sympy.solvers.solveset``: ``solveset`` and its helpers, ``linsolve``,
``nonlinsolve``; the algorithms are in Rust (``bela_solvers``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import S, sympify
from sympy_bela.core.sympify import _sympify
from sympy_bela.functions.elementary.hyperbolic import HyperbolicFunction
from sympy_bela.functions.elementary.trigonometric import TrigonometricFunction
from sympy_bela.sets import Set

_sv1_solveset_pair = _r._native_function("slim_sv1_solveset_pair")
_sv1_solveset_set = _r._native_function("slim_sv1_solveset_set")
_sv1_solveset_pred = _r._native_function("slim_sv1_solveset_pred")
_sv1_is_finite_with_finite_vars = _r._native_function("slim_sv1_is_finite_with_finite_vars")
_sv1_term_factors = _r._native_function("slim_sv1_term_factors")
_sv1_invert_modular = _r._native_function("slim_sv1_invert_modular")
_sv1_solveset_multi = _r._native_function("slim_sv1_solveset_multi")
_sv1_linear_eq_to_dict = _r._native_function("slim_sv1_linear_eq_to_dict")
_sv1_substitution = _r._native_function("slim_sv1_substitution")

__all__ = [
    "NonlinearError",
    "domain_check",
    "invert_complex",
    "invert_real",
    "linear_coeffs",
    "linear_eq_to_matrix",
    "linsolve",
    "nonlinsolve",
    "solve_decomposition",
    "solveset",
    "solveset_complex",
    "solveset_real",
    "solvify",
    "substitution",
]


class NonlinearError(ValueError):
    """Raised when unexpectedly encountering nonlinear equations"""


def _domain(domain):
    if not isinstance(domain, Set):
        raise ValueError(f"{domain} is not a valid domain")  # noqa: TRY004
    return domain


solveset = _r._native_function("solveset", sys.modules[__name__])


solveset_real = _r._native_function("solveset_real", sys.modules[__name__])
solveset_complex = _r._native_function("solveset_complex", sys.modules[__name__])


def _invert_real(f, g_ys, symbol):
    return _sv1_solveset_pair("_invert_real", f, g_ys, symbol)


def _invert_complex(f, g_ys, symbol):
    return _sv1_solveset_pair("_invert_complex", f, g_ys, symbol)


def _invert_trig_hyp_real(f, g_ys, symbol):
    return _sv1_solveset_pair("_invert_trig_hyp_real", f, g_ys, symbol)


def _is_finite_with_finite_vars(f, domain=S.Complexes):
    return _sv1_is_finite_with_finite_vars(sympify(f), domain)


def _is_function_class_equation(func_class, f, symbol):
    if func_class is TrigonometricFunction:
        kind = "trig"
    elif func_class is HyperbolicFunction:
        kind = "hyp"
    else:
        raise NotImplementedError(f"_is_function_class_equation for {func_class}")
    return _sv1_solveset_pred(kind, sympify(f), sympify(symbol))


def _transolve(f, symbol, domain):
    return _sv1_solveset_set("_transolve", [sympify(f), sympify(symbol), domain])


def _is_exponential(f, symbol):
    return _sv1_solveset_pred("_is_exponential", sympify(f), sympify(symbol))


def _solve_exponential(lhs, rhs, symbol, domain):
    args = [sympify(lhs), sympify(rhs), sympify(symbol), domain]
    return _sv1_solveset_set("_solve_exponential", args)


def _is_logarithmic(f, symbol):
    return _sv1_solveset_pred("_is_logarithmic", sympify(f), sympify(symbol))


def _solve_logarithm(lhs, rhs, symbol, domain):
    args = [sympify(lhs), sympify(rhs), sympify(symbol), domain]
    return _sv1_solveset_set("_solve_logarithm", args)


def _is_lambert(f, symbol):
    return _sv1_solveset_pred("_is_lambert", sympify(f), sympify(symbol))


def _term_factors(f):
    yield from _sv1_term_factors(sympify(f))


def _is_modular(f, symbol):
    return _sv1_solveset_pred("_is_modular", sympify(f), sympify(symbol))


def _invert_modular(modterm, rhs, n, symbol):
    return _sv1_invert_modular(modterm, sympify(rhs), n, symbol)


def _solve_modular(f, symbol, domain):
    return _sv1_solveset_set("_solve_modular", [sympify(f), sympify(symbol), domain])


def _solveset_multi(eqs, syms, domains):
    return _sv1_solveset_multi(
        [sympify(e) for e in eqs], list(syms), [_sympify(d) for d in domains]
    )


def _lin_dicts(eqs, syms):
    """``_linear_eq_to_dict``, with SymPy's ``NonlinearError``."""
    try:
        return _sv1_linear_eq_to_dict(eqs, list(syms))
    except ValueError as e:
        if str(e).lstrip("\n").startswith("nonlinear"):
            raise NonlinearError(str(e)) from None
        raise


_dict = dict


linsolve = _r._native_function("linsolve", sys.modules[__name__])


def substitution(
    system,
    symbols,
    result=[{}],  # noqa: B006
    known_symbols=[],  # noqa: B006
    exclude=[],  # noqa: B006
    all_symbols=None,
):
    """Solve a system by substituting the solutions of one equation into
    the others; a ``FiniteSet`` of tuples or a ``ConditionSet``."""
    if not system:
        return S.EmptySet
    system = [sympify(e) for e in system]
    if not symbols:
        raise ValueError(
            "Symbols must be given, for which solution of the system is to be found."
        )
    if not hasattr(symbols, "__getitem__") or isinstance(symbols, (set, dict)):
        raise TypeError(
            "symbols should be given as a sequence, e.g. a list."
            f"Not type {type(symbols)}: {symbols}"
        )
    symbols = [sympify(s) for s in symbols]
    res = [[(sympify(k), sympify(v)) for k, v in d.items()] for d in result]
    alls = None if all_symbols is None else [sympify(s) for s in all_symbols]
    return _sv1_substitution(
        system,
        symbols,
        res,
        [sympify(s) for s in known_symbols],
        [sympify(e) for e in exclude],
        alls,
    )


nonlinsolve = _r._native_function("nonlinsolve", sys.modules[__name__])

invert_real = _r._native_function("invert_real", sys.modules[__name__])
linear_eq_to_matrix = _r._native_function("linear_eq_to_matrix", sys.modules[__name__])
domain_check = _r._native_function("domain_check", sys.modules[__name__])
linear_coeffs = _r._native_function("linear_coeffs", sys.modules[__name__])
solvify = _r._native_function("solvify", sys.modules[__name__])
solve_decomposition = _r._native_function("solve_decomposition", sys.modules[__name__])

_invert = _r._native_function("_invert", sys.modules[__name__])
invert_complex = _invert
