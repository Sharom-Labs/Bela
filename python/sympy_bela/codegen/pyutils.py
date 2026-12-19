"""SymPy's ``sympy.codegen.pyutils``: ``render_as_module``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.printing.pycode import PythonCodePrinter  # noqa: F401 - native printer binding

render_as_module = _r._native_function("render_as_module", _sys.modules[__name__])
