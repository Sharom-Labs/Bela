"""Hadamard normalization and explicit matrix-sum rules."""

from _native_case_types import E, M, T

A = "MatrixSymbol('A', 2, 2)"
B = "MatrixSymbol('B', 2, 2)"
CASES = (
    [
        ("hadamard.canonicalize", [E(expr)], {})
        for expr in [
            f"HadamardProduct({A}, {A}, {B})",
            f"HadamardProduct({B}, HadamardProduct({A}, {B}))",
            f"HadamardProduct({A}, OneMatrix(2, 2))",
            f"HadamardProduct({A}, ZeroMatrix(2, 2))",
            "HadamardProduct(OneMatrix(2, 2), OneMatrix(2, 2))",
            A,
            "x",
            "sin(x)",
        ]
    ]
    + [
        ("matadd.merge_explicit", [E(expr)], {})
        for expr in [
            f"MatAdd({A}, ImmutableMatrix(((1,2),(3,4))), ImmutableMatrix(((0,1),(1,0))))",
            f"MatAdd({A}, {B})",
            f"MatAdd({A}, ImmutableMatrix(((1,2),(3,4))))",
            "x",
        ]
    ]
    + [
        ("matadd.combine", [cnt, mat], {})
        for cnt, mat in [
            (1, E(A)),
            (2, E(A)),
            (0, E(A)),
            (E("x"), E(A)),
            (2, M("((1,2),(3,4))")),
            (2, [1, 2]),
            (1, [1, 2]),
            (2, 3),
            (-1, [1, 2]),
            (False, [1, 2]),
            (E("Integer(2)"), [1, 2]),
            (E("x"), [1, 2]),
            (2, (1, 2)),
            (2, T("ab")),
            ([1, 2], 2),
            (T("a"), [1, 2]),
        ]
    ]
)
