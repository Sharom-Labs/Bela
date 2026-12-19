"""Functions for reordering operator expressions: shells over the Rust core
(``bela_physics::quantum::operatorordering``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.physics.quantum import boson as _boson  # noqa: F401 - registers BosonOp
from sympy_bela.physics.quantum import fermion as _fermion  # noqa: F401 - registers FermionOp

__all__ = ["normal_order", "normal_ordered_form"]


import sys as _sys

normal_order = _r._native_function("normal_order", _sys.modules[__name__])
normal_ordered_form = _r._native_function("normal_ordered_form", _sys.modules[__name__])
