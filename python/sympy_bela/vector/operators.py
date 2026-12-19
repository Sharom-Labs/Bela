"""The differential operators: gradient, divergence and curl (evaluated,
or with ``doit=False`` as unevaluated derivatives) and the unevaluated
``Gradient``, ``Divergence``, ``Curl`` and ``Laplacian``, in any
orthogonal coordinate system."""

from sympy_bela.core import Expr, sympify

from ._glue import _r
from .vector import Cross, Dot  # noqa: F401 - SymPy's namespace

__all__ = [
    "Curl",
    "Divergence",
    "Gradient",
    "Laplacian",
    "curl",
    "divergence",
    "gradient",
]


class _Operator(Expr):
    __slots__ = ()

    def __new__(cls, expr):
        return _r._vec_new(cls.__name__, sympify(expr))

    _expr = property(lambda self: self.args[0])


class Gradient(_Operator):
    """The unevaluated gradient of a scalar field."""

    __slots__ = ()


class Divergence(_Operator):
    """The unevaluated divergence of a vector field."""

    __slots__ = ()


class Curl(_Operator):
    """The unevaluated curl of a vector field."""

    __slots__ = ()


class Laplacian(_Operator):
    """The unevaluated Laplacian of a scalar or vector field."""

    __slots__ = ()


_r._register_more({c.__name__: c for c in (Gradient, Divergence, Curl, Laplacian)})

_r._native_install(Curl, "Curl")

_r._native_install(Divergence, "Divergence")

_r._native_install(Gradient, "Gradient")

_r._native_install(Laplacian, "Laplacian")

import sys as _sys

gradient = _r._native_function("vector.gradient", _sys.modules[__name__])
divergence = _r._native_function("vector.divergence", _sys.modules[__name__])
curl = _r._native_function("vector.curl", _sys.modules[__name__])
