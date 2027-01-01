"""Integral transforms (``sympy.integrals.transforms``): the Mellin,
Fourier, sine, cosine and Hankel transforms and their inverses. The
transforms and ``IntegralTransform.doit`` are Rust
(``bela_integrals::transforms``); these are the class shells."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.core.function import Function


def _fourier_transform(f, x, k, a, b, name, simplify=True):
    """Return the Fourier integral with kernel ``a*exp(b*I*x*k)`` and its condition."""
    return _r._fourier_transform(f, x, k, a, b, name, simplify)


class IntegralTransformError(NotImplementedError):
    """
    Exception raised in relation to problems computing transforms.

    Explanation
    ===========

    This class is mostly used internally; if integrals cannot be computed
    objects representing unevaluated transforms are usually returned.

    The hint ``needeval=True`` can be used to disable returning transform
    objects, and instead raise this exception if an integral cannot be
    computed.
    """

    def __init__(self, transform, function, msg):
        super().__init__(f"{transform} Transform could not be computed: {msg}.")
        self.function = function


def _transform_error(message):
    """The ``IntegralTransformError`` raised natively, with its message."""
    e = IntegralTransformError.__new__(IntegralTransformError)
    NotImplementedError.__init__(e, message)
    e.function = None
    return e


class MellinTransformStripError(ValueError):
    """
    Exception raised by _rewrite_gamma. Mainly for internal use.
    """


class IntegralTransform(Function):
    """
    Base class for integral transforms.

    Explanation
    ===========

    This class represents unevaluated transforms.

    To implement a concrete transform, derive from this class and implement
    the ``_compute_transform(f, x, s, **hints)`` and ``_as_integral(f, x, s)``
    functions. If the transform cannot be computed, raise :obj:`IntegralTransformError`.

    Also set ``cls._name``. For instance,

    >>> from sympy import LaplaceTransform
    >>> LaplaceTransform._name
    'Laplace'

    Implement ``self._collapse_extra`` if your function returns more than just a
    number and possibly a convergence condition.
    """

    __slots__ = ()
    __new__ = _f.defined_new

    @property
    def function(self):
        """The function to be transformed."""
        return self.args[0]

    @property
    def function_variable(self):
        """The dependent variable of the function to be transformed."""
        return self.args[1]

    @property
    def transform_variable(self):
        """The independent transform variable."""
        return self.args[2]

    @property
    def free_symbols(self):
        """
        This method returns the symbols that will exist when the transform
        is evaluated.
        """
        return _r._transform_free_symbols(
            self.function, self.function_variable, self.transform_variable
        )

    @property
    def as_integral(self):
        return _r._transform_as_integral(self)

    def _eval_rewrite_as_Integral(self, *args, **kwargs):
        return self.as_integral


class MellinTransform(IntegralTransform):
    """
    Class representing unevaluated Mellin transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute Mellin transforms, see the :func:`mellin_transform`
    docstring.
    """

    __slots__ = ()
    _name = "Mellin"
    nargs = 3


class InverseMellinTransform(IntegralTransform):
    """
    Class representing unevaluated inverse Mellin transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse Mellin transforms, see the
    :func:`inverse_mellin_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Mellin"
    nargs = 5

    def __new__(cls, F, s, x, a, b, **opts):
        if a is None:
            a = InverseMellinTransform._none_sentinel
        if b is None:
            b = InverseMellinTransform._none_sentinel
        return IntegralTransform.__new__(cls, F, s, x, a, b, **opts)

    @property
    def fundamental_strip(self):
        a, b = self.args[3], self.args[4]
        if a == InverseMellinTransform._none_sentinel:
            a = None
        if b == InverseMellinTransform._none_sentinel:
            b = None
        return a, b


class FourierTypeTransform(IntegralTransform):
    """Base class for Fourier transforms."""

    __slots__ = ()
    nargs = 3

    def a(self):
        raise NotImplementedError(
            f"Class {self.__class__} must implement a(self) but does not"
        )

    def b(self):
        raise NotImplementedError(
            f"Class {self.__class__} must implement b(self) but does not"
        )


class FourierTransform(FourierTypeTransform):
    """
    Class representing unevaluated Fourier transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute Fourier transforms, see the :func:`fourier_transform`
    docstring.
    """

    __slots__ = ()
    _name = "Fourier"


class InverseFourierTransform(FourierTypeTransform):
    """
    Class representing unevaluated inverse Fourier transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse Fourier transforms, see the
    :func:`inverse_fourier_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Fourier"


