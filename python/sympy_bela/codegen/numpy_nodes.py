"""SymPy's ``sympy.codegen.numpy_nodes``: the functions NumPy has
(``logaddexp``, ``logaddexp2``, ``minimum``, ``maximum``) and the
reductions ``amin`` and ``amax``. The functions are built-in functions
(``bela_codegen::codegen_fns``); the reductions are AST nodes."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.codegen as _cg
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.codegen.ast import Token, none  # noqa: F401
from sympy_bela.core.add import Add  # noqa: F401
from sympy_bela.core.function import ArgumentIndexError, Function  # noqa: F401
from sympy_bela.core.power import Pow  # noqa: F401
from sympy_bela.core.singleton import S  # noqa: F401
from sympy_bela.core.sorting import default_sort_key  # noqa: F401
from sympy_bela.core.sympify import sympify  # noqa: F401
from sympy_bela.functions.elementary.exponential import exp, log  # noqa: F401
from sympy_bela.functions.elementary.miscellaneous import Max, Min  # noqa: F401


class logaddexp(Function):
    """Logarithm of the sum of exponentiations of the inputs."""

    __slots__ = ()
    nargs = 2
    __new__ = _f.defined_new


class logaddexp2(Function):
    """Logarithm of the sum of exponentiations of the inputs in base-2."""

    __slots__ = ()
    nargs = 2
    __new__ = _f.defined_new


class amin(Token):
    """Minimum value along an axis."""

    __slots__ = ()


class amax(Token):
    """Maximum value along an axis."""

    __slots__ = ()


class maximum(Function):
    __slots__ = ()
    __new__ = _f.defined_new


class minimum(Function):
    __slots__ = ()
    __new__ = _f.defined_new


_r._register_more({c.__name__: c for c in (logaddexp, logaddexp2, maximum, minimum)})
_cg.register_classes("numpy_nodes", {"amin": amin, "amax": amax})

for _cls in (
    logaddexp,
    logaddexp2,
):
    _r._native_install(_cls, _cls.__name__)
del _cls
