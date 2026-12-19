"""Column deletion: shared mutable inputs and functional immutable inputs."""

from _native_case_types import MM, E, T

CASES = [
    ("MatrixBase.col_del", [matrix, index], {})
    for matrix in [MM("((1,2,3),(4,5,6))"), E("ImmutableMatrix([[1,2,3],[4,5,6]])")]
    for index in [0, 1, -1, -3, -4, 3, True, 1.0, E("Integer(1)"), E("x"), T("bad")]
]
CASES += [
    ("MatrixBase.col_del", [MM("()"), 0], {}),
    ("MatrixBase.col_del", [E("ImmutableMatrix(0,3,[])"), 1], {}),
    ("MatrixBase.col_del", [E("ImmutableMatrix(3,0,[])"), 0], {}),
]
CASES += [
    ("MatrixBase.col_del", [matrix, index], {})
    for matrix in [MM("((1,2,3),(4,5,6))"), E("ImmutableMatrix([[1,2,3],[4,5,6]])")]
    for index in [1.5, E("Rational(1,2)")]
]

CASES += [
    ("MatrixBase.row_del", [matrix, index], {})
    for matrix in [MM("((1,2),(3,4),(5,6))"), E("ImmutableMatrix([[1,2],[3,4],[5,6]])")]
    for index in [
        0,
        1,
        -1,
        -3,
        -4,
        3,
        True,
        1.0,
        E("Integer(1)"),
        E("x"),
        T("bad"),
        1.5,
        E("Rational(1,2)"),
    ]
]
CASES += [
    ("MatrixBase.row_del", [MM("()"), 0], {}),
    ("MatrixBase.row_del", [E("ImmutableMatrix(3,0,[])"), 1], {}),
    ("MatrixBase.row_del", [E("ImmutableMatrix(0,3,[])"), 0], {}),
]
