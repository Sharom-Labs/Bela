"""Thin entry points for native vector utilities."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.sympy import Symbol as _Symbol

dynamicsymbols = _r._native_function("dynamicsymbols", _sys.modules[__name__])

dynamicsymbols._t = _Symbol("t")
dynamicsymbols._str = "'"


def express(expr, frame, frame2=None, variables=False):
    return _r._vector_express(expr, frame, frame2, variables)


def time_derivative(expr, frame, order=1):
    return _r._vector_time(expr, frame, order)


def dot(vec1, vec2):
    return _r._vector_product(vec1, vec2, "dot")


def cross(vec1, vec2):
    return _r._vector_product(vec1, vec2, "cross")


def outer(vec1, vec2):
    return _r._vector_product(vec1, vec2, "outer")


partial_velocity = _r._native_function("partial_velocity", _sys.modules[__name__])


get_motion_params = _r._native_function("get_motion_params", _sys.modules[__name__])


# SymPy's functions module exports the vector printing functions too.
from .printing import init_vprinting, vlatex, vpprint, vprint, vsprint

__all__ = [  # noqa: RUF022 - SymPy's order
    "cross",
    "dot",
    "express",
    "time_derivative",
    "outer",
    "kinematic_equations",
    "get_motion_params",
    "partial_velocity",
    "dynamicsymbols",
    "vprint",
    "vsprint",
    "vpprint",
    "vlatex",
    "init_vprinting",
]


# Shared-table operations (scaffolded by just/native/new_op.py).
kinematic_equations = _r._native_function("kinematic_equations", _sys.modules[__name__])
