"""Native reference-frame field calculus entry points."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

__all__ = [
    "curl",
    "divergence",
    "gradient",
    "is_conservative",
    "is_solenoidal",
    "scalar_potential",
    "scalar_potential_difference",
]


curl = _r._native_function("physics.vector.curl", _sys.modules[__name__])

divergence = _r._native_function("physics.vector.divergence", _sys.modules[__name__])

gradient = _r._native_function("physics.vector.gradient", _sys.modules[__name__])

is_conservative = _r._native_function(
    "physics.vector.is_conservative", _sys.modules[__name__]
)

is_solenoidal = _r._native_function(
    "physics.vector.is_solenoidal", _sys.modules[__name__]
)

scalar_potential = _r._native_function(
    "physics.vector.scalar_potential", _sys.modules[__name__]
)

scalar_potential_difference = _r._native_function(
    "physics.vector.scalar_potential_difference", _sys.modules[__name__]
)
