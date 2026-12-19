"""Transverse waves: a class shell over native Rust formulas."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import Expr
from sympy_bela.core.singleton import S
from sympy_bela.core.symbol import Symbol
from sympy_bela.physics.units import meter, second, speed_of_light
from sympy_bela.printing import sstr

__all__ = ["TWave"]

c = speed_of_light.convert_to(meter / second)
_n = Symbol("n")


def _property(name):
    return property(lambda self: _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave." + name, (self, c)))


class TWave(Expr):
    def __new__(cls, amplitude, frequency=None, phase=S.Zero, time_period=None, n=_n):
        args = _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave", (amplitude, frequency, phase, time_period, n))
        return Basic.__new__(cls, *args)

    amplitude = property(lambda self: self.args[0])
    frequency = property(lambda self: self.args[1])
    phase = property(lambda self: self.args[2])
    time_period = property(lambda self: self.args[3])
    n = property(lambda self: self.args[4])
    wavelength = _property("wavelength")
    speed = _property("speed")
    angular_velocity = _property("angular_velocity")
    wavenumber = _property("wavenumber")

    def __str__(self):
        return type(self).__name__ + sstr(self.args)

    __repr__ = __str__

    def __add__(self, other):
        if not isinstance(other, TWave):
            raise TypeError(
                type(other).__name__ + " and TWave objects cannot be added."
            )
        return TWave(*_r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.add", (self, other, c)))

    def __mul__(self, other):
        return TWave(*_r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.scale", (self, other)))

    def __sub__(self, other):
        return self.__add__(-1 * other)

    def __neg__(self):
        return self.__mul__(-1)

    def __radd__(self, other):
        return self.__add__(other)

    def __rmul__(self, other):
        return self.__mul__(other)

    def __rsub__(self, other):
        return (-self).__radd__(other)

    def _eval_rewrite_as_sin(self, *args, **kwargs):
        return _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.rewrite", ("sin", self, c))

    def _eval_rewrite_as_cos(self, *args, **kwargs):
        return _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.rewrite", ("cos", self, c))

    def _eval_rewrite_as_pde(self, *args, **kwargs):
        return _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.rewrite", ("pde", self, c))

    def _eval_rewrite_as_exp(self, *args, **kwargs):
        return _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("twave.rewrite", ("exp", self, c))
