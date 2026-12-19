"""SymPy's ``sympy.codegen.cutils``: ``render_as_source_file``."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.printing.c import C99CodePrinter  # noqa: F401

render_as_source_file = _r._native_function(
    "render_as_source_file", _sys.modules[__name__]
)
