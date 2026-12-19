"""Laplace Transforms (``sympy.integrals.laplace``): the algorithm is native
(``bela_integrals::transforms::laplace``); these are the class shells
and the matrix handling of the public functions."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.integrals.transforms import IntegralTransform


class LaplaceTransform(IntegralTransform):
    """
    Class representing unevaluated Laplace transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute Laplace transforms, see the :func:`laplace_transform`
    docstring.

    If this is called with ``.doit()``, it returns the Laplace transform as an
    expression. If it is called with ``.doit(noconds=False)``, it returns a
    tuple containing the same expression, a convergence plane, and conditions.
    """

    __slots__ = ()
    _name = "Laplace"
    nargs = 3


class InverseLaplaceTransform(IntegralTransform):
    """
    Class representing unevaluated inverse Laplace transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse Laplace transforms, see the
    :func:`inverse_laplace_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Laplace"
    nargs = 4

    def __new__(cls, F, s, x, plane, **opts):
        if plane is None:
            plane = InverseLaplaceTransform._none_sentinel
        return IntegralTransform.__new__(cls, F, s, x, plane, **opts)

    @property
    def fundamental_plane(self):
        plane = self.args[3]
        if plane is InverseLaplaceTransform._none_sentinel:
            plane = None
        return plane


def _laplace_deep_collect(f, t):
    """
    This is an internal helper function that traverses through the expression
    tree of `f(t)` and collects arguments. The purpose of it is that
    anything like `f(w*t-1*t-c)` will be written as `f((w-1)*t-c)` such that
    it can match `f(a*t+b)`.
    """
    return _r._laplace_deep_collect(f, t)


def _simplifyconds(expr, s, a):
    r"""
    Naively simplify some conditions occurring in ``expr``,
    given that `\operatorname{Re}(s) > a`.
    """
    from sympy_bela.core.sympify import sympify

    return _r._laplace_simplifyconds(sympify(expr), s, a)


def _fast_inverse_laplace(e, s, t):
    """Fast inverse Laplace transform of rational function including RootSum"""
    return _r._fast_inverse_laplace(e, s, t)


InverseLaplaceTransform._none_sentinel = _r._transform_none_sentinel(
    "InverseLaplaceTransform"
)
InverseLaplaceTransform._c = _r._transform_contour("InverseLaplaceTransform")

_r._register_more({c.__name__: c for c in (LaplaceTransform, InverseLaplaceTransform)})

laplace_transform = _r._native_function("laplace_transform", sys.modules[__name__])
inverse_laplace_transform = _r._native_function(
    "inverse_laplace_transform", sys.modules[__name__]
)
expand_dirac_delta = _r._native_function("expand_dirac_delta", sys.modules[__name__])
_r._native_install(LaplaceTransform, "LaplaceTransform")
_r._native_install(InverseLaplaceTransform, "InverseLaplaceTransform")

laplace_correspondence = _r._native_function(
    "laplace_correspondence", sys.modules[__name__]
)
laplace_initial_conds = _r._native_function(
    "laplace_initial_conds", sys.modules[__name__]
)
