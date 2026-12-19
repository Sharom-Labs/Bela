"""Newton code AST generation through the shared native operation table."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.codegen.ast import (  # noqa: F401
    AddAugmentedAssignment,
    Assignment,
    CodeBlock,
    Declaration,
    FunctionDefinition,
    Pointer,
    Print,
    Return,
    Scope,
    Variable,
    While,
    break_,
    real,
)
from sympy_bela.codegen.cfunctions import isnan  # noqa: F401
from sympy_bela.core.containers import Tuple
from sympy_bela.core.numbers import oo  # noqa: F401
from sympy_bela.core.relational import Gt, Lt  # noqa: F401
from sympy_bela.core.symbol import Dummy, Symbol  # noqa: F401
from sympy_bela.functions.elementary.complexes import Abs  # noqa: F401
from sympy_bela.functions.elementary.miscellaneous import Max, Min  # noqa: F401
from sympy_bela.logic.boolalg import And  # noqa: F401

# Preserve the source callable default for introspection and explicit callback
# arguments. The shared Rust kernel evaluates an omitted default natively.
_default_delta_fn = lambda e, x: -e / e.diff(x)
_default_attrs = Tuple()


def _symbol_of(arg):
    if isinstance(arg, Declaration):
        arg = arg.variable.symbol
    elif isinstance(arg, Variable):
        arg = arg.symbol
    return arg


newtons_method_function = _r._native_function(
    "newtons_method_function", _sys.modules[__name__]
)
newtons_method = _r._native_function("newtons_method", _sys.modules[__name__])
