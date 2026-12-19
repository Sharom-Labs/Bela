"""SymPy's ``sympy.codegen.futils``: ``render_as_module``."""

import sys as _sys
from itertools import chain  # noqa: F401

from sympy_bela import _sympy_bela as _r
from sympy_bela.codegen.fnodes import Module  # noqa: F401
from sympy_bela.core.symbol import Dummy  # noqa: F401
from sympy_bela.printing.fortran import FCodePrinter  # noqa: F401

render_as_module = _r._native_function(
    "codegen.futils.render_as_module", _sys.modules[__name__]
)
