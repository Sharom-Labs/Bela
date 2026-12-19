"""SymPy's ``sympy.stats.matrix_distributions``: distributions of random
matrices (matrix gamma, Wishart, matrix normal and Student T)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import sympify as _sympify
from sympy_bela.stats._types import _check
from sympy_bela.stats.rv import (
    Distribution,
    NamedArgsMixin,
    PSpace,
    _new,
    _symbol_converter,
)

__all__ = ["MatrixGamma", "MatrixNormal", "MatrixStudentT", "Wishart"]


def _matrices(args):
    from sympy_bela.matrices.immutable import ImmutableMatrix

    return [ImmutableMatrix(a) if isinstance(a, list) else _sympify(a) for a in args]


class SampleMatrixNumpy:
    """Returns the sample from numpy of the given distribution"""


_r._native_install(SampleMatrixNumpy, "SampleMatrixNumpy")


class MatrixPSpace(PSpace):
    """The probability space of a random matrix of a matrix
    distribution."""

    __slots__ = ()

    def __new__(cls, sym, distribution, dim_n, dim_m):
        return _new(
            cls, _symbol_converter(sym), distribution, _sympify(dim_n), _sympify(dim_m)
        )

    distribution = property(lambda self: self.args[1])
    symbol = property(lambda self: self.args[0])

    @property
    def domain(self):
        from sympy_bela.stats.rv import MatrixDomain

        return MatrixDomain(self.symbol, self.distribution.set)

    @property
    def value(self):
        from sympy_bela.stats.rv import RandomMatrixSymbol

        return RandomMatrixSymbol(self.symbol, self.args[2], self.args[3], self)

    @property
    def values(self):
        return {self.value}

    def sample(self, size=(), library="scipy", seed=None):
        """A dict from the random matrix symbol to a realization."""
        return {self.value: self.distribution.sample(size, library=library, seed=seed)}


class MatrixDistribution(Distribution, NamedArgsMixin):
    """The base class of the matrix distributions."""

    def __new__(cls, *args):
        return _new(cls, *_matrices(args))

    @staticmethod
    def check(*args):
        pass

    def __call__(self, expr):
        from sympy_bela.matrices.immutable import ImmutableMatrix

        if isinstance(expr, list):
            expr = ImmutableMatrix(expr)
        return self.pdf(expr)

    set = property(lambda self: _st.dist_set(self))
    dimension = property(lambda self: _st.matrix_dist_dimension(self))

    def pdf(self, expr):
        return _st.matrix_dist_pdf(self, expr)

    def sample(self, size=(), library="scipy", seed=None):
        return _st.dist_sample(self, size, library, seed)


class MatrixGammaDistribution(MatrixDistribution):
    __slots__ = ()
    _argnames = ("alpha", "beta", "scale_matrix")
    check = _check("MatrixGammaDistribution")


class WishartDistribution(MatrixDistribution):
    __slots__ = ()
    _argnames = ("n", "scale_matrix")
    check = _check("WishartDistribution")


class MatrixNormalDistribution(MatrixDistribution):
    __slots__ = ()
    _argnames = ("location_matrix", "scale_matrix_1", "scale_matrix_2")
    check = _check("MatrixNormalDistribution")


class MatrixStudentTDistribution(MatrixDistribution):
    __slots__ = ()
    _argnames = ("nu", "location_matrix", "scale_matrix_1", "scale_matrix_2")
    check = _check("MatrixStudentTDistribution")


def _rv(sym, cls, args):
    return _st.multivariate_rv(_symbol_converter(sym), cls, _matrices(args))


MatrixGamma = _r._native_function("MatrixGamma", sys.modules[__name__])


Wishart = _r._native_function("Wishart", sys.modules[__name__])


MatrixNormal = _r._native_function("MatrixNormal", sys.modules[__name__])


MatrixStudentT = _r._native_function("MatrixStudentT", sys.modules[__name__])


_r._register_more(
    {
        c.__name__: c
        for c in (
            MatrixPSpace,
            MatrixDistribution,
            MatrixGammaDistribution,
            WishartDistribution,
            MatrixNormalDistribution,
            MatrixStudentTDistribution,
        )
    }
)

# Shared method shapes; class and inherited-member identity stay in the adapters.
for _cls in (
    MatrixGammaDistribution,
    WishartDistribution,
    MatrixNormalDistribution,
    MatrixStudentTDistribution,
):
    _r._native_install(_cls, _cls.__name__)
del _cls

_r._native_install(MatrixPSpace, "MatrixPSpace")
