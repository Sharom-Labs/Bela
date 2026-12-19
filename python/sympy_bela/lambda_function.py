"""``Lambda``, SymPy's anonymous function ``sympy.core.function.Lambda``, and
``IdentityFunction`` (``S.IdentityFunction``).

A shell over the native node (``bela_core::lambda``): the signature is a
``Tuple`` of symbols (and nested tuples of them), the body any expression.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r

_sv1_lambda_call = _r._native_function("slim_sv1_lambda_call")
from sympy_bela.core import Expr, Tuple, sympify
from sympy_bela.core.singleton import _SINGLETON_CLASSES
from sympy_bela.utilities.iterables import iterable

__all__ = ["BadArgumentsError", "BadSignatureError", "Id", "IdentityFunction", "Lambda"]


class BadSignatureError(TypeError):
    """A ``Lambda`` signature that is not tuples of symbols."""


class BadArgumentsError(TypeError):
    """A function called with the wrong number of arguments."""


class Lambda(Expr):
    """``Lambda(signature, expr)``: the function mapping the symbols of
    ``signature`` to ``expr``. ``Lambda((x, y), x + y)(1, 2)`` is ``3``."""

    __slots__ = ()
    is_Function = True

    def __new__(cls, signature, expr):
        if iterable(signature) and not isinstance(signature, (tuple, Tuple)):
            from sympy_bela.utilities.exceptions import sympy_deprecation_warning

            sympy_deprecation_warning(
                "Using a non-tuple iterable as the first argument to Lambda "
                "is deprecated. Use Lambda(tuple(args), expr) instead.",
                deprecated_since_version="1.5",
                active_deprecations_target="deprecated-non-tuple-lambda",
            )
            signature = tuple(signature)
        sig = sympify(signature if iterable(signature) else (signature,))
        if not isinstance(sig, Tuple):
            raise BadSignatureError(f"Lambda signature should be a tuple not {sig}")
        try:
            return _r._lambda_new(sig, sympify(expr))
        except TypeError as e:
            raise BadSignatureError(str(e)) from None

    @property
    def signature(self):
        """The expected form of the arguments, a ``Tuple``."""
        return _r._lambda_parts(self)[0]

    @property
    def expr(self):
        """The body of the function."""
        return _r._lambda_parts(self)[1]

    @property
    def variables(self):
        """The variables of the signature, flattened."""
        return tuple(_r._lambda_variables(self))

    bound_symbols = variables

    @property
    def nargs(self):
        from sympy_bela.sets import FiniteSet

        return FiniteSet(len(self.signature))

    @property
    def is_identity(self):
        """Whether the function returns its (single) argument."""
        return self.signature == self.expr

    def __call__(self, *args):
        try:
            return _sv1_lambda_call(self, args)
        except TypeError as e:
            raise BadArgumentsError(str(e)) from None

    def _eval_evalf(self, prec):
        return self.func(self.args[0], self.args[1].evalf(n=_r._prec_to_dps(prec)))

    def evalf(self, n=15, **options):
        """``Lambda._eval_evalf``: the body evaluated."""
        return Lambda(self.signature, self.expr.evalf(n, **options))

    n = evalf


class IdentityFunction(Lambda):
    """``S.IdentityFunction``: ``Lambda(x, x)``."""

    __slots__ = ()

    def __new__(cls):
        return _r._identity_function()

    def __reduce__(self):
        return (type(self), ())


_r._register_more({"Lambda": Lambda, "IdentityFunction": IdentityFunction})
_SINGLETON_CLASSES["IdentityFunction"] = IdentityFunction

#: ``S.IdentityFunction``.
Id = IdentityFunction()
