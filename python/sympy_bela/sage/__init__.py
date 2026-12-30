"""Bela in SageMath, beside SymPy.

    import sympy_bela.sage
    sympy_bela.sage.enable()
    integrate(x^2*exp(-7*x), x, algorithm="bela")

Importing this module changes nothing in the session. It needs SageMath and
is not imported by ``import sympy_bela``. It never imports SymPy: objects of
the two libraries are not mixed.
"""

try:
    import sage.all as _sage_all  # noqa: F401
except ImportError as _error:
    raise ImportError(
        "sympy_bela.sage works only inside SageMath: start it with `sage`, "
        "`sage script.sage`, or `sage -python`"
    ) from _error

from sympy_bela.sage._algorithms import (
    algorithm_libraries,
    disable,
    enable,
    is_enabled,
)
from sympy_bela.sage._errors import ConversionError
from sympy_bela.sage._to_bela import to_bela
from sympy_bela.sage._to_sage import to_sage

__all__ = [
    "ConversionError",
    "algorithm_libraries",
    "disable",
    "enable",
    "is_enabled",
    "to_bela",
    "to_sage",
]
