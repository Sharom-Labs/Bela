"""``TensorflowPrinter`` and ``tensorflow_code``. The printer is Rust
(``bela_printing::code::python::tensor``); this is its class.
"""

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.pycode import AbstractPythonCodePrinter

__all__ = ["TensorflowPrinter", "tensorflow_code"]


class TensorflowPrinter(AbstractPythonCodePrinter):
    """Tensorflow printer which handles vectorized piecewise functions,
    logical operators, max/min, and relational operators."""


_r._install_print_methods(TensorflowPrinter, "tensorflow")


# Shared-table entrypoint.
import sys as _sys

tensorflow_code = _r._native_function("tensorflow_code", _sys.modules[__name__])
