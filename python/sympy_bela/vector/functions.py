"""Functions of fields: ``express`` in another system, matrices to
vectors, conservative and solenoidal fields, scalar potentials,
directional derivatives, the Laplacian and Gram-Schmidt
orthogonalization."""

from ._glue import _r

__all__ = [
    "directional_derivative",
    "express",
    "is_conservative",
    "is_solenoidal",
    "laplacian",
    "matrix_to_vector",
    "orthogonalize",
    "scalar_potential",
    "scalar_potential_difference",
]


import sys as _sys

express = _r._native_function("vector.express", _sys.modules[__name__])
is_solenoidal = _r._native_function("vector.is_solenoidal", _sys.modules[__name__])
is_conservative = _r._native_function("vector.is_conservative", _sys.modules[__name__])
scalar_potential = _r._native_function(
    "vector.scalar_potential", _sys.modules[__name__]
)
laplacian = _r._native_function("vector.laplacian", _sys.modules[__name__])
scalar_potential_difference = _r._native_function(
    "vector.scalar_potential_difference", _sys.modules[__name__]
)
directional_derivative = _r._native_function(
    "vector.directional_derivative", _sys.modules[__name__]
)
matrix_to_vector = _r._native_function(
    "vector.matrix_to_vector", _sys.modules[__name__]
)
orthogonalize = _r._native_function("vector.orthogonalize", _sys.modules[__name__])
