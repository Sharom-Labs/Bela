# Standard declarations from SymPy 1.14 (BSD-3-Clause).
# ruff: noqa: F401, I001, RUF022
"""
MKS unit system.

MKS stands for "meter, kilogram, second".
"""

from sympy_bela import _sympy_bela as _r
from sympy_bela.physics.units import UnitSystem
from sympy_bela.physics.units.definitions import (
    gravitational_constant,
    hertz,
    joule,
    newton,
    pascal,
    watt,
    speed_of_light,
    gram,
    kilogram,
    meter,
    second,
)
from sympy_bela.physics.units.definitions.dimension_definitions import (
    acceleration,
    action,
    energy,
    force,
    frequency,
    momentum,
    power,
    pressure,
    velocity,
    length,
    mass,
    time,
)
from sympy_bela.physics.units.prefixes import PREFIXES, _units_prefix_many, prefix_unit
from sympy_bela.physics.units.systems.length_weight_time import dimsys_length_weight_time

dims = (
    velocity,
    acceleration,
    momentum,
    force,
    energy,
    power,
    pressure,
    frequency,
    action,
)

units = [meter, gram, second, joule, newton, watt, pascal, hertz]
all_units = []

# Prefixes of units like gram, joule, newton etc get added using `prefix_unit`
# in the for loop, but the actual units have to be added manually.
all_units.extend([gram, joule, newton, watt, pascal, hertz])

all_units.extend(_units_prefix_many(units, PREFIXES))
u = hertz
all_units.extend([gravitational_constant, speed_of_light])

# unit system
MKS = UnitSystem(
    base_units=(meter, kilogram, second),
    units=all_units,
    name="MKS",
    dimension_system=dimsys_length_weight_time,
    derived_units={
        power: watt,
        time: second,
        pressure: pascal,
        length: meter,
        frequency: hertz,
        mass: kilogram,
        force: newton,
        energy: joule,
        velocity: meter / second,
        acceleration: meter / (second**2),
    },
)


__all__ = [
    "MKS",
    "units",
    "all_units",
    "dims",
]
