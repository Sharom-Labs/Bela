"""SymPy's ``sympy.stats.symbolic_probability``: the unevaluated
``Probability``, ``Expectation``, ``Variance``, ``Covariance``, ``Moment``
and ``CentralMoment``. Evaluation, expansion and rewriting are in Rust
(``bela_stats``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import sympify as _sympify
from sympy_bela.core.expr import Expr
from sympy_bela.stats.rv import RandomSymbol, _new  # noqa: F401

__all__ = ["Covariance", "Expectation", "Probability", "Variance"]


def _args(*args, condition=None):
    args = [_sympify(a) for a in args]
    if condition is not None:
        args.append(_sympify(condition))
    return args


def _rewrite(self, target):
    r = _st.stats_rewrite(self, target)
    return self if r is None else r


def _sampling_probability(p, hints):
    """``Probability.doit(numsamples=n)``: SymPy's sampling estimate (which
    takes no seed)."""
    from sympy_bela.core import S
    from sympy_bela.logic.boolalg import Not
    from sympy_bela.stats.rv import sampling_P

    condition, given_condition = p.args[0], p._condition
    if isinstance(condition, Not):
        return S.One - Probability(condition.args[0], given_condition).doit(**hints)
    if given_condition == False or condition is S.false:
        return S.Zero
    if condition is S.true:
        return S.One
    return sampling_P(condition, given_condition, numsamples=hints["numsamples"])


def _sampling_expectation(e, hints):
    """``Expectation.doit(numsamples=n)``: SymPy's sampling estimate (which
    takes no seed)."""
    from sympy_bela.stats.rv import is_random, sampling_E

    expr = e.args[0]
    if hints.get("deep", True):
        expr = expr.doit(**hints)
    if not is_random(expr) or isinstance(expr, Expectation):
        return expr
    return sampling_E(
        expr,
        e._condition,
        numsamples=hints["numsamples"],
        evalf=hints.get("evalf", True),
    )


class Probability(Expr):
    """Symbolic expression for the probability."""

    __slots__ = ()
    is_commutative = True

    def __new__(cls, prob, condition=None, **kwargs):
        return _new(cls, *_args(prob, condition=condition))

    @property
    def _condition(self):
        return self.args[1] if len(self.args) > 1 else None

    def doit(self, **hints):
        if hints.get("numsamples"):
            return _sampling_probability(self, hints)
        return _st.probability_doit(self, True, hints.get("evaluate", True))

    def _eval_rewrite_as_Integral(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Integral")

    def _eval_rewrite_as_Sum(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Sum")


class Expectation(Expr):
    """Symbolic expression for the expectation."""

    __slots__ = ()

    def __new__(cls, expr, condition=None, **kwargs):
        expr = _sympify(expr)
        if expr.is_Matrix:
            from sympy_bela.stats.symbolic_multivariate_probability import ExpectationMatrix

            return ExpectationMatrix(expr, condition)
        return _new(cls, *_args(expr, condition=condition))

    @property
    def _condition(self):
        return self.args[1] if len(self.args) > 1 else None

    def doit(self, **hints):
        if hints.get("numsamples"):
            return _sampling_expectation(self, hints)
        return _st.expectation_doit(
            self, hints.get("deep", True), hints.get("evaluate", True)
        )

    def _eval_rewrite_as_Probability(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Probability")

    def _eval_rewrite_as_Integral(self, arg, condition=None, evaluate=False, **kwargs):
        return _rewrite(self, "Integral")

    def _eval_rewrite_as_Sum(self, arg, condition=None, evaluate=False, **kwargs):
        return _rewrite(self, "Sum")


class Variance(Expr):
    """Symbolic expression for the variance."""

    __slots__ = ()

    def __new__(cls, arg, condition=None, **kwargs):
        arg = _sympify(arg)
        if arg.is_Matrix:
            from sympy_bela.stats.symbolic_multivariate_probability import VarianceMatrix

            return VarianceMatrix(arg, condition)
        return _new(cls, *_args(arg, condition=condition))

    @property
    def _condition(self):
        return self.args[1] if len(self.args) > 1 else None

    def _eval_rewrite_as_Expectation(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Expectation")

    def _eval_rewrite_as_Probability(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Probability")

    def _eval_rewrite_as_Integral(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Integral")

    def _eval_rewrite_as_Sum(self, arg, condition=None, **kwargs):
        return _rewrite(self, "Sum")


class Covariance(Expr):
    """Symbolic expression for the covariance."""

    __slots__ = ()

    def __new__(cls, arg1, arg2, condition=None, **kwargs):
        arg1, arg2 = _sympify(arg1), _sympify(arg2)
        if arg1.is_Matrix or arg2.is_Matrix:
            from sympy_bela.stats.symbolic_multivariate_probability import (
                CrossCovarianceMatrix,
            )

            return CrossCovarianceMatrix(arg1, arg2, condition)
        from sympy_bela.core.parameters import global_parameters

        if not kwargs.pop("evaluate", global_parameters.evaluate):
            return _st.raw(cls.__name__, *_args(arg1, arg2, condition=condition))
        return _new(cls, *_args(arg1, arg2, condition=condition))

    @property
    def _condition(self):
        return self.args[2] if len(self.args) > 2 else None

    def _eval_rewrite_as_Expectation(self, arg1, arg2, condition=None, **kwargs):
        return _rewrite(self, "Expectation")

    def _eval_rewrite_as_Probability(self, arg1, arg2, condition=None, **kwargs):
        return _rewrite(self, "Probability")

    def _eval_rewrite_as_Integral(self, arg1, arg2, condition=None, **kwargs):
        return _rewrite(self, "Integral")

    def _eval_rewrite_as_Sum(self, arg1, arg2, condition=None, **kwargs):
        return _rewrite(self, "Sum")


class Moment(Expr):
    """Symbolic class for Moment."""

    __slots__ = ()

    def __new__(cls, X, n, c=0, condition=None, **kwargs):
        return _new(cls, *_args(X, n, c, condition=condition))

    def doit(self, **hints):
        return _st.stats_doit(self)

    def _eval_rewrite_as_Expectation(self, X, n, c=0, condition=None, **kwargs):
        return _rewrite(self, "Expectation")

    def _eval_rewrite_as_Probability(self, X, n, c=0, condition=None, **kwargs):
        return _rewrite(self, "Probability")

    def _eval_rewrite_as_Integral(self, X, n, c=0, condition=None, **kwargs):
        return _rewrite(self, "Integral")


class CentralMoment(Expr):
    """Symbolic class for the central moment."""

    __slots__ = ()

    def __new__(cls, X, n, condition=None, **kwargs):
        return _new(cls, *_args(X, n, condition=condition))

    def doit(self, **hints):
        return _st.stats_doit(self)

    def _eval_rewrite_as_Expectation(self, X, n, condition=None, **kwargs):
        return _rewrite(self, "Expectation")

    def _eval_rewrite_as_Probability(self, X, n, condition=None, **kwargs):
        return _rewrite(self, "Probability")

    def _eval_rewrite_as_Integral(self, X, n, condition=None, **kwargs):
        return _rewrite(self, "Integral")


_r._register_more(
    {
        c.__name__: c
        for c in (Probability, Expectation, Variance, Covariance, Moment, CentralMoment)
    }
)

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    Expectation,
    Variance,
    Covariance,
    Probability,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
Expectation.evaluate_sum = Expectation.evaluate_integral
