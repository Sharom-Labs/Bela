"""Vector calculus in 3-D, as ``sympy.vector``: coordinate systems
(Cartesian, curvilinear, located and oriented relative to each other),
base scalars and vectors, vectors and dyadics, points, the differential
operators, and integrals over parametric regions. The classes are native
nodes of the Rust core (``bela_vector``); these modules hold their
Python shells.
"""

from .coordsysrect import CoordSys3D
from .deloperator import Del
from .dyadic import BaseDyadic, Dyadic, DyadicAdd, DyadicMul, DyadicZero
from .functions import (
    directional_derivative,
    express,
    is_conservative,
    is_solenoidal,
    laplacian,
    matrix_to_vector,
    scalar_potential,
    scalar_potential_difference,
)
from .implicitregion import ImplicitRegion
from .integrals import ParametricIntegral, vector_integrate
from .kind import VectorKind
from .operators import Curl, Divergence, Gradient, Laplacian, curl, divergence, gradient
from .orienters import AxisOrienter, BodyOrienter, QuaternionOrienter, SpaceOrienter
from .parametricregion import ParametricRegion, parametric_region_list
from .point import Point
from .scalar import BaseScalar
from .vector import (
    BaseVector,
    Cross,
    Dot,
    Vector,
    VectorAdd,
    VectorMul,
    VectorZero,
    cross,
    dot,
)

# fmt: off
__all__ = [
    "AxisOrienter", "BaseDyadic", "BaseScalar", "BaseVector", "BodyOrienter",
    "CoordSys3D", "Cross", "Curl", "Del", "Divergence", "Dot", "Dyadic", "DyadicAdd",
    "DyadicMul", "DyadicZero", "Gradient", "ImplicitRegion", "Laplacian",
    "ParametricIntegral", "ParametricRegion", "Point", "QuaternionOrienter",
    "SpaceOrienter", "Vector", "VectorAdd", "VectorKind", "VectorMul", "VectorZero",
    "cross", "curl", "directional_derivative", "divergence", "dot", "express",
    "gradient", "is_conservative", "is_solenoidal", "laplacian", "matrix_to_vector",
    "parametric_region_list", "scalar_potential", "scalar_potential_difference",
    "vector_integrate",
]
# fmt: on
