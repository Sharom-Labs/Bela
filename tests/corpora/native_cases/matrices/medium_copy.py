"""Matrix copy values, empty shapes and concrete matrix models."""

from _native_case_types import MM, E, M

CASES = [
    ("MatrixBase.copy", [matrix], {})
    for matrix in [
        M("((1,2),(3,4))"),
        MM("((1,2),(3,4))"),
        M("((x,0),(0,1/2))"),
        E("ImmutableMatrix([[1,2],[3,4]])"),
        E("SparseMatrix([[0,2],[0,0]])"),
        E("ImmutableSparseMatrix([[0,2],[0,0]])"),
        E("Matrix(0,3,[])"),
        E("Matrix(3,0,[])"),
        E("Matrix([])"),
    ]
]

CASES += [("MutableRepMatrix.copy", args, kwargs) for _, args, kwargs in list(CASES)]

CASES += [
    ("RepMatrix.copy", args, kwargs)
    for op, args, kwargs in list(CASES)
    if op == "MatrixBase.copy"
]
