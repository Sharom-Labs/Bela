"""``sympy.assumptions.assume``: predicates, applied predicates and the
assumptions context.

The built-in predicates (``Q.positive``, ...), ``Predicate("P")`` and
applied predicates are Rust expressions (``bela_assumptions``);
the classes here are their Python faces. A subclass of ``Predicate``
defined by user code is a user class whose handlers (registered with
``register``) Rust calls back.
"""

from __future__ import annotations

import os
import sys
from contextlib import contextmanager

import sympy_bela._sympy_bela as _r

_sv1_apply = _r._native_function("slim_sv1_apply_predicate")
_sv1_eval = _r._native_function("slim_sv1_eval_ask")
from sympy_bela.core._boolalg import Boolean
from sympy_bela.core.sympify import _sympify
from sympy_bela.multipledispatch.dispatcher import Dispatcher
from sympy_bela.strings import Str
from sympy_bela.utilities.exceptions import sympy_deprecation_warning
from sympy_bela.utilities.iterables import is_sequence  # noqa: F401

__all__ = [
    "AppliedPredicate",
    "AssumptionsContext",
    "Predicate",
    "UndefinedPredicate",
    "assuming",
    "global_assumptions",
]


class AssumptionsContext(set):
    """A set of default assumptions applied by ``ask()``; the default
    context is ``global_assumptions``.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.assumptions import global_assumptions
    >>> from sympy_bela.abc import x
    >>> global_assumptions.add(Q.real(x))
    >>> ask(Q.real(x))
    True
    >>> global_assumptions.clear()
    """

    def _sympystr(self, printer):
        if not self:
            return f"{self.__class__.__name__}()"
        return f"{self.__class__.__name__}({printer._print_set(self)})"

    def __repr__(self):
        from sympy_bela.printing.str import sstr

        return sstr(self)

    __str__ = __repr__


_r._native_install(AssumptionsContext, "AssumptionsContext")

global_assumptions = AssumptionsContext()


def _arg(a):
    """An argument for Rust: Python bools as ``true``/``false``."""
    return _sympify(a)


class AppliedPredicate(Boolean):
    """A predicate applied to arguments, as ``Q.integer(1)``; ``ask()``
    evaluates it.

    >>> from sympy_bela.sympy import Q, ask
    >>> Q.integer(1).function
    Q.integer
    >>> Q.integer(1).arguments
    (1,)
    >>> ask(Q.integer(1))
    True
    """

    __slots__ = ()

    def __new__(cls, predicate, *args):
        if not isinstance(predicate, Predicate):
            raise TypeError(f"{predicate} is not a Predicate.")
        return _sv1_apply(predicate, [_sympify(a) for a in args])

    @property
    def arg(self):
        """The argument of a unary predicate."""
        args = self.args
        if len(args) == 2:
            return args[1]
        raise TypeError("'arg' property is allowed only for unary predicates.")

    @property
    def function(self):
        """The predicate."""
        return self.args[0]

    @property
    def arguments(self):
        """The arguments the predicate is applied to."""
        return self.args[1:]

    def _eval_ask(self, assumptions):
        return _sv1_eval(self, _arg(assumptions), list(global_assumptions))

    @property
    def binary_symbols(self):
        from sympy_bela.core import S

        from .ask import Q

        if self.function == Q.is_true:
            i = self.arguments[0]
            if i.is_Boolean or i.is_Symbol:
                return i.binary_symbols
        if self.function in (Q.eq, Q.ne) and (
            S.true in self.arguments or S.false in self.arguments
        ):
            if self.arguments[0].is_Symbol:
                return {self.arguments[0]}
            elif self.arguments[1].is_Symbol:
                return {self.arguments[1]}
        return set()


class PredicateMeta(type):
    """Gives each predicate class an empty ``handler`` dispatcher (for the
    handlers user code registers) unless it defines one."""

    def __new__(cls, clsname, bases, dct):
        if "handler" not in dct:
            name = f"Ask{clsname.capitalize()}Handler"
            dct["handler"] = Dispatcher(name, doc=f"Handler for key {name}")
        return super().__new__(cls, clsname, bases, dct)


class Predicate(Boolean, metaclass=PredicateMeta):
    """Base class for mathematical predicates; ``Predicate("P")`` makes an
    ``UndefinedPredicate``.

    Applying a predicate gives an ``AppliedPredicate``, which ``ask()``
    evaluates by the predicate's handlers and logical inference. Handlers
    for new types are added with ``register``.

    >>> from sympy_bela.sympy import Q, ask
    >>> ask(Q.prime(7))
    True
    """

    is_Atom = True
    _bela_predicate = True

    def __new__(cls, *args, **kwargs):
        if cls is Predicate:
            return UndefinedPredicate(*args, **kwargs)
        name = _builtin_name(cls)
        if name is not None:
            return _r._predicate(name)
        return super().__new__(cls, *args)

    @property
    def name(self):
        # May be overridden
        return type(self).__name__

    @classmethod
    def register(cls, *types, **kwargs):
        """Register a handler for the signature ``types``."""
        if cls.handler is None:
            raise TypeError(f"{type(cls)} cannot be dispatched.")
        name = _builtin_name(cls)
        if name is not None:
            _r._mark_user_handlers(name)
        return cls.handler.register(*types, **kwargs)

    def __call__(self, *args):
        return _sv1_apply(self, [_sympify(a) for a in args])

    def _sympystr(self, printer):
        return f"Q.{self.name}"

    def _latex(self, printer):
        return rf"\operatorname{{Q}}_{{\text{{{printer._print(Str(str(self.name)))}}}}}"


def _builtin_name(cls):
    """The ``Q`` attribute of a built-in predicate class, else None."""
    if not _r.naming._bela_module(cls).startswith("sympy_bela.assumptions"):
        return None
    return _r._predicate_name_of_class(cls.__name__)


