"""``LambdaPrinter``, ``NumExprPrinter``, ``IntervalPrinter`` and
``lambdarepr``. The printers are Rust
(``bela_printing::code::python``); these are their classes.
"""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.printing.numpy import NumPyPrinter
from sympy_bela.printing.pycode import MpmathPrinter, PythonCodePrinter

__all__ = [
    "IntervalPrinter",
    "LambdaPrinter",
    "MpmathPrinter",
    "NumPyPrinter",
    "PythonCodePrinter",
    "lambdarepr",
]


_known_tables = _r._native_function("_slim_pr1_known_tables", _sys.modules[__name__])


class LambdaPrinter(PythonCodePrinter):
    """Converts expressions into strings that can be used by lambdify."""


class NumExprPrinter(LambdaPrinter):
    # functions not appearing in this dict will raise a TypeError
    _numexpr_functions = _known_tables("numexpr")[0]

    module = "numexpr"


class IntervalPrinter(MpmathPrinter, LambdaPrinter):
    """Use ``lambda`` printer but print numbers as ``mpi`` intervals."""


for _cls, _kind in [
    (LambdaPrinter, "lambda"),
    (NumExprPrinter, "numexpr"),
    (IntervalPrinter, "interval"),
]:
    _r._install_print_methods(_cls, _kind)


# Shared-table operations (scaffolded by just/native/new_op.py).

lambdarepr = _r._native_function("lambdarepr", _sys.modules[__name__])
