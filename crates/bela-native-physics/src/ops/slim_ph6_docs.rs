//! Source docstrings for PH6 descriptors absent from the compiled doc tables.

pub const CENTER_OF_MASS: &str = r####"
Returns the position vector from the given point to the center of mass
of the given bodies(particles or rigidbodies).

Example
=======

>>> from sympy import symbols, S
>>> from sympy.physics.vector import Point
>>> from sympy.physics.mechanics import Particle, ReferenceFrame, RigidBody, outer
>>> from sympy.physics.mechanics.functions import center_of_mass
>>> a = ReferenceFrame('a')
>>> m = symbols('m', real=True)
>>> p1 = Particle('p1', Point('p1_pt'), S(1))
>>> p2 = Particle('p2', Point('p2_pt'), S(2))
>>> p3 = Particle('p3', Point('p3_pt'), S(3))
>>> p4 = Particle('p4', Point('p4_pt'), m)
>>> b_f = ReferenceFrame('b_f')
>>> b_cm = Point('b_cm')
>>> mb = symbols('mb')
>>> b = RigidBody('b', b_cm, b_f, mb, (outer(b_f.x, b_f.x), b_cm))
>>> p2.point.set_pos(p1.point, a.x)
>>> p3.point.set_pos(p1.point, a.x + a.y)
>>> p4.point.set_pos(p1.point, a.y)
>>> b.masscenter.set_pos(p1.point, a.y + a.z)
>>> point_o=Point('o')
>>> point_o.set_pos(p1.point, center_of_mass(p1.point, p1, p2, p3, p4, b))
>>> expr = 5/(m + mb + 6)*a.x + (m + mb + 3)/(m + mb + 6)*a.y + mb/(m + mb + 6)*a.z
>>> point_o.pos_from(p1.point)
5/(m + mb + 6)*a.x + (m + mb + 3)/(m + mb + 6)*a.y + mb/(m + mb + 6)*a.z

"####;

pub const KANE_VECTORS: &str = r####"Initialize the coordinate and speed vectors."####;

pub const KANE_KINDIFF: &str = r####"Initialize the kinematic differential equation matrices.

Parameters
==========
kdeqs : sequence of sympy expressions
    Kinematic differential equations in the form of f(u,q',q,t) where
    f() = 0. The equations have to be linear in the time-derivatives of
    the generalized coordinates and in the generalized speeds.

"####;

pub const KANE_CONSTRAINTS: &str = r####"Initializes constraint matrices."####;

pub const KANE_FR: &str = r####"Form the generalized active force."####;

pub const KANE_FRSTAR: &str = r####"Form the generalized inertia force."####;

pub const LINEARIZER_PERMUTATIONS: &str = r####"Form the permutation matrices Pq and Pu."####;

pub const LINEARIZER_BLOCKS: &str = r####"Form the block matrices for composing M, A, and B."####;

pub const LINEARIZER_COEFFICIENTS: &str =
    r####"Form the coefficient matrices C_0, C_1, and C_2."####;

pub const PERMUTATION_MATRIX: &str = r####"Compute the permutation matrix to change order of
orig_vec into order of per_vec.

Parameters
==========

orig_vec : array_like
    Symbols in original ordering.
per_vec : array_like
    Symbols in new ordering.

Returns
=======

p_matrix : Matrix
    Permutation matrix such that orig_vec == (p_matrix * per_vec).
"####;

pub const SYSTEM_OBJECTS: &str = r####"Helper to convert passed objects to a list."####;

pub const SYSTEM_CHECK: &str = r####"Helper to check the objects that are being added to the system.

Explanation
===========
This method checks that the objects that are being added to the system
are of the correct type and have not already been added. If any of the
objects are not of the correct type or have already been added, then
an error is raised.

Parameters
==========
objects : iterable
    The objects that would be added to the system.
obj_lst : list
    The list of objects that are already in the system.
expected_type : type
    The type that the objects should be.
obj_name : str
    The name of the category of objects. This string is used to
    formulate the error message for the user.
type_name : str
    The name of the type that the objects should be. This string is used
    to formulate the error message for the user.

"####;

pub const SYSTEM_COORDINATES: &str = r####"Helper to parse coordinates and speeds."####;

pub const SYSTEM_EXPRESSIONS: &str = r####"Helper to parse expressions like constraints."####;
