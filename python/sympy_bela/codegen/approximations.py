"""SymPy's ``sympy.codegen.approximations``: optimizations approximating
expressions within bounds (``SumApprox``, ``SeriesApprox``). Their values
are computed through the shared native operation table."""

import math

from sympy_bela.calculus.singularities import is_decreasing, is_increasing  # noqa: F401
from sympy_bela.codegen.rewriting import Optimization
from sympy_bela.core.function import UndefinedFunction  # noqa: F401 - native query binding
from sympy_bela.sets.sets import Interval  # noqa: F401


class SumApprox(Optimization):
    """Approximates sum by neglecting small terms."""

    def __init__(self, bounds, reltol, **kwargs):
        super().__init__(**kwargs)
        self.bounds = bounds
        self.reltol = reltol

    def __call__(self, expr):
        return expr.factor().replace(self.query, lambda arg: self.value(arg))


class SeriesApprox(Optimization):
    """Approximates functions by expanding them as a series."""

    def __init__(self, bounds, reltol, max_order=4, n_point_checks=4, **kwargs):
        super().__init__(**kwargs)
        self.bounds = bounds
        self.reltol = reltol
        self.max_order = max_order
        if n_point_checks % 2 == 1:
            raise ValueError("Checking the solution at expansion point is not helpful")
        self.n_point_checks = n_point_checks
        self._prec = math.ceil(-math.log10(self.reltol))

    def __call__(self, expr):
        return expr.factor().replace(self.query, lambda arg: self.value(arg))


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(SeriesApprox, "SeriesApprox")


# Shared-table operations (scaffolded by just/native/new_op.py).

_r._native_install(SumApprox, "SumApprox")
