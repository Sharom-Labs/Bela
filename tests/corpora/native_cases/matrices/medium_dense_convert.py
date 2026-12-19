"""Fresh dense mutable copies of concrete matrix receivers."""

from _native_case_types import MM, E, M

OP = "DenseMatrix.as_mutable"
CASES = [
    (OP, [matrix], {})
    for matrix in [
        M("((1,2),(3,4))"),
        MM("((1,2),(3,4))"),
        E("ImmutableMatrix([[1,2],[3,4]])"),
        E("ImmutableSparseMatrix([[0,2],[0,0]])"),
        E("ImmutableMatrix(0,3,[])"),
        E("ImmutableMatrix(3,0,[])"),
        M("((x, 1/2),(I, 0.25))"),
    ]
]
CASES += [
    (OP, [], {}),
    (OP, [M("((1,),)"), 1], {}),
    (OP, [M("((1,),)")], {"unknown": True}),
]
