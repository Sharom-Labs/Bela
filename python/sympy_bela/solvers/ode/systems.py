"""``sympy.solvers.ode.systems``: systems of ODEs (in Rust,
``bela_solvers::ode::systems``). Matrices cross to Rust as
``(rows, cols, entries)``."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.solvers.solveset import NonlinearError
from sympy_bela.utilities.iterables import iterable

__all__ = [
    "ODENonlinearError",
    "ODEOrderError",
    "canonical_odes",
    "dsolve_system",
    "linear_ode_to_matrix",
    "linodesolve",
    "linodesolve_type",
    "matrix_exp",
    "matrix_exp_jordan_form",
]


class ODEOrderError(ValueError):
    """Raised by linear_ode_to_matrix if the system has the wrong order"""


class ODENonlinearError(NonlinearError):
    """Raised by linear_ode_to_matrix if the system is nonlinear"""


def _errors(f, *args):
    try:
        return f(*args)
    except ValueError as e:
        msg = str(e)
        if msg.startswith("Cannot represent system in"):
            raise ODEOrderError(msg) from None
        if msg == "The system of ODEs is nonlinear.":
            raise ODENonlinearError(msg) from None
        raise


def _min(m):
    if m is None:
        return None
    return (m.rows, m.cols, list(m))


def _mout(t):
    from sympy_bela.matrices import Matrix

    rows, cols, data = t
    return Matrix(rows, cols, data)


def _value(tag, v):
    if tag == "m":
        return _mout(v)
    if tag == "o":
        return dict(v)
    if tag == "S":
        return [list(s) for s in v]
    return v


def _dict(items):
    return {k: _value(tag, v) for k, tag, v in items}


def _eqs(eqs):
    if not iterable(eqs):
        return [sympify(eqs)]
    return [sympify(e) for e in eqs]


_sv1_classify_linear_system = _r._native_function("slim_sv1_classify_linear_system")


def _classify_linear_system(eqs, funcs, t, is_canon=False):
    r = _sv1_classify_linear_system(
        _eqs(eqs), [sympify(f) for f in funcs], sympify(t), bool(is_canon)
    )
    if r is None:
        return None
    d = _dict(r)
    if "eq" in d:
        d["eq"] = eqs
    return d


def _is_commutative_anti_derivative(A, t):
    B, ok = _r._is_commutative_anti_derivative(_min(A), sympify(t))
    return _mout(B), ok


def _simpsol(soleq):
    return _r._simpsol(sympify(soleq))


def _component_division(eqs, funcs, t):
    return _r._component_division(_eqs(eqs), [sympify(f) for f in funcs], sympify(t))


def _eqs2dict(eqs, funcs):
    m, o = _r._eqs2dict(_eqs(eqs), [sympify(f) for f in funcs])
    return {k: set(v) for k, v in m}, dict(o)


def _dict2graph(d):
    nodes = list(d)
    edges = [(f1, f2) for f1, f2s in d.items() for f2 in f2s]
    return nodes, edges


def _dsolve_iterable(eq, func, ics):
    """``dsolve`` of a system: ``dsolve_system``, then the older solvers."""
    try:
        sol = dsolve_system(eq, funcs=func, ics=ics, doit=True)
        return sol[0] if len(sol) == 1 else sol
    except NotImplementedError:
        pass
    pairs = (
        [] if not ics else [(sympify(k), sympify(v)) for k, v in sympify(ics).items()]
    )
    is_set, sols = _r._dsolve_sys_legacy(
        _eqs(eq), None if func is None else [sympify(f) for f in func], pairs
    )
    return set(sols) if is_set else sols


_classify_sysode = _native_r._native_function(
    "classify_sysode", _native_sys.modules[__name__]
)


matrix_exp = _native_r._native_function("matrix_exp", _native_sys.modules[__name__])
matrix_exp_jordan_form = _native_r._native_function(
    "matrix_exp_jordan_form", _native_sys.modules[__name__]
)
linodesolve_type = _native_r._native_function(
    "linodesolve_type", _native_sys.modules[__name__]
)
linodesolve = _native_r._native_function("linodesolve", _native_sys.modules[__name__])
linear_ode_to_matrix = _native_r._native_function(
    "linear_ode_to_matrix", _native_sys.modules[__name__]
)
canonical_odes = _native_r._native_function(
    "canonical_odes", _native_sys.modules[__name__]
)
dsolve_system = _native_r._native_function(
    "dsolve_system", _native_sys.modules[__name__]
)
