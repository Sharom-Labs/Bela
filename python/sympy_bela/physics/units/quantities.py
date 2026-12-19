"""Atomic physical quantities, backed by the native unit family."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.expr import AtomicExpr

_units_quantity = _r._native_function("_units_quantity", _sys.modules[__name__])
_units_quantity_view = _r._native_function("_units_quantity_view", _sys.modules[__name__])
_units_quantity_is_prefixed = _r._native_function("_units_quantity_is_prefixed", _sys.modules[__name__])
_units_quantity_set_global = _r._native_function("_units_quantity_set_global", _sys.modules[__name__])
_units_quantity_eval_subs = _r._native_function("_units_quantity_eval_subs", _sys.modules[__name__])


class Quantity(AtomicExpr):
    is_commutative = True
    is_real = True
    is_number = False
    is_nonzero = True
    is_physical_constant = False
    _diff_wrt = True

    def __new__(
        cls,
        name,
        abbrev=None,
        latex_repr=None,
        pretty_unicode_repr=None,
        pretty_ascii_repr=None,
        mathml_presentation_repr=None,
        is_prefixed=False,
        **assumptions,
    ):
        cls._is_prefixed = is_prefixed
        return _units_quantity(
            cls,
            issubclass(cls, PhysicalConstant),
            name,
            abbrev,
            latex_repr,
            pretty_unicode_repr,
            pretty_ascii_repr,
            mathml_presentation_repr,
            is_prefixed,
        )

    def set_global_relative_scale_factor(self, scale_factor, reference_quantity):
        return _units_quantity_set_global(self, scale_factor, reference_quantity)

    name = _r.Base._arg0
    abbrev = _r.Base._arg1

    @property
    def dimension(self):
        return _units_quantity_view(self, "dimension")

    @property
    def scale_factor(self):
        return _units_quantity_view(self, "scale_factor")

    @property
    def is_prefixed(self):
        try:
            return self.__dict__["_is_prefixed"]
        except KeyError:  # an object the engine made: the flag it was made with
            return _units_quantity_is_prefixed(self)

    @property
    def _latex_repr(self):
        return _units_quantity_view(self, "latex_repr")

    @property
    def _unicode_repr(self):
        return _units_quantity_view(self, "unicode_repr")

    @property
    def _ascii_repr(self):
        return _units_quantity_view(self, "ascii_repr")

    @property
    def _mathml_repr(self):
        return _units_quantity_view(self, "mathml_repr")

    _name = name
    _abbrev = abbrev

    def _latex(self, printer):
        return _units_quantity_view(self, "latex")

    def _eval_is_positive(self):
        return True

    def _eval_is_constant(self):
        return True

    def _eval_Abs(self):
        return self

    def _eval_subs(self, old, new):
        return _units_quantity_eval_subs(self, old, new)

    def convert_to(self, other, unit_system="SI"):
        from .util import convert_to

        return convert_to(self, other, unit_system)


class PhysicalConstant(Quantity):
    is_physical_constant = True


_r._register_more({"Quantity": Quantity, "PhysicalConstant": PhysicalConstant})

_r._native_install(Quantity, "Quantity")
