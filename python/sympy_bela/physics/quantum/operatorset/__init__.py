"""The eigenstates of operators and the operators of eigenstates: shells
over the Rust core (``bela_physics::quantum::operatorset``)."""

import sympy_bela._sympy_bela as _r

# The classes of the mapping are registered with the core.
from sympy_bela.physics.quantum import cartesian as _cartesian  # noqa: F401
from sympy_bela.physics.quantum import spin as _spin  # noqa: F401

__all__ = ["operators_to_state", "state_to_operators"]


import sys as _sys

operators_to_state = _r._native_function("operators_to_state", _sys.modules[__name__])
state_to_operators = _r._native_function("state_to_operators", _sys.modules[__name__])