class UndefinedPredicate(Predicate):
    """A predicate without a handler, made by ``Predicate(name)``; only the
    SAT solver can evaluate it.

    >>> from sympy_bela.sympy import Predicate, Q
    >>> Q.P = Predicate('P')
    >>> Q.P.name
    Str('P')
    """

    handler = None

    def __new__(cls, name, handlers=None):
        # "handlers" supports the old (deprecated) AskHandler design
        if isinstance(name, Str):
            name = name.name
        obj = _r._undefined_predicate(name)
        if handlers:
            _HANDLERS.setdefault(obj, []).extend(handlers)
        return obj

    @property
    def name(self):
        return self.args[0]

    @property
    def handlers(self):
        return _HANDLERS.setdefault(self, [])

    def __getnewargs__(self):
        return (self.name,)

    def add_handler(self, handler):
        sympy_deprecation_warning(
            """
            The AskHandler system is deprecated. Predicate.add_handler()
            should be replaced with the multipledispatch handler of Predicate.
            """,
            deprecated_since_version="1.8",
            active_deprecations_target="deprecated-askhandler",
        )
        self.handlers.append(handler)

    def remove_handler(self, handler):
        sympy_deprecation_warning(
            """
            The AskHandler system is deprecated. Predicate.remove_handler()
            should be replaced with the multipledispatch handler of Predicate.
            """,
            deprecated_since_version="1.8",
            active_deprecations_target="deprecated-askhandler",
        )
        self.handlers.remove(handler)


#: The deprecated AskHandler classes of the undefined predicates.
_HANDLERS: dict = {}


def _caller_level():
    """The ``stacklevel`` of the first frame outside this package, for a
    warning raised from ``_deprecated_eval`` (``ask`` is native: no
    Python frame of its own; ``Predicate.eval`` is one)."""
    here = os.path.dirname(__file__)
    frame, level = sys._getframe(1).f_back, 3
    while frame is not None and frame.f_code.co_filename.startswith(here):
        frame, level = frame.f_back, level + 1
    return level


def _deprecated_eval(pred, expr, assumptions):
    """``UndefinedPredicate.eval`` of the deprecated AskHandler design: the
    handler classes' methods named after the classes of ``expr``'s MRO."""
    sympy_deprecation_warning(
        """
        The AskHandler system is deprecated. Evaluating UndefinedPredicate
        objects should be replaced with the multipledispatch handler of
        Predicate.
        """,
        deprecated_since_version="1.8",
        active_deprecations_target="deprecated-askhandler",
        stacklevel=_caller_level(),
    )
    res = None
    for handler in _HANDLERS.get(pred, ()):
        for subclass in type(expr).__mro__:
            eval_ = getattr(handler, subclass.__name__, None)
            if eval_ is None:
                continue
            res = eval_(expr, assumptions)
            if res is not None:
                break
    return res


def _user_eval(pred, args, assumptions):
    """The hook Rust calls for user predicates and for the user handlers of
    built-in ones; ``NotImplemented`` when no user handler applies."""
    if isinstance(pred, UndefinedPredicate):
        return _deprecated_eval(pred, args[0], assumptions)
    from .relation.binrel import BinaryRelation

    handler = type(pred).handler
    default_eval = (
        BinaryRelation.eval if isinstance(pred, BinaryRelation) else Predicate.eval
    )
    if type(pred).eval is not default_eval and _builtin_name(type(pred)) is None:
        return pred.eval(args, assumptions)
    relation = len(args) == 2 and _builtin_name(type(pred)) is None and _is_binrel(pred)
    if relation:
        # BinaryRelation.eval: structurally equal sides (not NaN) decide a
        # relation that states its reflexivity.
        lhs, rhs = args
        from sympy_bela.core import S

        nan = S.NaN
        reflexive = pred.is_reflexive
        if reflexive is not None and lhs is not nan and rhs is not nan and lhs == rhs:
            return bool(reflexive)
    if handler is None:
        return None
    if (
        _builtin_name(type(pred)) is not None
        and handler.dispatch(*[type(a) for a in args]) is None
    ):
        return NotImplemented
    try:
        ret = handler(*args, assumptions=assumptions)
        types = tuple(type(a) for a in args)
        if (
            ret is None
            and relation
            and pred.is_reflexive
            and handler.dispatch(*types) is not handler.dispatch(*types[::-1])
        ):
            ret = handler(*args[::-1], assumptions=assumptions)
        return ret
    except NotImplementedError:
        return None


def _is_binrel(pred):
    from .relation.binrel import BinaryRelation

    return isinstance(pred, BinaryRelation)


def _user_refine(expr, assumptions):
    """The hook Rust calls for the ``_eval_refine`` of user classes."""
    method = getattr(expr, "_eval_refine", None)
    if method is None:
        return None
    r = method(assumptions)
    return None if r is None else _sympify(r)


_r._set_assume_hook(_user_eval)
_r._set_refine_hook(_user_refine)


@contextmanager
def assuming(*assumptions):
    """A context manager adding ``assumptions`` to ``global_assumptions``.

    >>> from sympy_bela.sympy import assuming, Q, ask
    >>> from sympy_bela.abc import x, y
    >>> print(ask(Q.integer(x + y)))
    None
    >>> with assuming(Q.integer(x), Q.integer(y)):
    ...     print(ask(Q.integer(x + y)))
    True
    """
    old_global_assumptions = global_assumptions.copy()
    try:
        global_assumptions.update(assumptions)
        yield
    finally:
        global_assumptions.clear()
        global_assumptions.update(old_global_assumptions)


# Shared-table operations (scaffolded by just/native/new_op.py).
_r._native_install(Predicate, "Predicate")
