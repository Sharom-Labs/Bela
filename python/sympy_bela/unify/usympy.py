"""Unification of expressions (``sympy.unify.usympy``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.unify.core import Compound as Compound  # noqa: PLC0414 - live source global

mk_matchtype = _r._native_function("unify.mk_matchtype", _sys.modules[__name__])

sympy_associative = _r._native_function("unify.sympy_associative", _sys.modules[__name__])
sympy_commutative = _r._native_function("unify.sympy_commutative", _sys.modules[__name__])
is_associative = _r._native_function("unify.is_associative", _sys.modules[__name__])
is_commutative = _r._native_function("unify.is_commutative", _sys.modules[__name__])
deconstruct = _r._native_function("unify.deconstruct", _sys.modules[__name__])
construct = _r._native_function("unify.construct", _sys.modules[__name__])
rebuild = _r._native_function("unify.rebuild", _sys.modules[__name__])
unify = _r._native_function("unify.usympy.unify", _sys.modules[__name__])
