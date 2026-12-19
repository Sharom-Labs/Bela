"""``CoordSys3D``, a coordinate system in 3-D space, located and oriented
relative to a parent system or given by transformation equations."""

from sympy_bela.core import Basic

from ._glue import _r, bind, kwmethod

_NAMES = " vector_names variable_names"


__all__ = ["CoordSys3D"]


class CoordSys3D(Basic):
    """A coordinate system in 3-D space: ``CoordSys3D('C')``, its base
    scalars ``C.x``, ``C.y``, ``C.z`` and base vectors ``C.i``, ``C.j``,
    ``C.k``.

    ``transformation`` gives the equations to the parent (a ``Lambda``, a
    pair of the variables and their images, or a callable), names a
    predefined system (``'cartesian'``, ``'spherical'``,
    ``'cylindrical'``) or is a pair of a rotation matrix and a location;
    otherwise ``location`` and ``rotation_matrix`` place the system
    relative to ``parent``. ``vector_names`` and ``variable_names`` name
    the base vectors and scalars.
    """

    __slots__ = ()

    def __new__(cls, name, transformation=None, parent=None, location=None,
                rotation_matrix=None, vector_names=None, variable_names=None):  # fmt: skip
        args = (transformation, parent, location, rotation_matrix)
        return _r._vec_coordsys(name, *args, vector_names, variable_names)

    def __getattr__(self, name):
        return _r._vec("attr", self, name)

    def __iter__(self):
        return iter(self.base_vectors())

    orient_new = kwmethod("orient_new", "name orienters * location" + _NAMES)

    @staticmethod
    def _check_orthogonality(equations):
        return _r._vec("_check_orthogonality", None, equations)

    @staticmethod
    def _rotation_trans_equations(matrix, equations):
        return _r._vec("_rotation_trans_equations", None, matrix, equations)


bind(
    CoordSys3D,
    "base_vectors base_scalars lame_coefficients transformation_to_parent "
    "transformation_from_parent transformation_from_parent_function "
    "rotation_matrix position_wrt _inverse_rotation_matrix "
    "_calculate_inv_trans_equations",
    "origin _origin _parent _root _name _vector_names _variable_names "
    "_transformation _parent_rotation_matrix",
)
_r._register_more({"CoordSys3D": CoordSys3D})

_r._native_install(CoordSys3D, "CoordSys3D")