class SineCosineTypeTransform(IntegralTransform):
    """
    Base class for sine and cosine transforms.
    Specify cls._kern.
    """

    __slots__ = ()
    nargs = 3

    def a(self):
        raise NotImplementedError(
            f"Class {self.__class__} must implement a(self) but does not"
        )

    def b(self):
        raise NotImplementedError(
            f"Class {self.__class__} must implement b(self) but does not"
        )


class SineTransform(SineCosineTypeTransform):
    """
    Class representing unevaluated sine transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute sine transforms, see the :func:`sine_transform`
    docstring.
    """

    __slots__ = ()
    _name = "Sine"


class InverseSineTransform(SineCosineTypeTransform):
    """
    Class representing unevaluated inverse sine transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse sine transforms, see the
    :func:`inverse_sine_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Sine"


class CosineTransform(SineCosineTypeTransform):
    """
    Class representing unevaluated cosine transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute cosine transforms, see the :func:`cosine_transform`
    docstring.
    """

    __slots__ = ()
    _name = "Cosine"


class InverseCosineTransform(SineCosineTypeTransform):
    """
    Class representing unevaluated inverse cosine transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse cosine transforms, see the
    :func:`inverse_cosine_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Cosine"


class HankelTypeTransform(IntegralTransform):
    """
    Base class for Hankel transforms.
    """

    __slots__ = ()
    nargs = 4


class HankelTransform(HankelTypeTransform):
    """
    Class representing unevaluated Hankel transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute Hankel transforms, see the :func:`hankel_transform`
    docstring.
    """

    __slots__ = ()
    _name = "Hankel"


class InverseHankelTransform(HankelTypeTransform):
    """
    Class representing unevaluated inverse Hankel transforms.

    For usage of this class, see the :class:`IntegralTransform` docstring.

    For how to compute inverse Hankel transforms, see the
    :func:`inverse_hankel_transform` docstring.
    """

    __slots__ = ()
    _name = "Inverse Hankel"


InverseMellinTransform._none_sentinel = _r._transform_none_sentinel(
    "InverseMellinTransform"
)
InverseMellinTransform._c = _r._transform_contour("InverseMellinTransform")

_r._register_more(
    {
        c.__name__: c
        for c in (
            MellinTransform,
            InverseMellinTransform,
            FourierTransform,
            InverseFourierTransform,
            SineTransform,
            InverseSineTransform,
            CosineTransform,
            InverseCosineTransform,
            HankelTransform,
            InverseHankelTransform,
        )
    }
)


mellin_transform = _r._native_function("mellin_transform", sys.modules[__name__])
inverse_mellin_transform = _r._native_function(
    "inverse_mellin_transform", sys.modules[__name__]
)
fourier_transform = _r._native_function("fourier_transform", sys.modules[__name__])
inverse_fourier_transform = _r._native_function(
    "inverse_fourier_transform", sys.modules[__name__]
)
sine_transform = _r._native_function("sine_transform", sys.modules[__name__])
inverse_sine_transform = _r._native_function(
    "inverse_sine_transform", sys.modules[__name__]
)
cosine_transform = _r._native_function("cosine_transform", sys.modules[__name__])
inverse_cosine_transform = _r._native_function(
    "inverse_cosine_transform", sys.modules[__name__]
)
hankel_transform = _r._native_function("hankel_transform", sys.modules[__name__])
inverse_hankel_transform = _r._native_function(
    "inverse_hankel_transform", sys.modules[__name__]
)
# Not in SymPy, whose top-level names stay as they are.
z_transform = _r._native_function("z_transform", sys.modules[__name__])
inverse_z_transform = _r._native_function("inverse_z_transform", sys.modules[__name__])
_r._native_install(IntegralTransform, "IntegralTransform")
_r._native_install(HankelTypeTransform, "HankelTypeTransform")

# Stub classes and functions that used to be here
import sympy_bela.integrals.laplace as _laplace

LaplaceTransform = _laplace.LaplaceTransform
laplace_transform = _laplace.laplace_transform
laplace_correspondence = _laplace.laplace_correspondence
laplace_initial_conds = _laplace.laplace_initial_conds
InverseLaplaceTransform = _laplace.InverseLaplaceTransform
inverse_laplace_transform = _laplace.inverse_laplace_transform

_r._native_install(FourierTransform, "FourierTransform")
_r._native_install(InverseFourierTransform, "InverseFourierTransform")
_r._native_install(SineTransform, "SineTransform")
_r._native_install(InverseSineTransform, "InverseSineTransform")
_r._native_install(CosineTransform, "CosineTransform")
_r._native_install(InverseCosineTransform, "InverseCosineTransform")
