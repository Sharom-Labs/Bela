"""SymPy's ``sympy.utilities.decorator``: decorators for threading a
function over containers, memoized properties, deprecation and doctest
requirements. Python plumbing by nature (they wrap Python callables)."""

import inspect
import sys
import types
from functools import update_wrapper, wraps
from typing import TypeVar

from sympy_bela.utilities.exceptions import sympy_deprecation_warning

T = TypeVar("T")
"""A generic type"""


def threaded_factory(func, use_add):
    """A decorator applying ``func`` to the items of a matrix or an
    iterable, the sides of a relation, and (with ``use_add``) the terms of
    a sum."""
    from sympy_bela.core import sympify
    from sympy_bela.matrices import MatrixBase
    from sympy_bela.utilities.iterables import iterable

    @wraps(func)
    def threaded_func(expr, *args, **kwargs):
        def apply(f):
            return func(f, *args, **kwargs)

        if isinstance(expr, MatrixBase):
            return expr.applyfunc(apply)
        if iterable(expr):
            try:
                return expr.__class__([apply(f) for f in expr])
            except TypeError:
                return expr
        expr = sympify(expr)
        if use_add and expr.is_Add:
            return expr.__class__(*[apply(f) for f in expr.args])
        if expr.is_Relational:
            return expr.__class__(apply(expr.lhs), apply(expr.rhs))
        return apply(expr)

    return threaded_func


def threaded(func):
    """Thread ``func`` over sums, relations, matrices and iterables."""
    return threaded_factory(func, True)


def xthreaded(func):
    """Thread ``func`` over relations, matrices and iterables (not sums)."""
    return threaded_factory(func, False)


def conserve_mpmath_dps(func):
    """Restore ``mpmath.mp.dps`` after ``func`` returns."""
    import mpmath

    def func_wrapper(*args, **kwargs):
        saved = mpmath.mp.dps
        try:
            return func(*args, **kwargs)
        finally:
            mpmath.mp.dps = saved

    return update_wrapper(func_wrapper, func)


class no_attrs_in_subclass:
    """A descriptor that exists on ``cls`` only, not on its subclasses."""

    def __init__(self, cls, f):
        self.cls = cls
        self.f = f

    def __get__(self, instance, owner=None):
        if owner != self.cls:
            raise AttributeError
        if hasattr(self.f, "__get__"):
            return self.f.__get__(instance, owner)
        return self.f


def _dependencies_missing(dependencies):
    """Whether a doctest's requirements are unmet."""
    import importlib.util
    import shutil

    for exe in dependencies.get("executables", ()):
        if shutil.which(exe) is None:
            return True
    for mod in dependencies.get("modules", ()):
        if importlib.util.find_spec(mod) is None:
            return True
    version = dependencies.get("python_version")
    if version is not None and sys.version_info < tuple(version):
        return True
    ground = dependencies.get("ground_types")
    if ground is not None:
        from sympy_bela.external.gmpy import GROUND_TYPES

        if GROUND_TYPES not in ground:
            return True
    return False


def doctest_depends_on(
    exe=None, modules=None, disable_viewers=None, python_version=None, ground_types=None
):
    """Mark a function or class whose doctests need the given executables,
    modules, Python version or ground types."""
    given = {
        "executables": exe,
        "modules": modules,
        "disable_viewers": disable_viewers,
        "python_version": python_version,
        "ground_types": ground_types,
    }
    dependencies = {k: v for k, v in given.items() if v is not None}

    def skiptests():
        return _dependencies_missing(dependencies)

    def depends_on_deco(fn):
        fn._doctest_depends_on = dependencies
        fn.__doctest_skip__ = skiptests
        if inspect.isclass(fn):
            fn._doctest_depdends_on = no_attrs_in_subclass(fn, fn._doctest_depends_on)
            fn.__doctest_skip__ = no_attrs_in_subclass(fn, fn.__doctest_skip__)
        return fn

    return depends_on_deco


def public(obj: T) -> T:  # noqa: UP047 - SymPy's TypeVar `T` is public
    """Append the name of ``obj`` (a function or class) to its module's
    ``__all__``."""
    if isinstance(obj, types.FunctionType):
        ns, name = obj.__globals__, obj.__name__
    elif isinstance(obj, (type(type), type)):
        ns, name = sys.modules[obj.__module__].__dict__, obj.__name__
    else:
        raise TypeError(f"expected a function or a class, got {obj}")
    ns.setdefault("__all__", []).append(name)
    return obj


def memoize_property(propfunc):
    """A property computed once per instance and stored as
    ``_<name>``."""
    attrname = "_" + propfunc.__name__
    missing = object()

    @wraps(propfunc)
    def accessor(self):
        val = getattr(self, attrname, missing)
        if val is missing:
            val = propfunc(self)
            setattr(self, attrname, val)
        return val

    return property(accessor)


def deprecated(
    message, *, deprecated_since_version, active_deprecations_target, stacklevel=3
):
    """Warn with ``sympy_deprecation_warning(message, ...)`` whenever the
    decorated function is called or the decorated class instantiated."""
    kw = {
        "deprecated_since_version": deprecated_since_version,
        "active_deprecations_target": active_deprecations_target,
    }

    def warn():
        # Account for this shared helper frame as well as the wrapper.
        sympy_deprecation_warning(message, **kw, stacklevel=stacklevel + 1)

    def deprecated_decorator(wrapped):
        if not hasattr(wrapped, "__mro__"):

            @wraps(wrapped)
            def wrapper(*args, **kwargs):
                warn()
                return wrapped(*args, **kwargs)

            wrapper._sympy_deprecated_func = wrapped
            return wrapper

        ns = {
            "__doc__": wrapped.__doc__,
            "__module__": wrapped.__module__,
            "_sympy_deprecated_func": wrapped,
        }
        if "__new__" in wrapped.__dict__:

            def __new__(cls, *args, **kwargs):
                warn()
                return super(klass, cls).__new__(cls, *args, **kwargs)

            ns["__new__"] = __new__
        else:

            def __init__(self, *args, **kwargs):
                warn()
                super(klass, self).__init__(*args, **kwargs)

            ns["__init__"] = __init__
        klass = type(wrapped)("wrapper", (wrapped,), ns)
        klass.__name__ = wrapped.__name__
        return klass

    return deprecated_decorator
