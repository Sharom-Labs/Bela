"""The Euler-Lagrange equations of a Lagrangian
(``sympy.calculus.euler``); the equations are derived in Rust."""

import sys

import sympy_bela._sympy_bela as _r

euler_equations = _r._native_function("euler_equations", sys.modules[__name__])

__all__ = ["euler_equations"]
