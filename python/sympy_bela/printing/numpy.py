"""The array code printers: ``NumPyPrinter``, ``SciPyPrinter``,
``CuPyPrinter`` and ``JaxPrinter``. The printers are Rust
(``bela_printing::code::python::numpy``); these are their classes.
"""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.pycode import PythonCodePrinter

__all__ = ["CuPyPrinter", "JaxPrinter", "NumPyPrinter", "SciPyPrinter"]

_known_tables = _r._native_function("_slim_pr1_known_tables", _sys.modules[__name__])
_numpy_known_functions, _numpy_known_constants = _known_tables("numpy")
_scipy_known_functions, _scipy_known_constants = _known_tables("scipy")
_cupy_known_functions, _cupy_known_constants = _known_tables("cupy")
_jax_known_functions, _jax_known_constants = _known_tables("jax")


class NumPyPrinter(PythonCodePrinter):
    """NumPy printer which handles vectorized piecewise functions, logical
    operators, etc."""


class SciPyPrinter(NumPyPrinter):
    pass


class CuPyPrinter(NumPyPrinter):
    """CuPy printer which handles vectorized piecewise functions, logical
    operators, etc."""


class JaxPrinter(NumPyPrinter):
    """JAX printer which handles vectorized piecewise functions, logical
    operators, etc."""


for _cls, _kind in [
    (NumPyPrinter, "numpy"),
    (SciPyPrinter, "scipy"),
    (CuPyPrinter, "cupy"),
    (JaxPrinter, "jax"),
]:
    _r._install_print_methods(_cls, _kind)
