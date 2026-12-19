"""SymPy's ``sympy/liealgebras/type_e.py``: the exceptional Lie algebras E6, E7 and E8."""

from __future__ import annotations

import itertools  # noqa: F401 (live binding read by native positive_roots)

from sympy_bela.core.backend import Rational  # noqa: F401 (native positive_roots)
from sympy_bela.core.singleton import S  # noqa: F401 (native positive_roots)
from sympy_bela.liealgebras.cartan_type import Standard_Cartan


class TypeE(Standard_Cartan):
    """
    This class contains the information about
    the exceptional Lie algebras E6, E7 and E8.
    """


import sympy_bela._sympy_bela as _r

_r._native_install(TypeE, "TypeE")
