"""``FunctionClass`` and ``Application`` (SymPy's, of ``sympy.core.function``),
defined ahead of ``sympy_bela.core.function`` so that the Boolean functions,
loaded before it, can be applications too."""

from __future__ import annotations

import sympy_bela._sympy_bela.core.function as _f
from sympy_bela.core.basic import Basic


class FunctionClass(type):
    """The metaclass of functions: ``sin``, ``Function("f")`` and user
    ``Function`` subclasses. Creating a subclass of ``Function`` outside
    bela registers it with the Rust core, which then calls its ``eval``,
    ``_eval_is_*`` and ``fdiff`` methods."""

    __module__ = "sympy_bela.core.function"

    def __init__(cls, name, bases, ns, **kwargs):
        super().__init__(name, bases, ns)
        _f._class_created(cls, ns, kwargs)

    def __repr__(cls):
        return cls.__name__

    @property
    def xreplace(cls):
        """``f.xreplace(rule)`` for the function class ``f`` itself."""
        return lambda rule, **_: rule.get(cls, cls)

    nargs = property(_f.class_nargs, doc="The allowed numbers of arguments.")
    # A function class has no free symbols (only its applications do).
    free_symbols = property(lambda cls: set())


class Application(Basic, metaclass=FunctionClass):
    """A function applied to arguments: the base of ``Function`` and of the
    Boolean functions."""

    __module__ = "sympy_bela.core.function"
    __slots__ = ()
    is_Function = True
    nargs = property(_f.instance_nargs)
    __new__ = _f.application_new

    @classmethod
    def eval(cls, *args):
        """The value of ``cls(*args)``, or None to leave it unevaluated."""
