"""Native physical dimensions (SymPy's physics.units.dimensions)."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import Expr

from ._state import field as _field

_units_dimension_system = _r._native_function("_units_dimension_system", _sys.modules[__name__])
_units_dimension_system_property = _r._native_function("_units_dimension_system_property", _sys.modules[__name__])
_units_dimension_from_dependencies = _r._native_function("_units_dimension_from_dependencies", _sys.modules[__name__])


class _QuantityMapper:
    _quantity_scale_factors_global = {}  # noqa: RUF012 - source class state
    _quantity_dimensional_equivalence_map_global = {}  # noqa: RUF012 - source class state
    _quantity_dimension_global = {}  # noqa: RUF012 - source class state


class Dimension(Expr):
    __slots__ = ()
    _op_priority = 13.0
    _dimensional_dependencies = {}  # noqa: RUF012 - source class-level registry
    is_commutative = True
    is_number = False
    is_positive = True
    is_real = True

    def __new__(cls, name, symbol=None):
        return _r._units_dimension(name, symbol)

    @property
    def name(self):
        return self.args[0]

    @property
    def symbol(self):
        return _r._units_dimension_symbol(self)

    _name = name
    _symbol = symbol

    @classmethod
    def _from_dimensional_dependencies(cls, dependencies):
        return _units_dimension_from_dependencies(dependencies)

    def __neg__(self):
        return _r._units_dimension_binary("neg", self, None)

    def __add__(self, other):
        return _r._units_dimension_binary("add", self, other)

    __radd__ = __add__
    __sub__ = __add__
    __rsub__ = __add__

    def __pow__(self, other):
        return self._eval_power(other)

    def _eval_power(self, other):
        return _r._units_dimension_binary("pow", self, other)

    def __mul__(self, other):
        return _r._units_dimension_binary("mul", self, other)

    __rmul__ = __mul__

    def __truediv__(self, other):
        return _r._units_dimension_binary("div", self, other)

    def __rtruediv__(self, other):
        return _r._units_dimension_binary("rdiv", self, other)


class DimensionSystem(Basic, _QuantityMapper):
    _shared_state = _field("DimensionSystem", "_shared_state")
    _quantity_dimension_map = _field("DimensionSystem", "_quantity_dimension_map")
    _quantity_scale_factors = _field("DimensionSystem", "_quantity_scale_factors")

    def __new__(cls, base_dims, derived_dims=(), dimensional_dependencies={}):  # noqa: B006 - source signature
        return _units_dimension_system(
            base_dims, derived_dims, dimensional_dependencies
        )

    def __init__(self, *args, **kwargs):
        self._quantity_dimension_map = {}
        self._quantity_scale_factors = {}

    @property
    def base_dims(self):
        return self.args[0]

    @property
    def derived_dims(self):
        return self.args[1]

    @property
    def dimensional_dependencies(self):
        return self.args[2]

    @property
    def list_can_dims(self):
        return _units_dimension_system_property(self, "list_can_dims")

    @property
    def inv_can_transf_matrix(self):
        return _units_dimension_system_property(self, "inv_can_transf_matrix")

    @property
    def can_transf_matrix(self):
        return _units_dimension_system_property(self, "can_transf_matrix")

    @property
    def dim(self):
        return _units_dimension_system_property(self, "dim")

    @property
    def is_consistent(self):
        return _units_dimension_system_property(self, "is_consistent")


_r._register_more({"Dimension": Dimension, "DimensionSystem": DimensionSystem})

_r._native_install(Dimension, "Dimension")
_dimension_system_native_constructor = (
    DimensionSystem,
    DimensionSystem.__new__,
    DimensionSystem.__init__,
)

_r._native_install(DimensionSystem, "DimensionSystem")


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(_QuantityMapper, "_QuantityMapper")
