"""SymPy's ``sympy.functions.elementary.hyperbolic``: the hyperbolic
functions and their inverses, built-in bela functions (``eval``, the
derivatives, assumptions, rewrites, series and ``evalf`` are in Rust)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core.function import DefinedFunction, _rewrite_methods

__all__ = [
    "HyperbolicFunction",
    "InverseHyperbolicFunction",
    "ReciprocalHyperbolicFunction",
    "acosh",
    "acoth",
    "acsch",
    "asech",
    "asinh",
    "atanh",
    "cosh",
    "coth",
    "csch",
    "sech",
    "sinh",
    "tanh",
]


class HyperbolicFunction(DefinedFunction):
    """Base class for the hyperbolic functions."""

    __slots__ = ()
    unbranched = True


class sinh(HyperbolicFunction):
    """The hyperbolic sine."""

    __slots__ = ()


class cosh(HyperbolicFunction):
    """The hyperbolic cosine."""

    __slots__ = ()


class tanh(HyperbolicFunction):
    """The hyperbolic tangent."""

    __slots__ = ()


class coth(HyperbolicFunction):
    """The hyperbolic cotangent."""

    __slots__ = ()


class ReciprocalHyperbolicFunction(HyperbolicFunction):
    """Base class for the reciprocal hyperbolic functions, ``sech`` and
    ``csch``."""

    __slots__ = ()


class sech(ReciprocalHyperbolicFunction):
    """The hyperbolic secant: ``1/cosh(x)``."""

    __slots__ = ()


class csch(ReciprocalHyperbolicFunction):
    """The hyperbolic cosecant: ``1/sinh(x)``."""

    __slots__ = ()


class InverseHyperbolicFunction(DefinedFunction):
    """Base class for the inverse hyperbolic functions."""

    __slots__ = ()


class asinh(InverseHyperbolicFunction):
    """The inverse hyperbolic sine."""

    __slots__ = ()


class acosh(InverseHyperbolicFunction):
    """The inverse hyperbolic cosine."""

    __slots__ = ()


class atanh(InverseHyperbolicFunction):
    """The inverse hyperbolic tangent."""

    __slots__ = ()


class acoth(InverseHyperbolicFunction):
    """The inverse hyperbolic cotangent."""

    __slots__ = ()


class asech(InverseHyperbolicFunction):
    """The inverse hyperbolic secant."""

    __slots__ = ()


class acsch(InverseHyperbolicFunction):
    """The inverse hyperbolic cosecant."""

    __slots__ = ()


_r._register_more(
    {
        c.__name__: c
        for c in (sinh, cosh, tanh, coth, sech, csch)
        + (asinh, acosh, atanh, acoth, asech, acsch)
    }
)

_rewrite_methods(
    {
        sinh: "cosh coth csc csch exp sin tanh tractable",
        cosh: "cos coth exp sec sech sinh tanh tractable",
        tanh: "cosh cot coth exp sinh tan tractable",
        coth: "cosh exp sinh tanh tractable",
        sech: "cos cosh coth exp sec sinh tanh tractable",
        csch: "cosh coth csc exp sin sinh tanh tractable",
        asinh: "acos acosh asin atanh log tractable",
        acosh: "acos asin asinh atanh log tractable",
        atanh: "asinh log tractable",
        acoth: "asinh atanh log tractable",
        asech: "acosh acsch asinh atanh log tractable",
        acsch: "acosh asinh atanh log tractable",
    }
)
