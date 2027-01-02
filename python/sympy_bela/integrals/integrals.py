"""``Integral`` and ``integrate`` (``sympy.integrals.integrals``).

The class is a shell over the native ``Integral`` node; construction,
assumptions, ``diff``, ``subs``, ``doit`` and the integration methods are
in Rust (``bela_integrals``).
"""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.concrete as _c
from sympy_bela.concrete.expr_with_limits import AddWithLimits
from sympy_bela.core import sympify

__all__ = ["Integral", "integrate", "line_integrate"]


def _add_atan_floor_terms(antideriv, x):
    """Correct constant atan jumps on a real integration path in the engine."""
    return _r._add_atan_floor_terms(sympify(antideriv), sympify(x))


class Integral(AddWithLimits):
    """An unevaluated integral: ``Integral(f, x)``, ``Integral(f, (x, b))``
    or ``Integral(f, (x, a, b))``; ``doit`` (or ``integrate``) evaluates
    it."""

    __slots__ = ()

    __new__ = _c.integral_new

    def __getnewargs__(self):
        return (self.function,) + tuple(tuple(xab) for xab in self.limits)

    @property
    def is_elementary(self):
        """``False`` if it is proved that there is no elementary antiderivative,
        and ``None`` if that isn't known.

        ``False`` is for a ``NonElementaryIntegral``, as ``integrate`` returns it
        where it has a proof. There may still be an antiderivative with special
        functions. With symbols as parameters, the proof is for general values of
        them: for special ones there may be an elementary antiderivative.

        This relies on the class. A ``NonElementaryIntegral`` that you make yourself
        is your own claim, and has ``False`` without a proof.

        A definite integral has ``None``: its value is another question. This
        property only reads what is known, and doesn't look for a proof.

        >>> from sympy import Integral, exp, integrate
        >>> from sympy.abc import x
        >>> integrate(exp(x**2 + exp(x)), x).is_elementary
        False
        >>> Integral(exp(x**2 + exp(x)), x).is_elementary is None
        True
        """
        return None


integrate = _r._native_function("integrate", sys.modules[__name__])


_r._register_more({"Integral": Integral})
_r._native_install(Integral, "Integral")


def _integral_shape(expr):
    from sympy_bela.tensor.functions import shape

    return shape(expr.function)


def _register_shape():
    from sympy_bela.tensor.functions import shape

    shape.register(Integral)(_integral_shape)


_register_shape()

line_integrate = _r._native_function("line_integrate", sys.modules[__name__])
_r._native_install(Integral, "Integral")
