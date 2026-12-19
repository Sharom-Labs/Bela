"""The trace ``Tr``: a class shell over the Rust core
(``bela_physics::quantum::trace``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.qexpr import _method, _Registered

__all__ = ["Tr"]


class Tr(_Registered, Expr):
    """Generic Trace operation than can trace over a SymPy matrix,
    operators and outer products."""

    _q_role = "Tr"

    def __new__(cls, *args):
        # Objects outside SymPy with a ``trace()`` (numpy arrays, ...).
        if len(args) in (1, 2) and not isinstance(args[0], Basic):
            trace = getattr(args[0], "trace", None)
            if callable(trace):
                return trace()
            # A Python number is a scalar, returned as given.
            if isinstance(args[0], (int, float)) and not isinstance(args[0], bool):
                return args[0]
        return _qn.q_new(cls, args)

    @property
    def is_number(self):
        return True

    _hashable_content = _method("_hashable_content")


_r._native_install(Tr, "Tr")
