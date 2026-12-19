"""SymPy's ``sympy.codegen.scipy_nodes``: the functions SciPy has
(``cosm1``, ``powm1``), built-in functions
(``bela_codegen::codegen_fns``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.core.add import Add  # noqa: F401
from sympy_bela.core.function import ArgumentIndexError, Function  # noqa: F401
from sympy_bela.core.power import Pow  # noqa: F401
from sympy_bela.core.singleton import S  # noqa: F401
from sympy_bela.functions.elementary.exponential import log  # noqa: F401
from sympy_bela.functions.elementary.trigonometric import cos, sin  # noqa: F401


class cosm1(Function):
    """Minus one plus cosine of x, i.e. (cos(x) - 1). For use when x is
    close to zero."""

    __slots__ = ()
    nargs = 1
    __new__ = _f.defined_new


class powm1(Function):
    """Minus one plus x to the power of y, i.e. (x**y - 1). For use when x
    is close to one or y is close to zero."""

    __slots__ = ()
    nargs = 2
    __new__ = _f.defined_new


_r._register_more({c.__name__: c for c in (cosm1, powm1)})

for _cls in (
    cosm1,
    powm1,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
