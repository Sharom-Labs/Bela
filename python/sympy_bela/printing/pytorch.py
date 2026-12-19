"""``TorchPrinter`` and ``torch_code``. The printer is Rust
(``bela_printing::code::python::tensor``); this is its class.
"""

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.pycode import AbstractPythonCodePrinter

__all__ = ["TorchPrinter", "torch_code"]


class TorchPrinter(AbstractPythonCodePrinter):
    pass


_r._install_print_methods(TorchPrinter, "torch")


# Shared-table entrypoint.
import sys as _sys

torch_code = _r._native_function("torch_code", _sys.modules[__name__])
