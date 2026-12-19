"""Classical mechanics API (native vector prerequisites and utilities)."""

from sympy_bela.physics import vector
from sympy_bela.physics.vector import (
    CoordinateSym,
    Dyadic,
    Point,
    ReferenceFrame,
    Vector,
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

from .functions import (
    Lagrangian,
    angular_momentum,
    find_dynamicsymbols,
    kinetic_energy,
    linear_momentum,
    mechanics_printing,
    mlatex,
    mpprint,
    mprint,
    msprint,
    msubs,
    potential_energy,
)
from .inertia import Inertia, inertia, inertia_of_point_mass
from .particle import Particle
from .rigidbody import RigidBody

__all__ = [
    "ActuatorBase",
    "Body",
    "CoordinateSym",
    "CoulombKineticFriction",
    "CylindricalJoint",
    "DuffingSpring",
    "Dyadic",
    "Force",
    "ForceActuator",
    "Inertia",
    "JointsMethod",
    "KanesMethod",
    "LagrangesMethod",
    "Lagrangian",
    "LinearDamper",
    "LinearPathway",
    "LinearSpring",
    "Linearizer",
    "ObstacleSetPathway",
    "Particle",
    "PathwayBase",
    "PinJoint",
    "PlanarJoint",
    "Point",
    "PrismaticJoint",
    "ReferenceFrame",
    "RigidBody",
    "SphericalJoint",
    "SymbolicSystem",
    "System",
    "Torque",
    "TorqueActuator",
    "Vector",
    "WeldJoint",
    "WrappingCylinder",
    "WrappingGeometryBase",
    "WrappingPathway",
    "WrappingSphere",
    "angular_momentum",
    "cross",
    "curl",
    "divergence",
    "dot",
    "dynamicsymbols",
    "express",
    "find_dynamicsymbols",
    "get_motion_params",
    "gradient",
    "inertia",
    "inertia_of_point_mass",
    "init_vprinting",
    "is_conservative",
    "is_solenoidal",
    "kinematic_equations",
    "kinetic_energy",
    "linear_momentum",
    "mechanics_printing",
    "mlatex",
    "mpprint",
    "mprint",
    "msprint",
    "msubs",
    "outer",
    "partial_velocity",
    "potential_energy",
    "scalar_potential",
    "scalar_potential_difference",
    "time_derivative",
    "vector",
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

from .actuator import (
    ActuatorBase,
    CoulombKineticFriction,
    DuffingSpring,
    ForceActuator,
    LinearDamper,
    LinearSpring,
    TorqueActuator,
)
from .body import Body
from .joint import (
    CylindricalJoint,
    PinJoint,
    PlanarJoint,
    PrismaticJoint,
    SphericalJoint,
    WeldJoint,
)
from .jointsmethod import JointsMethod
from .kane import KanesMethod
from .lagrange import LagrangesMethod
from .linearize import Linearizer
from .loads import Force, Torque
from .pathway import LinearPathway, ObstacleSetPathway, PathwayBase, WrappingPathway
from .system import SymbolicSystem, System
from .wrapping_geometry import WrappingCylinder, WrappingGeometryBase, WrappingSphere
