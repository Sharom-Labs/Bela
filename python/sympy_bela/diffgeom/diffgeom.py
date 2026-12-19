"""``sympy.diffgeom.diffgeom`` exports, loaded by logical family on demand.

Constructing a manifold does not require registering every field class or
loading tensor arrays. Field operations load their own family when needed.
"""

from importlib import import_module as _import_module

from sympy_bela.core import Add, Mul, Pow  # noqa: F401 - source module globals

_FIELD_EXPORTS = [
    "BaseCovarDerivativeOp",
    "BaseScalarField",
    "BaseVectorField",
    "Commutator",
    "CovarDerivativeOp",
    "Differential",
    "LieDerivative",
    "TensorProduct",
    "WedgeProduct",
    "_find_coords",
    "contravariant_order",
    "covariant_order",
    "intcurve_diffequ",
    "intcurve_series",
    "metric_to_Christoffel_1st",
    "metric_to_Christoffel_2nd",
    "metric_to_Ricci_components",
    "metric_to_Riemann_components",
    "twoform_to_matrix",
    "vectors_in_basis",
]
_MANIFOLD_EXPORTS = [
    "CoordSystem",
    "CoordinateSymbol",
    "Manifold",
    "Patch",
    "Point",
    "dummyfy",
]
_EXPORTS = (
    dict.fromkeys(_FIELD_EXPORTS, "fields")
    | dict.fromkeys(_MANIFOLD_EXPORTS, "manifold")
    | dict.fromkeys(("_deprecated_list", "_deprecated_dict"), "_base")
    | dict.fromkeys(
        (
            "Matrix",
            "Function",
            "factorial",
            "diff",
            "simplify",
            "ImmutableDenseNDimArray",
            "permutations",
            "Permutation",
        ),
        "fields",
    )
)
__all__ = list(_FIELD_EXPORTS + _MANIFOLD_EXPORTS)


def __getattr__(name):
    if name not in _EXPORTS:
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
    value = getattr(_import_module("." + _EXPORTS[name], __package__), name)
    globals()[name] = value
    return value


def __dir__():
    return sorted(set(globals()) | set(_EXPORTS))


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

dummyfy = _r._native_function("dummyfy", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
vectors_in_basis = _r._native_function("vectors_in_basis", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
intcurve_series = _r._native_function("intcurve_series", _sys.modules[__name__])
intcurve_diffequ = _r._native_function("intcurve_diffequ", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
metric_to_Christoffel_1st = _r._native_function(
    "metric_to_Christoffel_1st", _sys.modules[__name__]
)
metric_to_Christoffel_2nd = _r._native_function(
    "metric_to_Christoffel_2nd", _sys.modules[__name__]
)
metric_to_Ricci_components = _r._native_function(
    "metric_to_Ricci_components", _sys.modules[__name__]
)
metric_to_Riemann_components = _r._native_function(
    "metric_to_Riemann_components", _sys.modules[__name__]
)
twoform_to_matrix = _r._native_function("twoform_to_matrix", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
_find_coords = _r._native_function("_find_coords", _sys.modules[__name__])
