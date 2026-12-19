"""``HadamardProduct`` and ``HadamardPower``, the elementwise product and
power (``sympy.matrices.expressions.hadamard``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.matrices.expressions.matadd import _warn_check
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["HadamardPower", "HadamardProduct", "hadamard_power", "hadamard_product"]


hadamard_product = _r._native_function("hadamard_product", sys.modules[__name__])


class HadamardProduct(MatrixExpr):
    """The elementwise product, unevaluated: ``HadamardProduct(A, B)``."""

    __slots__ = ()
    is_HadamardProduct = True

    def __new__(cls, *args, evaluate=False, check=None):
        if check is not None:
            _warn_check(cls)
        args = [sympify(a) for a in args]
        return _r._mat_new("HadamardProduct", args, bool(evaluate), check is not False)


hadamard_power = _r._native_function("hadamard_power", sys.modules[__name__])


class HadamardPower(MatrixExpr):
    """The elementwise power, unevaluated: ``HadamardPower(A, n)``."""

    __slots__ = ()

    def __new__(cls, base, exp):
        return _r._mat_new("HadamardPower", [sympify(base), sympify(exp)])

    @property
    def base(self):
        return self.args[0]

    @property
    def exp(self):
        return self.args[1]


_r._register_more({c.__name__: c for c in (HadamardProduct, HadamardPower)})
_r._native_install(HadamardProduct, "HadamardProduct")
canonicalize = _r._native_function("hadamard.canonicalize", sys.modules[__name__])
