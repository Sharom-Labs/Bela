"""Optical media: class shells over native Rust formulas."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.core.basic import Basic
from sympy_bela.core.symbol import Str
from sympy_bela.physics.units import ampere, e0, kilogram, meter, second, speed_of_light, u0

__all__ = ["Medium"]

c = speed_of_light.convert_to(meter / second)
_e0mksa = e0.convert_to(ampere**2 * second**4 / (kilogram * meter**3))
_u0mksa = u0.convert_to(meter * kilogram / (ampere**2 * second**2))


def _property(name):
    return property(
        lambda self: _r._native_function("_slim_ph1_optics", _sys.modules[__name__])(
            "medium.property", (name, self, isinstance(self, MediumPP), c)
        )
    )


class Medium(Basic):
    def __new__(cls, name, permittivity=None, permeability=None, n=None):
        if not isinstance(name, Str):
            name = Str(name)
        args = (permittivity, permeability, n, c, _e0mksa, _u0mksa)
        pp, values = _r._native_function("_slim_ph1_optics", _sys.modules[__name__])("medium", args)
        return (MediumPP if pp else MediumN)(name, *values)

    name = property(lambda self: self.args[0])
    speed = _property("speed")
    refractive_index = _property("refractive_index")


class MediumN(Medium):
    def __new__(cls, name, n):
        return Basic.__new__(cls, name, n)

    n = property(lambda self: self.args[1])


class MediumPP(Medium):
    def __new__(cls, name, permittivity, permeability):
        return Basic.__new__(cls, name, permittivity, permeability)

    intrinsic_impedance = _property("intrinsic_impedance")
    permittivity = property(lambda self: self.args[1])
    permeability = property(lambda self: self.args[2])
    n = _property("n")
