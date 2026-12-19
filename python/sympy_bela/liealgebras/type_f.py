"""SymPy's ``sympy/liealgebras/type_f.py``: the exceptional Lie algebra F4."""

from __future__ import annotations

from sympy_bela.core.backend import Rational  # noqa: F401 (native positive_roots)
from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeF(Standard_Cartan):
    """
    This class contains the information about
    the exceptional Lie algebra F4.
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeF, "TypeF")
