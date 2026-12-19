"""Classical-mechanics vector API."""

from .dyadic import Dyadic
from .frame import CoordinateSym, ReferenceFrame
from .functions import (
    cross,
    dot,
    dynamicsymbols,
    express,
    get_motion_params,
    kinematic_equations,
    outer,
    partial_velocity,
    time_derivative,
)
from .point import Point
from .vector import Vector

__all__ = [
    "CoordinateSym",
    "Dyadic",
    "Point",
    "ReferenceFrame",
    "Vector",
    "cross",
    "curl",
    "divergence",
    "dot",
    "dynamicsymbols",
    "express",
    "get_motion_params",
    "gradient",
    "init_vprinting",
    "is_conservative",
    "is_solenoidal",
    "kinematic_equations",
    "outer",
    "partial_velocity",
    "scalar_potential",
    "scalar_potential_difference",
    "time_derivative",
    "vlatex",
    "vpprint",
    "vprint",
    "vsprint",
    "vsstrrepr",
]

from sympy_bela.physics.vector.fieldfunctions import (
    curl,
    divergence,
    gradient,
    is_conservative,
    is_solenoidal,
    scalar_potential,
    scalar_potential_difference,
)
from sympy_bela.physics.vector.printing import (
    init_vprinting,
    vlatex,
    vpprint,
    vprint,
    vsprint,
    vsstrrepr,
)
