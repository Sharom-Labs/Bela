"""SymPy's ``sympy.core.singleton``: ``S`` and ``Singleton``.

``S`` and the work of ``Singleton`` are Rust
(``sympy_bela._sympy_bela.core.singleton``).
"""

from __future__ import annotations

from sympy_bela._sympy_bela.core.singleton import _SINGLETON_CLASSES, S, _singleton_created
from sympy_bela.core._boolalg import BooleanFalse, BooleanTrue
from sympy_bela.core.numbers import (
    Catalan,
    ComplexInfinity,
    EulerGamma,
    Exp1,
    GoldenRatio,
    Half,
    ImaginaryUnit,
    Infinity,
    NaN,
    NegativeInfinity,
    NegativeOne,
    One,
    Pi,
    TribonacciConstant,
    Zero,
)

__all__ = ["S", "Singleton"]

#: The class of ``S``.
SingletonRegistry = type(S)


class Singleton(type):
    """The metaclass of singleton classes, as SymPy's ``Singleton``: the
    class has one instance, created with the class, which is also
    ``S.<ClassName>``."""

    def __init__(cls, *args, **kwargs):
        super().__init__(*args, **kwargs)
        _singleton_created(cls)


_SINGLETON_CLASSES.update(
    {
        c.__name__: c
        for c in (
            Zero,
            One,
            NegativeOne,
            Half,
            Infinity,
            NegativeInfinity,
            NaN,
            ComplexInfinity,
            ImaginaryUnit,
            Pi,
            Exp1,
            EulerGamma,
            Catalan,
            GoldenRatio,
            TribonacciConstant,
            BooleanTrue,
            BooleanFalse,
        )
    }
)
