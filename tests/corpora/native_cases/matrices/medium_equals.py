"""Explicit, symbolic and shape-rejecting matrix-expression equality."""

from _native_case_types import MM, E, M

CASES = [
    ("MatrixExpr.equals", [E(left), right], {})
    for left in ["Identity(2)", "ZeroMatrix(2,2)", "MatrixSymbol('A',2,2)"]
    for right in [
        E("Identity(2)"),
        E("MatrixSymbol('A',2,2)"),
        E("MatrixSymbol('B',2,2)"),
        M("((1,0),(0,1))"),
        E("Identity(3)"),
        None,
        1,
        [[1, 0], [0, 1]],
    ]
]
CASES += [
    ("MatrixExpr.equals", [E("MatrixSymbol('A',n,n)"), None], {}),
    ("MatrixExpr.equals", [E("Identity(0)"), E("Identity(0)")], {}),
    (
        "MatrixExpr.equals",
        [E("MatrixSymbol('A',2,2)")],
        {"other": E("MatrixSymbol('A',2,2)")},
    ),
]

CASES += [
    ("BlockMatrix.equals", [E(left), right], {})
    for left in [
        "BlockMatrix(((Identity(2),),))",
        "BlockMatrix(((MatrixSymbol('A',2,2),),))",
    ]
    for right in [
        E("BlockMatrix(((Identity(2),),))"),
        E("BlockDiagMatrix(Identity(2))"),
        E("BlockMatrix(((Identity(1),ZeroMatrix(1,1)),(ZeroMatrix(1,1),Identity(1))))"),
        E("MatrixSymbol('A',2,2)"),
        E("MatrixSymbol('B',2,2)"),
        E("Identity(3)"),
        None,
    ]
]
CASES += [
    (
        "BlockMatrix.equals",
        [
            E("BlockMatrix(((MatrixSymbol('A',n,n),),))"),
            E("BlockMatrix(((MatrixSymbol('A',n,n),),))"),
        ],
        {},
    ),
    ("BlockMatrix.equals", [E("BlockMatrix(((MatrixSymbol('A',n,n),),))"), None], {}),
    ("BlockMatrix.equals", [E("Identity(2)"), E("Identity(2)")], {}),
    (
        "BlockMatrix.equals",
        [E("BlockMatrix(((Identity(2),),))")],
        {"other": E("Identity(2)")},
    ),
]

CASES += [
    ("RepMatrix.equals", [matrix, other], {"failing_expression": failing})
    for matrix in [MM("((x*(x-1),),(0,))"), E("ImmutableMatrix([x*(x-1),0])")]
    for other in [M("((x**2-x,),(0,))"), M("((x**2-x,),(1,))"), M("((x,),)"), None]
    for failing in [False, True]
]
CASES += [
    ("RepMatrix.equals", [M(left), M(right), failing], {})
    for left, right in [("((f(x),),)", "((g(x),),)"), ("((f(x),1),)", "((g(x),2),)")]
    for failing in [False, True]
]
CASES += [
    (
        "RepMatrix.equals",
        [E("ImmutableMatrix(0,3,[])"), E("ImmutableMatrix(0,3,[])")],
        {},
    ),
    (
        "RepMatrix.equals",
        [E("ImmutableMatrix(0,3,[])"), E("ImmutableMatrix(0,2,[])")],
        {},
    ),
]
