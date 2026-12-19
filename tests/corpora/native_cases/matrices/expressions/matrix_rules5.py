"""Kronecker argument validation, including short-circuiting and raw scalars."""

from _native_case_types import E, M

CASES = [
    ("validate", args, {})
    for args in [
        [],
        [E("MatrixSymbol('A', 2, 3)")],
        [E("MatrixSymbol('A', 2, 3)"), M("((1,2),)")],
        [E("Identity(2)"), E("ZeroMatrix(3, 4)")],
        [E("x")],
        [E("Integer(1)")],
        [1],
        [None],
        [False],
        [E("x"), None],
    ]
]

for method in ["has_matching_shape", "structurally_equal"]:
    for left, right in [
        (
            "KroneckerProduct(MatrixSymbol('A', 2, 3), MatrixSymbol('B', 3, 2))",
            "KroneckerProduct(MatrixSymbol('C', 3, 2), MatrixSymbol('D', 2, 3))",
        ),
        (
            "KroneckerProduct(MatrixSymbol('A', 2, 3), MatrixSymbol('B', 3, 2))",
            "KroneckerProduct(MatrixSymbol('C', 2, 3), MatrixSymbol('D', 3, 2))",
        ),
        (
            "KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 3, 3))",
            "KroneckerProduct(MatrixSymbol('C', 3, 3), MatrixSymbol('D', 2, 2))",
        ),
        (
            "KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 3, 3))",
            "KroneckerProduct(MatrixSymbol('C', 2, 2), MatrixSymbol('D', 3, 3))",
        ),
        ("KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 3, 3))", "x"),
        (
            "KroneckerProduct(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 3, 3))",
            "MatrixSymbol('C', 6, 6)",
        ),
    ]:
        CASES.append((f"KroneckerProduct.{method}", [E(left), E(right)], {}))
