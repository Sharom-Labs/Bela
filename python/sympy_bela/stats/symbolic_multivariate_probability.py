"""SymPy's ``sympy.stats.symbolic_multivariate_probability``: the
expectation, variance and covariance matrices of random vectors."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import sympify as _sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.stats.rv import _new
from sympy_bela.stats.symbolic_probability import Covariance, Expectation, Variance


class ExpectationMatrix(Expectation, MatrixExpr):
    """The expectation of a random matrix expression."""

    __slots__ = ()

    def __new__(cls, expr, condition=None):
        expr = _sympify(expr)
        if condition is None:
            return _new(cls, expr)
        return _new(cls, expr, _sympify(condition))

    @property
    def shape(self):
        return self.args[0].shape


class VarianceMatrix(Variance, MatrixExpr):
    """The variance-covariance matrix of a random vector."""

    __slots__ = ()

    def __new__(cls, arg, condition=None):
        arg = _sympify(arg)
        if condition:
            return _new(cls, arg, _sympify(condition))
        return _new(cls, arg)


class CrossCovarianceMatrix(Covariance, MatrixExpr):
    """The cross-covariance matrix of two random vectors."""

    __slots__ = ()

    @property
    def shape(self):
        return _st.matrix_probability_shape(self)

    def __new__(cls, arg1, arg2, condition=None):
        arg1, arg2 = _sympify(arg1), _sympify(arg2)
        if condition:
            return _new(cls, arg1, arg2, _sympify(condition))
        return _new(cls, arg1, arg2)


_r._register_more(
    {c.__name__: c for c in (ExpectationMatrix, VarianceMatrix, CrossCovarianceMatrix)}
)

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    ExpectationMatrix,
    VarianceMatrix,
    CrossCovarianceMatrix,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
