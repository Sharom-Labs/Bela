"""Reviewed shared-API cases: matrices/expressions."""

from _native_case_types import (
    C,
    E,
)

CASES = [
    # round 6A: matrix expressions
    (
        "MatrixExpr.doit",
        [E("Transpose(MatrixSymbol('A', 2, 2)*MatrixSymbol('B', 2, 2))")],
        {},
    ),
    (
        "MatrixExpr.doit",
        [E("Inverse(MatrixSymbol('A', 2, 2)*MatrixSymbol('B', 2, 2))")],
        {"inv_expand": False},
    ),
    ("MatPow.doit", [E("MatPow(Matrix([[1, 2], [3, 4]]), 2)")], {}),
    ("MatMul.doit", [E("MatMul(Matrix([[1, 2], [3, 4]]), Matrix([[1], [1]]))")], {}),
    (
        "MatAdd.doit",
        [E("MatAdd(Matrix([[1, 2], [3, 4]]), Matrix([[1, 1], [1, 1]]))")],
        {},
    ),
    ("Transpose.doit", [E("Transpose(Matrix([[1, 2], [3, 4]]))")], {}),
    ("Adjoint.doit", [E("Adjoint(Matrix([[1, I], [3, 4]]))")], {}),
    ("Inverse.doit", [E("Inverse(Matrix([[1, 2], [3, 4]]))")], {}),
    ("Inverse.doit", [E("Inverse(Matrix([[1, 2], [3, 4]]))")], {"inv_expand": False}),
    ("Trace.doit", [E("Trace(Matrix([[1, 2], [3, 4]]))")], {}),
    ("Determinant.doit", [E("Determinant(Matrix([[1, 2], [3, 4]]))")], {}),
    (
        "HadamardProduct.doit",
        [E("HadamardProduct(Matrix([[1, 2], [3, 4]]), Matrix([[1, 2], [3, 4]]))")],
        {},
    ),
    (
        "KroneckerProduct.doit",
        [E("KroneckerProduct(Matrix([[1, 2]]), Matrix([[1], [2]]))")],
        {},
    ),
    ("MatrixExpr.inv", [E("MatrixSymbol('A', 2, 2)")], {}),
    ("MatrixExpr.inverse", [E("MatrixSymbol('A', 2, 2)*MatrixSymbol('B', 2, 2)")], {}),
    ("MatrixExpr.det", [E("MatrixSymbol('A', 2, 2)")], {}),
    ("MatrixExpr.as_explicit", [E("MatrixSymbol('A', 2, 2)")], {}),
    (
        "MatrixExpr.transpose",
        [E("MatrixSymbol('A', 2, 3)*MatrixSymbol('B', 3, 2)")],
        {},
    ),
    ("MatrixExpr.conjugate", [E("MatrixSymbol('A', 2, 2)")], {}),
    ("MatrixExpr.adjoint", [E("MatrixSymbol('A', 2, 2)")], {}),
    (
        "MatMul.expand",
        [
            E(
                "MatrixSymbol('A', 2, 2)*(MatrixSymbol('B', 2, 2) + MatrixSymbol('C', 2, 2))"
            )
        ],
        {},
    ),
    (
        "MatAdd.expand",
        [
            E(
                "MatrixSymbol('A', 2, 2)*(MatrixSymbol('B', 2, 2) + MatrixSymbol('C', 2, 2)) + MatrixSymbol('C', 2, 2)"
            )
        ],
        {},
    ),
    ("trace", [E("MatrixSymbol('A', 2, 2) + MatrixSymbol('B', 2, 2)")], {}),
    ("trace", [E("Matrix([[1, 2], [3, 4]])")], {}),
    ("det", [E("Matrix([[1, 2], [3, 4]])")], {}),
    ("det", [E("MatrixSymbol('A', 2, 2)")], {}),
    (
        "block_collapse",
        [
            E(
                "BlockMatrix([[MatrixSymbol('A', 2, 2), MatrixSymbol('B', 2, 2)]])*BlockMatrix([[MatrixSymbol('C', 2, 2)], [MatrixSymbol('D', 2, 2)]])"
            )
        ],
        {},
    ),
    ("kronecker_product", [E("Matrix([[1, 2]])"), E("Matrix([[1], [2]])")], {}),
    (
        "kronecker_product",
        [E("MatrixSymbol('A', 2, 2)"), E("MatrixSymbol('B', 2, 2)")],
        {},
    ),
    (
        "hadamard_product",
        [E("MatrixSymbol('A', 2, 2)"), E("MatrixSymbol('B', 2, 2)")],
        {},
    ),
    ("hadamard_product", [], {}),
    ("Trace.as_explicit", [E("Trace(MatrixSymbol('A', 2, 2))")], {}),
    ("DiagMatrix.as_explicit", [E("DiagMatrix(Matrix([1, 2]))")], {}),
    ("OneMatrix.as_explicit", [E("OneMatrix(2, 3)")], {}),
    # round 16A: MatrixExpr.applyfunc (ElementwiseApplyFunction)
    ("MatrixExpr.applyfunc", [E("MatrixSymbol('X', 2, 2)"), C("sin")], {}),
    ("MatrixExpr.applyfunc", [E("MatrixSymbol('X', 2, 2)"), E("Lambda(x, x + 1)")], {}),
    (
        "MatrixExpr.applyfunc",
        [E("MatrixSymbol('X', 2, 2)"), E("Lambda((x, y), x + y)")],
        {},
    ),
    ("MatrixExpr.applyfunc", [E("MatrixSymbol('X', 2, 2)"), C("atan2")], {}),
    ("MatrixExpr.applyfunc", [E("MatrixSymbol('X', 1, 1)"), C("exp")], {}),
    ("MatrixExpr.applyfunc", [E("Transpose(MatrixSymbol('X', 2, 3))"), C("cos")], {}),
    (
        "MatrixExpr.applyfunc",
        [E("MatrixSymbol('X', 2, 2)*MatrixSymbol('Y', 2, 2)"), C("exp")],
        {},
    ),
    ("MatrixExpr.applyfunc", [E("MatrixSymbol('X', 2, 2)"), 3], {}),
]
