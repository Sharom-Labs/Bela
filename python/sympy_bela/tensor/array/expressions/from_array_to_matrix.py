"""``convert_array_to_matrix`` and its helpers (``sympy.tensor.array.
expressions.from_array_to_matrix``), native."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = ["convert_array_to_matrix"]


def _fn(name):
    def function(*args):
        return _r._native_function("_slim_te1_arrexpr_fn")(name, *args)

    function.__name__ = name
    return function


_array2matrix = _fn("_array2matrix")
_remove_trivial_dims = _fn("_remove_trivial_dims")
_support_function_tp1_recognize = _fn("_support_function_tp1_recognize")
_combine_removed = _fn("_combine_removed")
_array_contraction_to_diagonal_multiple_identity = _fn(
    "_array_contraction_to_diagonal_multiple_identity"
)
_remove_diagonalized_identity_matrices = _fn("_remove_diagonalized_identity_matrices")
_array_diag2contr_diagmatrix = _fn("_array_diag2contr_diagmatrix")
_a2m_mul = _fn("_a2m_mul")
_a2m_add = _fn("_a2m_add")
_a2m_trace = _fn("_a2m_trace")
_a2m_transpose = _fn("_a2m_transpose")


convert_array_to_matrix = _r._native_function(
    "convert_array_to_matrix", sys.modules[__name__]
)
identify_hadamard_products = _r._native_function(
    "identify_hadamard_products", sys.modules[__name__]
)
identify_removable_identity_matrices = _r._native_function(
    "identify_removable_identity_matrices", sys.modules[__name__]
)
remove_identity_matrices = _r._native_function(
    "remove_identity_matrices", sys.modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
_a2m_tensor_product = _r._native_function("_a2m_tensor_product", sys.modules[__name__])
