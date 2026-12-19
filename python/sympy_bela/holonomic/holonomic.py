"""Holonomic functions and differential operators (Rust:
``sympy_bela._sympy_bela.holonomic``)."""

import sympy_bela._sympy_bela.holonomic.holonomic as _h
from sympy_bela._sympy_bela.holonomic.holonomic import (
    DifferentialOperator,
    DifferentialOperatorAlgebra,
    DifferentialOperators,
    HolonomicFunction,
    expr_to_holonomic,
    from_hyper,
)
from sympy_bela.polys.domains import QQ
from sympy_bela.polys.fields import FracElement  # noqa: F401 - live source class binding
from sympy_bela.polys.polyclasses import DMF  # noqa: F401 - live source helper binding
from sympy_bela.polys.rings import PolyElement  # noqa: F401 - live source class binding
from sympy_bela.sympy import S, roots, sympify  # noqa: F401 - live source helper bindings

from .holonomicerrors import (
    NotHolonomicError,
    NotHyperSeriesError,
    NotPowerSeriesError,
    SingularityError,
)
from .recurrence import HolonomicSequence, RecurrenceOperator, RecurrenceOperators


def from_meijerg(func, x0=0, evalf=False, initcond=True, domain=QQ):
    """Converts a Meijer G-function to Holonomic."""
    return _h.from_meijerg(func, x0, evalf, initcond, domain)


__all__ = [
    "DifferentialOperator",
    "DifferentialOperatorAlgebra",
    "DifferentialOperators",
    "HolonomicFunction",
    "HolonomicSequence",
    "NotHolonomicError",
    "NotHyperSeriesError",
    "NotPowerSeriesError",
    "RecurrenceOperator",
    "RecurrenceOperators",
    "SingularityError",
    "expr_to_holonomic",
    "from_hyper",
    "from_meijerg",
]


from sympy_bela.core.symbol import Dummy as _Dummy

x_1 = _Dummy("x_1")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

DMFdiff = _r._native_function("DMFdiff", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
DMFsubs = _r._native_function("DMFsubs", _sys.modules[__name__])

_r._native_install(HolonomicFunction, "HolonomicFunction")
_r._native_install(DifferentialOperator, "DifferentialOperator")
