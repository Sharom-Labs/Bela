"""SymPy's ``sympy.concrete.summations``: ``Sum``, ``summation`` and
``telescopic``. Evaluation and the methods are Rust
(``sympy_bela._sympy_bela.concrete``)."""

import sys
from builtins import abs as abs  # noqa: PLC0414
from importlib import import_module

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.concrete as _c
from sympy_bela.concrete.expr_with_intlimits import ExprWithIntLimits
from sympy_bela.concrete.expr_with_limits import AddWithLimits
from sympy_bela.core import Add as Add  # noqa: PLC0414
from sympy_bela.core import Dummy as Dummy  # noqa: PLC0414
from sympy_bela.core import S as S  # noqa: PLC0414
from sympy_bela.core.containers import Tuple
from sympy_bela.functions.combinatorial.factorials import factorial as factorial  # noqa: PLC0414

__all__ = ["Sum", "eval_sum_residue", "summation", "telescopic"]


def __getattr__(name):
    """Resolve calculus aliases after the numbers-to-Sum import cycle."""
    modules = {
        "bernoulli": "sympy_bela.functions.combinatorial.numbers",
        "Integral": "sympy_bela.integrals.integrals",
    }
    if name in modules:
        return getattr(import_module(modules[name]), name)
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


class Sum(AddWithLimits, ExprWithIntLimits):
    """An unevaluated sum: ``Sum(f, (i, a, b))`` is ``f`` summed over the
    integers ``i`` from ``a`` to ``b``; ``doit`` evaluates it."""

    __slots__ = ()

    def _eval_rewrite_as_Product(self, *args, **kwargs):
        return _c.sum_as_product(self)


summation = _r._native_function("summation", sys.modules[__name__])


def _dummy_with_inherited_properties_concrete(limits):
    """A Dummy with the assumptions of the variable of ``limits`` and those
    its bounds share, or None if that adds nothing."""
    return _c.dummy_with_inherited(Tuple(*limits))


_r._register_more({"Sum": Sum})
_r._native_install(Sum, "Sum")

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

eval_sum = _r4n._native_function("eval_sum", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

eval_sum_direct = _r4n._native_function("eval_sum_direct", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

eval_sum_hyper = _r4n._native_function("eval_sum_hyper", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

eval_sum_residue = _r4n._native_function("eval_sum_residue", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

eval_sum_symbolic = _r4n._native_function("eval_sum_symbolic", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

telescopic = _r4n._native_function("telescopic", _r4sys.modules[__name__])

import sys as _r4sys

import sympy_bela._sympy_bela as _r4n

telescopic_direct = _r4n._native_function("telescopic_direct", _r4sys.modules[__name__])

_r._native_install(Sum, "Sum")
