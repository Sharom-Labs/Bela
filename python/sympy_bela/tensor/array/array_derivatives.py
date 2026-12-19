"""Deferred explicit-array differentiation; symbolic matrix algebra is separate."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import Derivative


class ArrayDerivative(Derivative):
    is_scalar = False

    def __new__(cls, expr, *variables, **kwargs):
        evaluate = kwargs.get("evaluate", False)
        return _r._native_function("_slim_te1_array_derivative_new")(cls, expr, variables, evaluate)

    @property
    def shape(self):
        return _r._native_function("_slim_te1_array_derivative_shape")(self)

    def doit(self, **hints):
        return _r._native_function("_slim_te1_array_derivative_doit")(self, **hints)
