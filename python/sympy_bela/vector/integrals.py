"""Integrals of scalar and vector fields over parametric regions
(``ParametricIntegral``) and ``vector_integrate``."""

from sympy_bela.core import Basic, sympify

from ._glue import _r

__all__ = ["ParametricIntegral", "vector_integrate"]


class ParametricIntegral(Basic):
    """The integral of a scalar or vector field over a parametric region."""

    __slots__ = ()

    def __new__(cls, field, parametricregion):
        return _r._vec("parametric_integral", sympify(field), parametricregion)


def vector_integrate(field, *region):
    """The integral of a field over a region."""
    return _r._vec("vector_integrate", sympify(field), *region)
