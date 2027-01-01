"""SymPy's ``sympy.codegen.rewriting``: optimizations rewriting
expressions into ones that evaluate faster or more accurately
(``optimize``, ``expm1_opt``, ``log2_opt``, ``optims_c99``, ...). The
optimizations' rules and ``optimize`` are Rust
(``bela_codegen::rewriting``); these are their classes and the
predefined instances."""

import sys as _sys
from functools import partial as _partial

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.codegen as _cg
from sympy_bela.assumptions import Q, ask  # noqa: F401
from sympy_bela.codegen.cfunctions import expm1, log2
from sympy_bela.codegen.matrix_nodes import MatrixSolve  # noqa: F401
from sympy_bela.codegen.numpy_nodes import logaddexp, logaddexp2
from sympy_bela.codegen.scipy_nodes import cosm1, powm1
from sympy_bela.core.expr import UnevaluatedExpr  # noqa: F401
from sympy_bela.core.function import expand_log  # noqa: F401
from sympy_bela.core.mul import Mul  # noqa: F401
from sympy_bela.core.power import Pow
from sympy_bela.core.singleton import S  # noqa: F401
from sympy_bela.core.symbol import Wild
from sympy_bela.functions.elementary.complexes import sign  # noqa: F401
from sympy_bela.functions.elementary.exponential import exp, log
from sympy_bela.functions.elementary.miscellaneous import Max, Min  # noqa: F401
from sympy_bela.functions.elementary.trigonometric import cos, sin, sinc
from sympy_bela.matrices.expressions.matexpr import MatrixSymbol  # noqa: F401
from sympy_bela.utilities.iterables import sift  # noqa: F401


class Optimization:
    """Abstract base class for rewriting optimization.

    An ordinary Python object, as in SymPy; its methods are the shared
    native operations (``docs/design/general-capabilities.md``)."""


class ReplaceOptim(Optimization):
    """Rewriting optimization calling replace on expressions."""


_r._native_install(Optimization, "Optimization")
_r._native_install(ReplaceOptim, "ReplaceOptim")


_optimize = _r._native_function("_slim_vc1_codegen_optimize", _sys.modules[__name__])
_matinv_query = _r._native_function("_slim_vc1_matinv_query", _sys.modules[__name__])
_matinv_value = _r._native_function("_slim_vc1_matinv_value", _sys.modules[__name__])


def optimize(expr, optimizations):
    """Apply optimizations to an expression."""
    return _optimize(expr, optimizations)


exp2_opt = ReplaceOptim(_cg.rw_exp2_query, _cg.rw_exp2_value)


_d = Wild("d", properties=[lambda x: x.is_Dummy])
_u = Wild("u", properties=[lambda x: not x.is_number and not x.is_Add])
_v = Wild("v")
_w = Wild("w")
_n = Wild("n", properties=[lambda x: x.is_number])

sinc_opt1 = ReplaceOptim(sin(_w) / _w, sinc(_w))
sinc_opt2 = ReplaceOptim(sin(_n * _w) / _w, _n * sinc(_n * _w))
sinc_opts = (sinc_opt1, sinc_opt2)

log2_opt = ReplaceOptim(
    _v * log(_w) / log(2), _v * log2(_w), cost_function=_cg.rw_log2_cost
)
log2const_opt = ReplaceOptim(log(2) * log2(_w), log(_w))
logsumexp_2terms_opt = ReplaceOptim(_cg.rw_logsumexp_query, _cg.rw_logsumexp_value)


class FuncMinusOneOptim(ReplaceOptim):
    """Specialization of ReplaceOptim for functions evaluating "f(x) - 1"."""

    def __init__(self, func, func_m_1, opportunistic=True):
        super().__init__(
            lambda e: e.is_Add,
            self.replace_in_Add,
            cost_function=lambda expr: _cg.rw_func_m1_cost(expr, func_m_1),
        )
        self.func = func
        self.func_m_1 = func_m_1
        self.opportunistic = opportunistic

    def _group_Add_terms(self, add):
        return _cg.rw_group_add_terms(add, self.func)

    def __call__(self, expr):
        alt1 = super().__call__(expr)
        alt2 = super().__call__(expr.factor())
        return self.cheapest(alt1, alt2)


_r._native_install(FuncMinusOneOptim, "FuncMinusOneOptim")

expm1_opt = FuncMinusOneOptim(exp, expm1)
cosm1_opt = FuncMinusOneOptim(cos, cosm1)
powm1_opt = FuncMinusOneOptim(Pow, powm1)

# Opt in for finite numerical inputs: a small radicand correction must
# survive separately in the numerator, even if sqrt rounds to exactly 1.
_rewrite_callback = _r._native_function(
    "_slim_vc1_codegen_rewriting", _sys.modules[__name__]
)
sqrtm1_opt = ReplaceOptim(
    _partial(_rewrite_callback, "sqrtm1_query"),
    _partial(_rewrite_callback, "sqrtm1_value"),
)

log1p_opt = ReplaceOptim(_cg.rw_is_log, _cg.rw_log1p_value)


# Preserve the source callable default for introspection and explicit callback
# use; an omitted default has the same native attribute predicate in C.
_default_expand_pow_base_req = lambda b: b.is_symbol


matinv_opt = ReplaceOptim(_matinv_query, _matinv_value)


logaddexp_opt = ReplaceOptim(log(exp(_v) + exp(_w)), logaddexp(_v, _w))
logaddexp2_opt = ReplaceOptim(log(Pow(2, _v) + Pow(2, _w)), logaddexp2(_v, _w) * log(2))

# Collections of optimizations:

optims_c99 = (expm1_opt, log1p_opt, exp2_opt, log2_opt, log2const_opt)

optims_numpy = optims_c99 + (logaddexp_opt, logaddexp2_opt) + sinc_opts

optims_scipy = (cosm1_opt, powm1_opt)


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

create_expand_pow_optimization = _r._native_function(
    "create_expand_pow_optimization", _sys.modules[__name__]
)
