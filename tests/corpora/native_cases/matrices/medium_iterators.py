"""Nonzero item iteration over owned dense, sparse and immutable data."""

from _native_case_types import MM, E, M

OP = "MatrixBase.iter_items"
CASES = [
    (OP, [matrix], {})
    for matrix in [
        M("((0,1),(2,0))"),
        MM("((0,1),(2,0))"),
        E("ImmutableMatrix([[0,1],[2,0]])"),
        E("ImmutableSparseMatrix([[0,1],[2,0]])"),
        M("((x,0),(0,1/2))"),
        M("((1.0,0),(0,0.25))"),
        E("ImmutableMatrix(0,3,[])"),
        E("ImmutableMatrix(3,0,[])"),
        M("((0,0),(0,0))"),
    ]
]
CASES += [
    (OP, [], {}),
    (OP, [M("((1,),)"), 1], {}),
    (OP, [M("((1,),)")], {"unknown": True}),
]
