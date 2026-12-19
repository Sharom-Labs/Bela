"""SymPy's ``sympy.core.function``: function classes, derivatives and ``expand``.

The class registration, constructors, methods and module functions are
Rust (``sympy_bela._sympy_bela.core.function``), bound here to SymPy's classes.
"""

from __future__ import annotations

import copyreg
import sys
from typing import ClassVar

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.function as _f
from sympy_bela._sympy_bela.core.function import (  # noqa: F401
    _coeff_isneg,
    _func_name,
    _mexpand,
    _rebuild_undef,
    _recursive_call,
    arity,
    diff,
    expand,
    expand_complex,
    expand_func,
    expand_log,
    expand_mul,
    expand_multinomial,
    expand_power_base,
    expand_power_exp,
    expand_trig,
)
from sympy_bela.core._application import Application, FunctionClass
from sympy_bela.core.expr import AtomicExpr, Expr

count_ops = _r._native_function("count_ops", sys.modules[__name__])


class ArgumentIndexError(ValueError):
    """Raised by ``fdiff`` for an argument index the function doesn't
    have."""

    def __str__(self):
        return f"Invalid operation with argument number {self.args[1]} for Function {self.args[0]}"


class Function(Application, Expr):
    """Base class of applied functions.

    ``Function("f")`` is an undefined function; ``f(x)`` stays unevaluated.
    A subclass defines a function: its classmethod ``eval(cls, *args)``
    returns a value or None (leave unevaluated), methods
    ``_eval_is_<fact>(self)`` give assumptions, ``fdiff(self, argindex)``
    gives partial derivatives, and class attributes such as
    ``is_real = True`` give assumptions of every application.
    """

    __slots__ = ()
    __new__ = _f.function_new
    # The points where the function is singular (True: everywhere it is not
    # holomorphic; None: unknown), for is_singular.
    _singularities = None

    @classmethod
    def eval(cls, *args):
        """The value of ``cls(*args)``, or None to leave it unevaluated."""

    @property
    def func(self):
        return type(self)


_r._native_install(Function, "Function")


class AppliedUndef(Function):
    """An undefined function applied to arguments: ``f(x)`` for
    ``f = Function("f")``."""

    __slots__ = ()
    _diff_wrt = True
    is_number = False


class UndefinedFunction(FunctionClass):
    """The class of ``Function("f")``: ``f`` is a class, and ``f(x)`` an
    instance of it. ``Function("f") is Function("f")``."""

    __new__ = _f.undefined_new

    def __init__(cls, name, bases=None, ns=None, **assumptions):
        pass

    # One can't differentiate with respect to ``f`` itself, only ``f(x)``.
    _diff_wrt = property(lambda cls: False)


# A class is pickled by reference unless copyreg knows its metaclass.
copyreg.pickle(UndefinedFunction, _f._reduce_undef)


class WildFunction(Function, AtomicExpr):
    """A pattern that matches any applied function (with one of the
    argument counts ``nargs``, if given): ``f(x).match(WildFunction("F"))``
    is ``{F_: f(x)}``."""

    __slots__ = ()
    include: ClassVar[set] = set()

    __new__ = _f.wild_function_new
    name = _r.Base._name
    args = property(_f.wild_function_args)
    nargs = property(_f.wild_function_nargs, doc="The argument counts it matches.")

    @property
    def func(self):
        return type(self)

    def __reduce__(self):
        return _f.wild_function_reduce(self)


class DefinedFunction(Function):
    """A built-in function, evaluated by bela."""

    __slots__ = ()
    __new__ = _f.defined_new
    taylor_term = classmethod(_f.taylor_term)


class Derivative(Expr):
    """An unevaluated derivative, and SymPy's differentiation:
    ``Derivative(f(x), x)`` stays unevaluated, and with
    ``evaluate=True`` (as ``diff`` uses) it is computed where possible."""

    __slots__ = ()
    __new__ = _f.derivative_new
    is_Derivative = True
    _diff_wrt = property(_f.derivative_diff_wrt)

    kind = property(lambda self: self.args[0].kind)
    expr = property(lambda self: self.args[0])
    variable_count = property(lambda self: self.args[1:])
    _wrt_variables = property(_f.derivative_wrt_variables)
    variables = property(_f.derivative_variables)
    derivative_count = property(_f.derivative_count)
    _sort_variable_count = staticmethod(_f.derivative_sort_variable_count)

    @property
    def canonical(self):
        """The derivative with its variables in canonical order."""
        vc = [tuple(v) for v in self.variable_count]
        return self.func(self.expr, *Derivative._sort_variable_count(vc))

    def _eval_derivative(self, v):
        return _f.derivative_eval_derivative(self, v)


class Subs(Expr):
    """An unevaluated substitution, as in the chain rule:
    ``Subs(Derivative(f(y), y), y, x**2)``."""

    __slots__ = ()
    __new__ = _f.subs_new

    expr = property(lambda self: self.args[0])
    variables = property(lambda self: self.args[1])
    point = property(lambda self: self.args[2])
    # The substituted variables are bound.
    bound_symbols = property(lambda self: self.args[1])


PoleError = _r.PoleError


def _rewrite_methods(table):
    """Give each class of ``{cls: "target target ..."}`` SymPy's
    ``_eval_rewrite_as_<target>`` methods, all bela's rule for the class
    (``_eval_rewrite``)."""

    def method(target):
        def m(self, *args, **hints):
            return self._eval_rewrite(target, args, **hints)

        m.__name__ = m.__qualname__ = "_eval_rewrite_as_" + target
        return m

    for cls, targets in table.items():
        for t in targets.split():
            setattr(cls, "_eval_rewrite_as_" + t, method(t))


def __getattr__(name):
    # SymPy's names defined in modules that need this one.
    if name in ("BadArgumentsError", "BadSignatureError", "Lambda"):
        from sympy_bela import lambda_function

        return getattr(lambda_function, name)
    if name == "nfloat":
        from sympy_bela.simplify.simplify import nfloat

        return nfloat
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.containers")


_r._native_install(Derivative, "Derivative")

_r._native_install(Subs, "Subs")
