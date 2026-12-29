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
from sympy_bela.core.singleton import S
from sympy_bela.core.traversal import preorder_traversal

count_ops = _r._native_function("count_ops", sys.modules[__name__])


class ArgumentIndexError(ValueError):
    """Raised by ``fdiff`` for an argument index the function doesn't
    have."""

    def __str__(self):
        return f"Invalid operation with argument number {self.args[1]} for Function {self.args[0]}"


def _native_owner(cls, name=None):
    """The first of bela's own classes among the bases of ``cls``, or None
    if a user's class before it defines ``name``."""
    for c in cls.__mro__:
        if _r.naming._bela_module(c).startswith("sympy_bela."):
            return c
        if name in vars(c):
            return None
    return None


def _parent_derivative(self, s):
    """The derivative that the class of ``self`` inherits from bela's
    class ``parent``: that of ``parent(*self.args)``, with the new
    applications of ``parent`` in it made of the class of ``self``."""
    cls = type(self)
    parent = _native_owner(cls)
    held = {"evaluate": False} if isinstance(self, Function) else {}
    result = parent(*self.args, **held).diff(s)
    if parent is cls:
        return result
    given = {node for a in self.args for node in preorder_traversal(a)}
    return result.replace(
        lambda e: type(e) is parent and e not in given, lambda e: cls(*e.args)
    )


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

    def _eval_derivative(self, s):
        """The derivative by the chain rule, for a subclass's method to
        call (the engine applies the rule itself)."""
        if isinstance(self, DefinedFunction) and _native_owner(type(self), "fdiff"):
            return _parent_derivative(self, s)
        terms = []
        for i, a in enumerate(self.args, 1):
            da = a.diff(s)
            if da.is_zero:
                continue
            try:
                df = self.fdiff(i)
            except ArgumentIndexError:
                df = Function.fdiff(self, i)
            terms.append(df * da)
        return sum(terms, S.Zero)

    def _eval_evalf(self, prec):
        """The value by the class's ``_imp_``, or None. A subclass with a
        method of its own gets that here; for the others the engine
        evaluates."""
        from sympy_bela.core.numbers import Float

        cls = type(self)
        if _native_owner(cls, "_eval_evalf"):
            return super()._eval_evalf(prec)
        implementation = getattr(cls, "_imp_", None)
        if implementation is None:
            return None
        try:
            value = implementation(*[a.evalf(prec) for a in self.args])
            return Float(value, precision=prec)
        except (TypeError, ValueError):
            return None


_r._native_install(Function, "Function")


class UndefSageHelper:
    """Converts ``f`` and ``f(x)`` to SageMath, for ``f = Function("f")``.

    A descriptor, as the class ``f`` needs a conversion of its own: without
    one, ``f._sage_`` is the method for ``f(x)``."""

    def __get__(self, instance, owner):
        def convert():
            import sage.all as sage

            function = sage.function(owner.__name__)
            if instance is None:
                return function
            return function(*[arg._sage_() for arg in instance.args])

        return convert


# Sage puts a helper of its own here.
_undef_sage_helper = UndefSageHelper()


class _CurrentSageHelper:
    """The helper in place when it is asked for, whenever ``f`` was made."""

    def __get__(self, instance, owner):
        return _undef_sage_helper.__get__(instance, owner)


_current_sage_helper = _CurrentSageHelper()


class AppliedUndef(Function):
    """An undefined function applied to arguments: ``f(x)`` for
    ``f = Function("f")``."""

    __slots__ = ()
    _diff_wrt = True
    is_number = False
    _sage_ = _current_sage_helper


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


def _inherited_fact(fact):
    """``_eval_is_<fact>`` for a method of a subclass to call: the fact of
    the application of bela's own class."""

    def method(self):
        parent = _native_owner(type(self))
        return getattr(parent(*self.args, evaluate=False), "is_" + fact)

    method.__name__ = method.__qualname__ = "_eval_is_" + fact
    return method


for _fact in _r._fact_names():
    setattr(DefinedFunction, "_eval_is_" + _fact, _inherited_fact(_fact))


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
    _eval_derivative = _parent_derivative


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
