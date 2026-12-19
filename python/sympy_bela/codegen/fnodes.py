"""SymPy's ``sympy.codegen.fnodes``: AST nodes specific to Fortran
(``Program``, ``Module``, ``Subroutine``, ``Do``, ``use``, ...), the
Fortran functions (``isign``, ``dsign``, ``cmplx``, ``kind``, ``merge``)
and the helpers building attributes and intrinsic calls (``dimension``,
``array``, ``lbound``, ...). Construction and printing are Rust
(``bela_codegen``)."""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.codegen as _cg
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.codegen.ast import (  # noqa: F401
    Attribute,
    CodeBlock,
    FunctionCall,
    Node,
    String,
    Token,
    Variable,
    none,
)
from sympy_bela.core.basic import Basic
from sympy_bela.core.containers import Tuple  # noqa: F401
from sympy_bela.core.expr import Expr
from sympy_bela.core.function import Function
from sympy_bela.core.numbers import Float, Integer  # noqa: F401
from sympy_bela.core.symbol import Str  # noqa: F401
from sympy_bela.core.sympify import sympify  # noqa: F401
from sympy_bela.logic import false, true  # noqa: F401
from sympy_bela.utilities.iterables import iterable  # noqa: F401

pure = Attribute("pure")
elemental = Attribute("elemental")  # (all elemental procedures are also pure)
intent_in = Attribute("intent_in")
intent_out = Attribute("intent_out")
intent_inout = Attribute("intent_inout")
allocatable = Attribute("allocatable")


class Program(Token):
    """Represents a 'program' block in Fortran."""

    __slots__ = ()


class use_rename(Token):
    """Represents a renaming in a use statement in Fortran."""

    __slots__ = ()


class use(Token):
    """Represents a use statement in Fortran."""

    __slots__ = ()


class Module(Token):
    """Represents a module in Fortran."""

    __slots__ = ()


class Subroutine(Node):
    """Represents a subroutine in Fortran."""

    __slots__ = ()


class SubroutineCall(Token):
    """Represents a call to a subroutine in Fortran."""

    __slots__ = ()


class Do(Token):
    """Represents a Do loop in in Fortran."""

    __slots__ = ()


class ArrayConstructor(Token):
    """Represents an array constructor."""

    __slots__ = ()


class ImpliedDoLoop(Token):
    """Represents an implied do loop in Fortran."""

    __slots__ = ()


class Extent(Basic):
    """Represents a dimension extent."""

    __slots__ = ()

    def __new__(cls, *args):
        return _cg.codegen_new(cls, *args)

    def _sympystr(self, printer):
        if len(self.args) == 0:
            return ":"
        return ":".join(str(arg) for arg in self.args)


class GoTo(Token):
    """Represents a goto statement in Fortran"""

    __slots__ = ()


class FortranReturn(Token):
    """AST node explicitly mapped to a fortran "return"."""

    __slots__ = ()


class sum_(Token, Expr):
    __slots__ = ()
    __new__ = _cg.codegen_new


class product_(Token, Expr):
    __slots__ = ()
    __new__ = _cg.codegen_new


_cg.register_classes(
    "fnodes",
    {
        c.__name__: c
        for c in (
            Program,
            use_rename,
            use,
            Module,
            Subroutine,
            SubroutineCall,
            Do,
            ArrayConstructor,
            ImpliedDoLoop,
            Extent,
            GoTo,
            FortranReturn,
            sum_,
            product_,
        )
    },
)

assumed_extent = Extent()  # or Extent(':'), Extent(None)


dimension = _r._native_function("codegen.fnodes.dimension", _sys.modules[__name__])


assumed_size = dimension("*")


array = _r._native_function("codegen.fnodes.array", _sys.modules[__name__])


allocated = _r._native_function("codegen.fnodes.allocated", _sys.modules[__name__])


lbound = _r._native_function("codegen.fnodes.lbound", _sys.modules[__name__])


ubound = _r._native_function("codegen.fnodes.ubound", _sys.modules[__name__])


shape = _r._native_function("codegen.fnodes.shape", _sys.modules[__name__])


size = _r._native_function("codegen.fnodes.size", _sys.modules[__name__])


reshape = _r._native_function("codegen.fnodes.reshape", _sys.modules[__name__])


bind_C = _r._native_function("codegen.fnodes.bind_C", _sys.modules[__name__])


class FFunction(Function):
    _required_standard = 77
    __slots__ = ()
    __new__ = _f.defined_new


class F95Function(FFunction):
    _required_standard = 95
    __slots__ = ()


class isign(FFunction):
    """Fortran sign intrinsic for integer arguments."""

    __slots__ = ()
    nargs = 2


class dsign(FFunction):
    """Fortran sign intrinsic for double precision arguments."""

    __slots__ = ()
    nargs = 2


class cmplx(FFunction):
    """Fortran complex conversion function."""

    __slots__ = ()
    nargs = 2  # may be extended to (2, 3) at a later point


class kind(FFunction):
    """Fortran kind function."""

    __slots__ = ()
    nargs = 1


class merge(F95Function):
    """Fortran merge function"""

    __slots__ = ()
    nargs = 3


_r._register_more(
    {c.__name__: c for c in (FFunction, F95Function, isign, dsign, cmplx, kind, merge)}
)


class _literal(Float):
    __slots__ = ()

    def __new__(cls, num, dps=None, precision=None):
        if dps is not None or precision is not None:
            num = Float(num, dps, precision)
        return _cg.codegen_new(cls, num)


class literal_sp(_literal):
    """Fortran single precision real literal"""

    __slots__ = ()
    _token = "e"
    _decimals = 9


class literal_dp(_literal):
    """Fortran double precision real literal"""

    __slots__ = ()
    _token = "d"
    _decimals = 17


_cg.register_classes(
    "fnodes", {"_literal": _literal, "literal_sp": literal_sp, "literal_dp": literal_dp}
)
