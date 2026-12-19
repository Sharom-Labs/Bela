"""Permutation/block decompositions of matrix graphs."""

from _native_case_types import ST, E, M

CASES = [
    ("MatrixBase.connected_components_decomposition", [M(matrix)], {})
    for matrix in [
        "((1,0,2),(0,3,0),(4,0,5))",
        "((1,0),(0,2))",
        "((1,1),(0,2))",
        "()",
        "((1,2,3),)",
    ]
] + [
    (
        "MatrixBase.strongly_connected_components_decomposition",
        [M(matrix)],
        {"lower": lower},
    )
    for matrix in ["((1,1),(0,2))", "((1,0,2),(0,3,0),(4,0,5))", "()"]
    for lower in [True, False]
]

CASES += [
    (
        "MatrixElement.doit",
        [ST("_matrix_element", E(parent), 0, 1)],
        {"deep": deep},
    )
    for parent in [
        "MatrixSymbol('A', 2, 2)",
        "MatMul(MatrixSymbol('A', 2, 2), MatrixSymbol('B', 2, 2))",
        "Transpose(MatrixSymbol('A', 2, 2))",
    ]
    for deep in [True, False]
]
