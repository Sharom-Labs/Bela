"""``QExpr``, the base class of quantum objects: class shells over the
Rust core (``bela_physics::quantum``).

Every quantum class registers with the core (its built-in quantum classes
and the methods a user's subclass defines), so the core's algorithms reach
a user's ``_eval_commutator_Foo`` or ``_apply_operator_Bar``.
"""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr

__all__ = ["QExpr", "QuantumError"]


class QuantumError(Exception):
    pass


def _qsympify_sequence(seq):
    """Strings to symbols, sequences to ``Tuple`` and anything else
    sympified, as the arguments of a ``QExpr``."""
    return tuple(_qn.q_sympify_sequence(seq))


class _Registered:
    """Registers each subclass with the core (``_q_role`` names a
    built-in class)."""

    def __init_subclass__(cls, **kwargs):
        super().__init_subclass__(**kwargs)
        if hasattr(cls, "_q_role"):
            _r._q_register(cls)

    def doit(self, **hints):
        return _qn.q_attr(self, "doit")


def _method(name):
    def method(self, *args, **options):
        return _qn.q_method(self, name, *args, **options)

    method.__name__ = name
    return method


class QExpr(_Registered, Expr):
    """A base class for all quantum object like operators and states."""

    _q_role = "QExpr"
    is_commutative = False
    _label_separator = ""

    def __new__(cls, *args, **kwargs):
        return _qn.q_new(cls, args)

    @classmethod
    def _new_rawargs(cls, hilbert_space, *args, **old_assumptions):
        return _qn.q_raw(cls, args)

    @property
    def label(self):
        return _qn.q_attr(self, "label")

    @property
    def hilbert_space(self):
        return _qn.q_attr(self, "hilbert_space")

    @property
    def is_symbolic(self):
        return True

    @classmethod
    def default_args(cls):
        return tuple(_qn.q_default_args(cls))

    @classmethod
    def _eval_args(cls, args):
        return _qsympify_sequence(args)


_r._q_register(QExpr)


def dispatch_method(self, basename, arg, **options):
    """``self.<basename>_<class of arg>(arg, **options)``."""
    return _qn.q_dispatch(self, basename, arg, **options)


def split_commutative_parts(e):
    """Split into commutative and non-commutative parts."""
    c_part, nc_part = e.args_cnc()
    return list(c_part), nc_part


def split_qexpr_parts(e):
    """Split an expression into Expr and noncommutative QExpr parts."""
    expr_part = [a for a in e.args if not isinstance(a, QExpr)]
    qexpr_part = [a for a in e.args if isinstance(a, QExpr)]
    return expr_part, qexpr_part


# Private shared constructor for native clients; keep the faster public __new__.
_quantum_new = _r._native_function("_quantum_new", _sys.modules[__name__])
