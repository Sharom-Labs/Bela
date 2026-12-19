"""The Gruntz algorithm's building blocks, as ``sympy.series.gruntz`` has
them: ``mrv``, ``rewrite``, ``mrv_leadterm``, ``sign``, ``compare``,
``limitinf`` and ``gruntz``."""

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.series import gruntz
from sympy_bela.core import Dummy, sympify  # noqa: F401 (SubsSet's `Dummy()`)

__all__ = [
    "SubsSet",
    "compare",
    "gruntz",
    "limitinf",
    "mrv",
    "mrv_leadterm",
    "rewrite",
    "sign",
]


class SubsSet(dict):
    """The most rapidly varying subexpressions and the dummies standing for
    them (a dict), with ``rewrites``: the rewrites of those dummies.

    A dict subclass, as in SymPy; its methods are the shared native
    operations (``docs/design/general-capabilities.md``)."""


_r._native_install(SubsSet, "SubsSet")


compare = _r._native_function("compare", sys.modules[__name__])
limitinf = _r._native_function("limitinf", sys.modules[__name__])
mrv_leadterm = _r._native_function("mrv_leadterm", sys.modules[__name__])
sign = _r._native_function("sign", sys.modules[__name__])
moveup = _r._native_function("moveup", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
mrv = _r._native_function("mrv", sys.modules[__name__])
rewrite = _r._native_function("rewrite", sys.modules[__name__])
