"""``sympy.assumptions.handlers.common``: the deprecated ``AskHandler``
classes and ``test_closed_group``. The handlers of ``Q.commutative`` and
``Q.is_true`` are in Rust (``bela_assumptions::handlers``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

from ..predicates.common import CommutativePredicate, IsTruePredicate

__all__ = [
    "AskHandler",
    "CommonHandler",
    "CommutativePredicate",
    "IsTruePredicate",
    "test_closed_group",
]


class AskHandler:
    """Base class that all Ask Handlers must inherit (deprecated)."""

    def __new__(cls, *args, **kwargs):
        sympy_deprecation_warning(
            """
            The AskHandler system is deprecated. The AskHandler class should
            be replaced with the multipledispatch handler of Predicate
            """,
            deprecated_since_version="1.8",
            active_deprecations_target="deprecated-askhandler",
        )
        return super().__new__(cls, *args, **kwargs)


class CommonHandler(AskHandler):
    """Defines some useful methods common to most Handlers (deprecated)."""


test_closed_group = _r._native_function(
    "test_closed_group", __import__("sys").modules[__name__]
)


ask_all = _r._native_function("ask_all", __import__("sys").modules[__name__])
ask_any = _r._native_function("ask_any", __import__("sys").modules[__name__])

_r._native_install(CommonHandler, "CommonHandler")
CommonHandler.NaN = CommonHandler.AlwaysFalse
