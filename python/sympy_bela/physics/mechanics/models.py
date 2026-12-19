"""Shared mechanics model construction operations."""

import sys as _sys

from sympy_bela import _sympy_bela as _r

multi_mass_spring_damper = _r._native_function(
    "multi_mass_spring_damper", _sys.modules[__name__]
)
n_link_pendulum_on_cart = _r._native_function(
    "n_link_pendulum_on_cart", _sys.modules[__name__]
)
