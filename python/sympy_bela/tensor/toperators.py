"""SymPy's ``sympy.tensor.toperators``: ``PartialDerivative``, a shell over
its native node (``bela_core::tensor::tens::partial``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela.tensor.tensor import TensExpr, _m, _p

__all__ = ["PartialDerivative"]


class PartialDerivative(TensExpr):
    """Partial derivative of a tensor expression by tensors (or
    symbols)."""

    def __new__(cls, expr, *variables):
        return _r._native_function("_slim_te1_tens_new")("PartialDerivative", expr, *variables)

    coeff = _p("coeff")
    nocoeff = _p("nocoeff")
    expr = _p("expr")
    variables = _p("variables")
    get_indices = _m("get_indices")
    get_free_indices = _m("get_free_indices")
    _replace_indices = _m("_replace_indices")
    _perform_derivative = _m("_perform_derivative")

    @classmethod
    def _contract_indices_for_derivative(cls, expr, variables):
        return _r._native_function("_slim_te1_tens_fn")("_contract_indices_for_derivative", expr, variables)


_r._register_more({"PartialDerivative": PartialDerivative})

_r._native_install(PartialDerivative, "PartialDerivative")
