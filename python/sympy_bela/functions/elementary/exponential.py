"""SymPy's ``sympy.functions.elementary.exponential``: ``exp``, ``log``,
``exp_polar`` and ``LambertW``, built-in bela functions (``eval``, the
derivatives, assumptions, rewrites, series and ``evalf`` are in Rust;
``log``'s base and ``exp``'s instance check are
``sympy_bela._sympy_bela.functions.elementary``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.functions.elementary as _el
from sympy_bela.core.function import DefinedFunction, FunctionClass, _rewrite_methods
from sympy_bela.core.power import Pow
from sympy_bela.core.singleton import S

__all__ = ["ExpBase", "LambertW", "exp", "exp_polar", "log"]


class ExpBase(DefinedFunction):
    """Base class for ``exp`` and ``exp_polar``."""

    __slots__ = ()
    unbranched = True
    _singularities = (S.ComplexInfinity,)

    @property
    def exp(self):
        """The exponent of the function."""
        return self.args[0]


class ExpMeta(FunctionClass):
    def __instancecheck__(cls, instance):
        # E**x is an exp (it is with `_exp_is_pow`).
        return _el.exp_instancecheck(cls, instance)


class exp(ExpBase, metaclass=ExpMeta):
    """The exponential function."""

    __slots__ = ()

    @property
    def kind(self):
        return self.exp.kind

    @property
    def base(self):
        return S.Exp1

    @property
    def exp(self):
        return self.args[0]


class exp_polar(ExpBase):
    """The exponential of a polar number: ``exp_polar(2*pi*I)`` is not 1."""

    __slots__ = ()
    is_polar = True
    is_comparable = False

    @property
    def exp(self):
        return self.args[0]


class log(DefinedFunction):
    """The natural logarithm; ``log(x, b)`` is ``log(x)/log(b)``."""

    __slots__ = ()
    _singularities = (S.Zero, S.ComplexInfinity)
    __new__ = _el.log_new


class LambertW(DefinedFunction):
    """The Lambert W function: ``LambertW(z, k)`` is the branch ``k`` of
    the inverse of ``w*exp(w)``."""

    __slots__ = ()
    _singularities = (-Pow(S.Exp1, -1, evaluate=False), S.ComplexInfinity)


_r._register_more({c.__name__: c for c in (exp, exp_polar, log, LambertW)})

_rewrite_methods({exp: "Pow cos sin sqrt tanh"})

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

match_real_imag = _f4._native_function("match_real_imag", _f4sys.modules[__name__])
del _f4, _f4sys

from sympy_bela import _sympy_bela as _m4

_m4._native_install(ExpBase, "ExpBase")
del _m4

from sympy_bela import _sympy_bela as _m4

_m4._native_install(ExpBase, "ExpBase")
del _m4

from sympy_bela import _sympy_bela as _m4

_m4._native_install(exp_polar, "exp_polar")
del _m4
