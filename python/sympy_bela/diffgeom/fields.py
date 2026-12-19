"""Fields and the operations on them (base fields, commutators,
differentials, tensor and wedge products, Lie and covariant derivatives),
and the module's functions: shells over ``bela_core::diffgeom``."""

import sys as _sys
from itertools import permutations  # noqa: F401 - source module primitive

import sympy_bela._sympy_bela as _r
from sympy_bela.combinatorics import Permutation  # noqa: F401 - source module global
from sympy_bela.core import Expr, Function  # noqa: F401 - source module globals
from sympy_bela.matrices import Matrix  # noqa: F401 - source module global
from sympy_bela.sympy import diff, factorial, simplify  # noqa: F401 - source module globals
from sympy_bela.tensor.array import ImmutableDenseNDimArray

from ._base import _DG, _arg, _new, _str
from ._legacy import call as _native_call

Array = ImmutableDenseNDimArray

__all__ = ["BaseCovarDerivativeOp", "BaseScalarField", "BaseVectorField", "Commutator", "CovarDerivativeOp", "Differential", "LieDerivative", "TensorProduct", "WedgeProduct", "_find_coords", "contravariant_order", "covariant_order", "intcurve_diffequ", "intcurve_series", "metric_to_Christoffel_1st", "metric_to_Christoffel_2nd", "metric_to_Ricci_components", "metric_to_Riemann_components", "twoform_to_matrix", "vectors_in_basis"]  # fmt: skip


class _Field(_DG, Expr):
    """A callable field: ``f(*args)`` is computed by the Rust core."""

    def __new__(cls, *args, **kwargs):
        return _new(cls, *args)

    def __call__(self, *args):
        return _native_call(self, args)


class _CoordField(_Field):
    def __new__(cls, coord_sys, index, **kwargs):
        return _new(cls, coord_sys, index)

    coord_sys = _arg(0)
    index = _arg(1)
    patch = property(lambda self: self.coord_sys.patch)
    manifold = property(lambda self: self.coord_sys.manifold)
    dim = property(lambda self: self.manifold.dim)
    _sympystr = _str


class BaseScalarField(_CoordField):
    """The field of coordinate ``index`` of ``coord_sys``: a point to its
    coordinate."""

    is_commutative = True
    # Its arguments hold symbols, but the field has none.
    free_symbols = property(lambda self: set())


class BaseVectorField(_CoordField):
    """The derivative along coordinate ``index`` of ``coord_sys``."""

    is_commutative = False


class Commutator(_Field):
    """The commutator ``[v1, v2]`` of two vector fields."""

    v1 = _arg(0)
    v2 = _arg(1)


class Differential(_Field):
    """The differential (exterior derivative) of a form field."""

    is_commutative = False
    form_field = _arg(0)
    _sympystr = _str


class TensorProduct(_Field):
    """The tensor product of fields, scalar factors pulled out."""


class WedgeProduct(TensorProduct):
    """The wedge product of forms: the antisymmetrized tensor product."""


class LieDerivative(_Field):
    """The Lie derivative of a field along a vector field."""

    v_field = _arg(0)
    expr = _arg(1)


class BaseCovarDerivativeOp(_Field):
    """The covariant derivative along base vector ``index`` of
    ``coord_sys``, for the Christoffel symbols ``christoffel``."""

    coord_sys = _arg(0)
    index = _arg(1)
    christoffel = _arg(2)


class CovarDerivativeOp(_Field):
    """The covariant derivative along the vector field ``wrt``."""

    wrt = _arg(0)
    christoffel = _arg(1)


contravariant_order = _r._native_function("contravariant_order", _sys.modules[__name__])
covariant_order = _r._native_function("covariant_order", _sys.modules[__name__])


_find_coords = _r._native_function("_find_coords", _sys.modules[__name__])


vectors_in_basis = _r._native_function("vectors_in_basis", _sys.modules[__name__])


intcurve_series = _r._native_function("intcurve_series", _sys.modules[__name__])
intcurve_diffequ = _r._native_function("intcurve_diffequ", _sys.modules[__name__])


twoform_to_matrix = _r._native_function("twoform_to_matrix", _sys.modules[__name__])
metric_to_Christoffel_1st = _r._native_function(
    "metric_to_Christoffel_1st", _sys.modules[__name__]
)
metric_to_Christoffel_2nd = _r._native_function(
    "metric_to_Christoffel_2nd", _sys.modules[__name__]
)
metric_to_Riemann_components = _r._native_function(
    "metric_to_Riemann_components", _sys.modules[__name__]
)
metric_to_Ricci_components = _r._native_function(
    "metric_to_Ricci_components", _sys.modules[__name__]
)


_r._native_install(BaseScalarField, "BaseScalarField")
_r._native_install(BaseVectorField, "BaseVectorField")
_r._native_install(Differential, "Differential")
_r._native_install(TensorProduct, "DiffgeomTensorProduct")
_r._native_install(WedgeProduct, "WedgeProduct")
_r._native_install(Commutator, "Commutator")
_r._native_install(LieDerivative, "LieDerivative")
_r._native_install(BaseCovarDerivativeOp, "BaseCovarDerivativeOp")
_r._native_install(CovarDerivativeOp, "CovarDerivativeOp")
