"""Matrix refinement via the source applyfunc/lambda composition."""

from _native_case_types import E, M, T

CASES = []
for owner in ("MatrixBase", "MatrixOperations"):
    op = owner + ".refine"
    CASES.extend(
        [
            (op, [M([[1, 2], [3, 4]])], {}),
            (op, [M("((Abs(x), sqrt(x**2)),)"), E("Q.positive(x)")], {}),
            (op, [M("((Abs(x), sqrt(x**2)),)"), E("Q.real(x)")], {}),
            (op, [M("((sqrt(x**2),),)"), False], {}),
            (op, [M([])], {}),
            (op, [None], {}),
            (op, [1], {}),
            (op, [T("x")], {}),
            (op, [], {}),
        ]
    )
