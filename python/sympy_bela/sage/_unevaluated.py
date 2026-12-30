"""How SageMath writes a transform that it leaves unevaluated."""

import sage.all as sage
from sage.calculus import calculus

from sympy_bela.sage._errors import ConversionError


def _operator(name):
    """The operator of `laplace(f(t), t, s)`, or `None` if it isn't found.

    It is no built-in function, and `function("laplace")` is another one.
    """
    try:
        return getattr(calculus, name)(*sage.SR.var("x, y, z")).operator()
    except (AttributeError, TypeError, ValueError):
        # Another version of SageMath: the rest has to work.
        return None


LAPLACE = _operator("dummy_laplace")
INVERSE_LAPLACE = _operator("dummy_inverse_laplace")


def unevaluated(operator, *arguments):
    if operator is None:
        raise ConversionError(
            "this version of SageMath has no unevaluated transform that Bela knows"
        )
    return operator(*arguments)
