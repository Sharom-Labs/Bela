"""SymPy's ``sympy.stats.random_matrix_models``: the Gaussian and circular
ensembles of random matrices."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import Basic
from sympy_bela.core import sympify as _sympify

# Register the space class before native ensemble results are decoded.
from sympy_bela.stats.random_matrix import RandomMatrixPSpace  # noqa: F401
from sympy_bela.stats.rv import _new, _symbol_converter

__all__ = [
    "CircularEnsemble",
    "CircularOrthogonalEnsemble",
    "CircularSymplecticEnsemble",
    "CircularUnitaryEnsemble",
    "GaussianEnsemble",
    "GaussianOrthogonalEnsemble",
    "GaussianSymplecticEnsemble",
    "GaussianUnitaryEnsemble",
    "JointEigenDistribution",
    "joint_eigen_distribution",
    "level_spacing_distribution",
]


class RandomMatrixEnsembleModel(Basic):
    """The base class of the random matrix ensembles."""

    __slots__ = ()

    def __new__(cls, sym, dim=None):
        return _new(cls, _symbol_converter(sym), _sympify(dim))

    symbol = property(lambda self: self.args[0])
    dimension = property(lambda self: self.args[1])

    def density(self, expr):
        return _st.ensemble_density(self, expr)

    def __call__(self, expr):
        return self.density(expr)


class GaussianEnsembleModel(RandomMatrixEnsembleModel):
    __slots__ = ()

    def joint_eigen_distribution(self):
        return _st.ensemble_joint_eigen(self)

    def level_spacing_distribution(self):
        return _st.ensemble_level_spacing(self)


class GaussianUnitaryEnsembleModel(GaussianEnsembleModel):
    __slots__ = ()
    normalization_constant = property(lambda self: _st.ensemble_normalization(self))


class GaussianOrthogonalEnsembleModel(GaussianEnsembleModel):
    __slots__ = ()
    normalization_constant = property(lambda self: _st.ensemble_normalization(self))


class GaussianSymplecticEnsembleModel(GaussianEnsembleModel):
    __slots__ = ()
    normalization_constant = property(lambda self: _st.ensemble_normalization(self))


class CircularEnsembleModel(RandomMatrixEnsembleModel):
    __slots__ = ()

    def joint_eigen_distribution(self):
        return _st.ensemble_joint_eigen(self)


class CircularUnitaryEnsembleModel(CircularEnsembleModel):
    __slots__ = ()


class CircularOrthogonalEnsembleModel(CircularEnsembleModel):
    __slots__ = ()


class CircularSymplecticEnsembleModel(CircularEnsembleModel):
    __slots__ = ()


GaussianEnsemble = _r._native_function("GaussianEnsemble", sys.modules[__name__])


GaussianUnitaryEnsemble = _r._native_function(
    "GaussianUnitaryEnsemble", sys.modules[__name__]
)


GaussianOrthogonalEnsemble = _r._native_function(
    "GaussianOrthogonalEnsemble", sys.modules[__name__]
)


GaussianSymplecticEnsemble = _r._native_function(
    "GaussianSymplecticEnsemble", sys.modules[__name__]
)


CircularEnsemble = _r._native_function("CircularEnsemble", sys.modules[__name__])


CircularUnitaryEnsemble = _r._native_function(
    "CircularUnitaryEnsemble", sys.modules[__name__]
)


CircularOrthogonalEnsemble = _r._native_function(
    "CircularOrthogonalEnsemble", sys.modules[__name__]
)


CircularSymplecticEnsemble = _r._native_function(
    "CircularSymplecticEnsemble", sys.modules[__name__]
)


joint_eigen_distribution = _r._native_function(
    "joint_eigen_distribution", sys.modules[__name__]
)


JointEigenDistribution = _r._native_function(
    "JointEigenDistribution", sys.modules[__name__]
)


level_spacing_distribution = _r._native_function(
    "level_spacing_distribution", sys.modules[__name__]
)


_r._register_more(
    {
        c.__name__: c
        for c in (
            RandomMatrixEnsembleModel,
            GaussianEnsembleModel,
            GaussianUnitaryEnsembleModel,
            GaussianOrthogonalEnsembleModel,
            GaussianSymplecticEnsembleModel,
            CircularEnsembleModel,
            CircularUnitaryEnsembleModel,
            CircularOrthogonalEnsembleModel,
            CircularSymplecticEnsembleModel,
        )
    }
)
