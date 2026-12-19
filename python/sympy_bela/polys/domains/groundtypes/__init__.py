"""The part of SymPy's ``sympy.polys.domains.groundtypes`` that bela has:
the SymPy counterparts of the ground types, and integer helpers."""

from math import gcd as python_gcd

from sympy_bela.core.intfunc import igcdex as python_gcdex
from sympy_bela.core.intfunc import ilcm as python_lcm
from sympy_bela.core.numbers import Float as SymPyReal
from sympy_bela.core.numbers import Integer as SymPyInteger
from sympy_bela.core.numbers import Rational as SymPyRational
from sympy_bela.external.ntheory import factorial
from sympy_bela.polys.domains.pythonrational import PythonRational

PythonInteger = int
PythonReal = float
PythonComplex = complex


class _GMPYInteger:
    pass


class _GMPYRational:
    pass


GMPYInteger = _GMPYInteger
GMPYRational = _GMPYRational
gmpy_numer = gmpy_denom = gmpy_gcdex = gmpy_gcd = gmpy_lcm = gmpy_qdiv = None


__all__ = [
    "GMPYInteger",
    "GMPYRational",
    "PythonComplex",
    "PythonInteger",
    "PythonRational",
    "PythonReal",
    "SymPyInteger",
    "SymPyRational",
    "SymPyReal",
    "factorial",
    "gmpy_denom",
    "gmpy_gcd",
    "gmpy_gcdex",
    "gmpy_lcm",
    "gmpy_numer",
    "gmpy_qdiv",
    "python_gcd",
    "python_gcdex",
    "python_lcm",
]


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(_GMPYInteger, "_GMPYInteger")
_r._native_install(_GMPYRational, "_GMPYRational")
