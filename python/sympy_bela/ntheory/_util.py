"""Argument helpers shared by the ``sympy_bela.ntheory`` modules: SymPy's
``as_int`` and the ``as_int(ceiling(a))`` of ``generate``."""

from __future__ import annotations

import math as _math
import operator as _operator


def as_int(n, strict=True):
    """``sympy.utilities.misc.as_int``."""
    if strict:
        if type(n) is int:
            return n
        try:
            if isinstance(n, bool):
                raise TypeError
            return _operator.index(n)
        except TypeError:
            raise ValueError(f"{n} is not an integer") from None
    try:
        result = int(n)
    except TypeError:
        raise ValueError(f"{n} is not an integer") from None
    if n - result:
        raise ValueError(f"{n} is not an integer")
    return result


def ceiling_int(a):
    """``as_int(ceiling(a))`` for an integer, rational or float ``a``."""
    if isinstance(a, int):
        return a
    from sympy_bela.core import sympify

    a = sympify(a)
    if a.is_Integer:
        return int(a)
    if a.is_Rational:
        return -((-a.p) // a.q)
    if a.is_Float:
        return _math.ceil(float(a))
    raise ValueError(f"{a} is not an integer")


__all__ = ["as_int", "ceiling_int"]
