"""Canonical tensor products retain complete matrix/scalar argument state."""

from _native_case_types import ST, E

A = E("MatrixSymbol('A', 2, 3)")
B = E("MatrixSymbol('B', 4, 5)")
C = E("MatrixSymbol('C', 6, 7)")


def product(*args):
    return ST("tensor.functions.TensorProduct", *args)


CASES = [
    ("TensorProduct.rank", [product(A)], {}),
    ("TensorProduct.rank", [product(A, B)], {}),
    ("TensorProduct.rank", [product(2, A, B)], {}),
    ("TensorProduct.rank", [product(product(A, B), C)], {}),
]
