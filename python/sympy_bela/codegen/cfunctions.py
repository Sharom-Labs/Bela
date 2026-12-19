"""SymPy's ``sympy.codegen.cfunctions``: the C99 math functions
(``expm1``, ``log1p``, ``exp2``, ``log2``, ``fma``, ``log10``, ``Sqrt``,
``Cbrt``, ``hypot``, ``isnan``, ``isinf``), which code printers print as
calls of their C functions. They are built-in functions: their
evaluation, derivatives, rewrites and assumptions are Rust
(``bela_codegen::codegen_fns``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.core.function import ArgumentIndexError, Function  # noqa: F401
from sympy_bela.core.numbers import Rational  # noqa: F401
from sympy_bela.core.power import Pow  # noqa: F401
from sympy_bela.core.singleton import S  # noqa: F401
from sympy_bela.functions.elementary.exponential import exp, log  # noqa: F401
from sympy_bela.functions.elementary.miscellaneous import sqrt  # noqa: F401
from sympy_bela.logic.boolalg import BooleanFunction, false, true  # noqa: F401


class expm1(Function):
    """Represents the exponential function minus one: ``exp(x) - 1``,
    accurate for small ``x``."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class log1p(Function):
    """Represents the natural logarithm of a number plus one:
    ``log(x + 1)``, accurate for small ``x``."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class exp2(Function):
    """Represents the exponential function with base two: ``2**x``."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class log2(Function):
    """Represents the logarithm function with base two."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class fma(Function):
    """Represents "fused multiply add": ``x*y + z``."""

    __slots__ = ()
    nargs = 3
    __new__ = _f.defined_new


class log10(Function):
    """Represents the logarithm function with base ten."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class Sqrt(
    Function
):  # 'sqrt' already defined in sympy.functions.elementary.miscellaneous
    """Represents the square root function."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class Cbrt(
    Function
):  # 'cbrt' already defined in sympy.functions.elementary.miscellaneous
    """Represents the cube root function."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class hypot(Function):
    """Represents the hypotenuse function: ``sqrt(x**2 + y**2)``."""

    __slots__ = ()
    nargs = 2
    __new__ = _f.defined_new


class isnan(BooleanFunction):
    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class isinf(BooleanFunction):
    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


_r._register_more(
    {
        c.__name__: c
        for c in (expm1, log1p, exp2, log2, fma, log10, Sqrt, Cbrt, hypot, isnan, isinf)
    }
)

for _cls in (
    expm1,
    log1p,
    log2,
    log10,
    Sqrt,
    Cbrt,
    exp2,
    fma,
    isnan,
    isinf,
):
    _r._native_install(_cls, _cls.__name__)
del _cls


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(hypot, "hypot")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(expm1, "expm1")
